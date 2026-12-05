// Armada Voice: hears the owner for Talk, and says what it heard on stdout as one JSON object a line.
// `src/main/voice.ts` runs it and reads the lines. Stdin closing, or SIGTERM, is the release.
//
//   listen                      Apple's on-device recogniser: `partial` lines while he talks, then one `final`
//   whisper <library> <model> [<audio file>]
//                               `partial` lines every 1.5 s while he talks, then one `final` from whisper.cpp; a file plays
//                               in place of the microphone
//   probe                       what macOS holds for it, asking nothing: both permissions and whether on-device recognition is here
//   voices                      one `voice` line for each voice installed, Enhanced and Premium ones too, then `end`
//   speak [<voice id>]          reads a line of text at a time from stdin and says each in turn, with that voice or the Mac's own
//
// `listen` and `whisper` say `ready` once they hear, and end on `final` or `error`.
// `speak` says `speaking` and `spoken` with the line's index, counting from 0, as each starts and ends, and ends on the last
// `spoken` once stdin has closed. A line `{"stop":true}`, or SIGTERM, stops at once and says `stopped`. Speaking asks macOS for nothing.

import AVFoundation
import Foundation
import Speech

func say(_ line: [String: Any]) {
  guard let data = try? JSONSerialization.data(withJSONObject: line), let text = String(data: data, encoding: .utf8) else { return }
  print(text)
}

func fail(_ code: String, _ message: String = "") -> Never {
  say(["kind": "error", "code": code, "message": message])
  exit(1)
}

if voice_run_disclaimed(CommandLine.unsafeArgv) != -1 { fail("respawn_failed") }
setvbuf(stdout, nil, _IOLBF, 0)

func named(_ status: AVAuthorizationStatus) -> String {
  switch status {
  case .authorized: return "granted"
  case .denied: return "denied"
  case .restricted: return "restricted"
  case .notDetermined: return "unasked"
  @unknown default: return "unknown"
  }
}

func named(_ status: SFSpeechRecognizerAuthorizationStatus) -> String {
  switch status {
  case .authorized: return "granted"
  case .denied: return "denied"
  case .restricted: return "restricted"
  case .notDetermined: return "unasked"
  @unknown default: return "unknown"
  }
}

/// Asks once for the microphone, and for speech recognition where `speech`; the answer is kept by macOS after that.
func permitted(speech: Bool, then: @escaping () -> Void) {
  AVCaptureDevice.requestAccess(for: .audio) { granted in
    guard granted else { fail("microphone_denied") }
    guard speech else { return DispatchQueue.main.async(execute: then) }
    SFSpeechRecognizer.requestAuthorization { status in
      guard status == .authorized else { fail("speech_denied", named(status)) }
      DispatchQueue.main.async(execute: then)
    }
  }
}

/// Calls `stop` once, when stdin closes or SIGTERM arrives, whichever is first.
var released = false
var releaseSources: [DispatchSourceSignal] = []
func onRelease(_ stop: @escaping () -> Void) {
  let once = {
    guard !released else { return }
    released = true
    stop()
  }
  for sig in [SIGTERM, SIGINT] {
    signal(sig, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: sig, queue: .main)
    source.setEventHandler(handler: once)
    source.resume()
    releaseSources.append(source)
  }
  Thread.detachNewThread {
    while readLine(strippingNewline: true) != nil {}
    DispatchQueue.main.async(execute: once)
  }
}

let engine = AVAudioEngine()

func listen() {
  guard let recognizer = SFSpeechRecognizer() else { fail("no_recognizer", Locale.current.identifier) }
  guard recognizer.supportsOnDeviceRecognition else { fail("on_device_unavailable", recognizer.locale.identifier) }
  let request = SFSpeechAudioBufferRecognitionRequest()
  request.shouldReportPartialResults = true
  request.requiresOnDeviceRecognition = true
  request.addsPunctuation = true
  let input = engine.inputNode
  input.installTap(onBus: 0, bufferSize: 1024, format: input.outputFormat(forBus: 0)) { buffer, _ in request.append(buffer) }
  engine.prepare()
  do { try engine.start() } catch { fail("microphone_unavailable", error.localizedDescription) }
  var heard = ""
  let task = recognizer.recognitionTask(with: request) { result, error in
    if let result {
      heard = result.bestTranscription.formattedString
      say(["kind": result.isFinal ? "final" : "partial", "text": heard])
      if result.isFinal { exit(0) }
    } else if let error {
      // Released before a word: the recogniser calls that an error, and it is not one.
      if released { say(["kind": "final", "text": heard]); exit(0) }
      fail("recognition_failed", error.localizedDescription)
    }
  }
  say(["kind": "ready"])
  onRelease {
    engine.stop()
    input.removeTap(onBus: 0)
    request.endAudio()
    // The final result normally follows in well under a second; past this, what was heard stands.
    DispatchQueue.main.asyncAfter(deadline: .now() + 4) {
      task.cancel()
      say(["kind": "final", "text": heard])
      exit(0)
    }
  }
}

/// At most five minutes are kept, so a held key left down cannot grow the helper without bound.
let WHISPER_RATE = 16_000.0
let WHISPER_MOST = Int(WHISPER_RATE) * 300
/// While Talk is held, everything heard so far is read again this often, and shown as a partial.
let WHISPER_EVERY = 1.5

/// One buffer as 16 kHz mono samples.
func sixteen(_ buffer: AVAudioPCMBuffer, _ converter: AVAudioConverter, _ to: AVAudioFormat) -> [Float] {
  let room = AVAudioFrameCount(Double(buffer.frameLength) * WHISPER_RATE / buffer.format.sampleRate) + 1
  guard let out = AVAudioPCMBuffer(pcmFormat: to, frameCapacity: room) else { return [] }
  var given = false
  converter.convert(to: out, error: nil) { _, status in
    if given { status.pointee = .noDataNow; return nil }
    given = true
    status.pointee = .haveData
    return buffer
  }
  guard let channel = out.floatChannelData?[0] else { return [] }
  return Array(UnsafeBufferPointer(start: channel, count: Int(out.frameLength)))
}

/// Whisper while Talk is held: what was heard so far is transcribed every `WHISPER_EVERY` seconds and said as a
/// `partial`, and all of it once more after the release as the `final`. The passes run one at a time on their own
/// queue, and a tick that finds one still running is skipped, so a slow pass costs time between partials, never a
/// second pass at once. `file`, a recording played at its own pace, stands in for the microphone.
func whisper(library: String, model: String, from file: String?) {
  guard let to = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: WHISPER_RATE, channels: 1, interleaved: false) else {
    fail("microphone_unavailable", "no 16 kHz format")
  }
  var samples: [Float] = []
  var busy = false
  var over = false
  var read = 0
  let lock = NSLock()
  func add(_ more: [Float]) {
    lock.lock()
    if samples.count < WHISPER_MOST { samples.append(contentsOf: more.prefix(WHISPER_MOST - samples.count)) }
    lock.unlock()
  }

  let passes = DispatchQueue(label: "dev.armada.voice.whisper", qos: .userInitiated)
  var loaded: OpaquePointer?
  passes.async {
    let started = Date()
    var why: UnsafePointer<CChar>? = nil
    guard let opened = voice_whisper_open(library, model, &why) else { fail(why.map { String(cString: $0) } ?? "whisper_failed") }
    loaded = opened
    note("loaded in \(Int(Date().timeIntervalSince(started) * 1000)) ms")
  }
  /// One pass over `heard`, on `passes`.
  func transcribe(_ heard: [Float]) -> String {
    var why: UnsafePointer<CChar>? = nil
    guard let loaded, let text = heard.withUnsafeBufferPointer({ voice_whisper_text(loaded, $0.baseAddress, $0.count, &why) }) else {
      fail(why.map { String(cString: $0) } ?? "whisper_failed")
    }
    defer { free(text) }
    return String(cString: text).trimmingCharacters(in: .whitespacesAndNewlines)
  }

  var stopFeeding: () -> Void = {}
  if let file {
    guard let recording = try? AVAudioFile(forReading: URL(fileURLWithPath: file)),
          let buffer = AVAudioPCMBuffer(pcmFormat: recording.processingFormat, frameCapacity: AVAudioFrameCount(recording.length)),
          (try? recording.read(into: buffer)) != nil,
          let converter = AVAudioConverter(from: recording.processingFormat, to: to) else { fail("audio_unreadable", file) }
    let whole = sixteen(buffer, converter, to)
    let began = Date()
    var at = 0
    let feeder = DispatchSource.makeTimerSource(queue: .main)
    feeder.schedule(deadline: .now(), repeating: 0.1)
    // By the clock, not by the tick: a helper in the background has its timers run late.
    feeder.setEventHandler {
      let due = min(Int(Date().timeIntervalSince(began) * WHISPER_RATE), whole.count)
      if due > at { add(Array(whole[at..<due])) }
      at = due
      if at == whole.count { feeder.cancel() }
    }
    feeder.resume()
    stopFeeding = { feeder.cancel() }
  } else {
    let input = engine.inputNode
    let from = input.outputFormat(forBus: 0)
    guard let converter = AVAudioConverter(from: from, to: to) else { fail("microphone_unavailable", "no 16 kHz converter") }
    input.installTap(onBus: 0, bufferSize: 4096, format: from) { buffer, _ in add(sixteen(buffer, converter, to)) }
    engine.prepare()
    do { try engine.start() } catch { fail("microphone_unavailable", error.localizedDescription) }
    stopFeeding = {
      engine.stop()
      input.removeTap(onBus: 0)
    }
  }

  let tick = DispatchSource.makeTimerSource(queue: .main)
  tick.schedule(deadline: .now() + WHISPER_EVERY, repeating: WHISPER_EVERY, leeway: .milliseconds(50))
  tick.setEventHandler {
    lock.lock()
    // Half a second is the least worth reading, and a pass still running, or nothing new since the last, skips it.
    guard !busy, !over, samples.count >= Int(WHISPER_RATE / 2), samples.count > read else { return lock.unlock() }
    busy = true
    read = samples.count
    let heard = samples
    lock.unlock()
    passes.async {
      let started = Date()
      let text = transcribe(heard)
      note("partial of \(String(format: "%.1f", Double(heard.count) / WHISPER_RATE)) s in \(Int(Date().timeIntervalSince(started) * 1000)) ms")
      lock.lock()
      busy = false
      let late = over
      lock.unlock()
      // Whisper names silence in brackets; that is no words.
      if !late, !text.isEmpty, !(text.hasPrefix("[") && text.hasSuffix("]")) { say(["kind": "partial", "text": text]) }
    }
  }
  tick.resume()

  say(["kind": "ready"])
  onRelease {
    stopFeeding()
    tick.cancel()
    lock.lock()
    over = true
    let heard = samples
    lock.unlock()
    say(["kind": "transcribing"])
    // After any pass still running, on the same queue.
    passes.async {
      // Under a quarter second is a tap, not speech, and whisper invents words for silence.
      guard heard.count > Int(WHISPER_RATE / 4) else { say(["kind": "final", "text": ""]); exit(0) }
      let started = Date()
      let text = transcribe(heard)
      note("final of \(String(format: "%.1f", Double(heard.count) / WHISPER_RATE)) s in \(Int(Date().timeIntervalSince(started) * 1000)) ms")
      say(["kind": "final", "text": text])
      if let opened = loaded { voice_whisper_close(opened) }
      exit(0)
    }
  }
}

/// A line on stderr, which Bridge does not read: how long the work took, for a person running it by hand.
func note(_ text: String) {
  FileHandle.standardError.write(Data("voice: \(text)\n".utf8))
}

func probe() {
  say([
    "kind": "probe",
    "pid": Int(getpid()),
    "microphone": named(AVCaptureDevice.authorizationStatus(for: .audio)),
    "speech": named(SFSpeechRecognizer.authorizationStatus()),
    "onDevice": SFSpeechRecognizer()?.supportsOnDeviceRecognition ?? false,
  ])
  exit(0)
}

func voices() {
  let quality: [AVSpeechSynthesisVoiceQuality: String] = [.default: "default", .enhanced: "enhanced", .premium: "premium"]
  let installed = AVSpeechSynthesisVoice.speechVoices().sorted { ($0.language, $0.name) < ($1.language, $1.name) }
  for voice in installed {
    say(["kind": "voice", "id": voice.identifier, "name": voice.name, "language": voice.language, "quality": quality[voice.quality] ?? "default"])
  }
  say(["kind": "end"])
  exit(0)
}

/// Speaks what stdin gives, a line at a time. The synthesizer queues the lines and says them in order.
final class Speaker: NSObject, AVSpeechSynthesizerDelegate, @unchecked Sendable {
  let synthesizer = AVSpeechSynthesizer()
  let voice: AVSpeechSynthesisVoice?
  var indexes: [ObjectIdentifier: Int] = [:]
  var next = 0
  var open = true

  init(voice: AVSpeechSynthesisVoice?) {
    self.voice = voice
    super.init()
    synthesizer.delegate = self
  }

  /// A line the owner's text could never be: a JSON object that says stop.
  static func stops(_ line: String) -> Bool {
    guard line.hasPrefix("{"), let data = line.data(using: .utf8),
          let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else { return false }
    return object["stop"] as? Bool == true
  }

  func line(_ text: String) {
    if Speaker.stops(text) { return stop() }
    guard !text.trimmingCharacters(in: .whitespaces).isEmpty else { return }
    let utterance = AVSpeechUtterance(string: text)
    utterance.voice = voice
    indexes[ObjectIdentifier(utterance)] = next
    next += 1
    synthesizer.speak(utterance)
  }

  func stop() {
    synthesizer.stopSpeaking(at: .immediate)
    say(["kind": "stopped"])
    exit(0)
  }

  func closed() {
    open = false
    if indexes.isEmpty { exit(0) }
  }

  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didStart utterance: AVSpeechUtterance) {
    if let index = indexes[ObjectIdentifier(utterance)] { say(["kind": "speaking", "index": index]) }
  }

  func speechSynthesizer(_ synthesizer: AVSpeechSynthesizer, didFinish utterance: AVSpeechUtterance) {
    guard let index = indexes.removeValue(forKey: ObjectIdentifier(utterance)) else { return }
    say(["kind": "spoken", "index": index])
    if !open && indexes.isEmpty { exit(0) }
  }
}

var speaker: Speaker?

func speak(voiceId: String?) {
  var chosen: AVSpeechSynthesisVoice?
  if let voiceId {
    guard let found = AVSpeechSynthesisVoice(identifier: voiceId) else { fail("voice_missing", voiceId) }
    chosen = found
  }
  let talker = Speaker(voice: chosen)
  speaker = talker
  for sig in [SIGTERM, SIGINT] {
    signal(sig, SIG_IGN)
    let source = DispatchSource.makeSignalSource(signal: sig, queue: .main)
    source.setEventHandler { talker.stop() }
    source.resume()
    releaseSources.append(source)
  }
  Thread.detachNewThread {
    while let text = readLine(strippingNewline: true) {
      DispatchQueue.main.async { talker.line(text) }
    }
    DispatchQueue.main.async { talker.closed() }
  }
}

let args = Array(CommandLine.arguments.dropFirst())
switch args.first {
case "listen": permitted(speech: true, then: listen)
case "whisper" where args.count == 3: permitted(speech: false) { whisper(library: args[1], model: args[2], from: nil) }
// A recording in place of the microphone, which asks macOS for nothing.
case "whisper" where args.count == 4: whisper(library: args[1], model: args[2], from: args[3])
case "probe": probe()
case "voices": voices()
case "speak" where args.count <= 2: speak(voiceId: args.count == 2 ? args[1] : nil)
default: fail("usage", "listen | whisper <library> <model> [<audio file>] | probe | voices | speak [<voice id>]")
}
dispatchMain()
