//! Time between requested GPUI frames. Missed frames use a 60 Hz reference budget.
use std::{collections::VecDeque, fs::OpenOptions, io::Write, path::PathBuf, process::Command, sync::{Mutex, OnceLock}, time::Instant};
struct Samples {
    last: Option<Instant>,
    frame_ms: f64,
    missed: u64,
    events: VecDeque<String>,
}
fn samples() -> &'static Mutex<Samples> {
    static SAMPLES: OnceLock<Mutex<Samples>> = OnceLock::new();
    SAMPLES.get_or_init(|| Mutex::new(Samples {last:None, frame_ms:0., missed:0,events:VecDeque::new()}))
}
pub fn path() -> PathBuf { std::env::temp_dir().join(format!("armada-voyage-{}.log",std::process::id())) }
pub fn event(name: &str) {
    let mut s=samples().lock().unwrap();
    if s.events.len()==6 { s.events.pop_front(); }
    s.events.push_back(name.to_owned());
    if let Ok(mut f)=OpenOptions::new().create(true).append(true).open(path()){
        let _=writeln!(f,"time={:?} event={name:?} frame_ms={:.2} missed_60hz={}",std::time::SystemTime::now(),s.frame_ms,s.missed);
    }
}
pub fn frame() {
    let mut s=samples().lock().unwrap();
    let now=Instant::now();
    if let Some(prev)=s.last.replace(now) {
        s.frame_ms=(now-prev).as_secs_f64()*1000.;
        s.missed+=(s.frame_ms*0.06).round().max(1.) as u64-1;
    }
}
pub fn reset(){samples().lock().unwrap().last=None;}
pub fn memory() -> String {
    Command::new("ps").args(["-o","rss=","-p",&std::process::id().to_string()]).output().ok()
        .and_then(|out|String::from_utf8(out.stdout).ok()?.trim().parse::<u64>().ok())
        .map(|kb|format!("{:.1} MiB RSS",kb as f64/1024.)).unwrap_or_else(||"RSS unavailable".into())
}
pub fn summary(memory:&str) -> String {
    let s=samples().lock().unwrap();
    format!("{:.2} ms between frames · {} estimated missed at 60 Hz · {}\n{}\n{}",s.frame_ms,s.missed,memory,
        s.events.iter().cloned().collect::<Vec<_>>().join(" · "),path().display())
}
