// What `main.swift` calls in C: the respawn that makes the helper answer for its own permissions, and whisper.cpp
// loaded from wherever Install put it.

#pragma once

#include <stddef.h>

/**
 * Replaces this process with this executable again, as a process macOS holds responsible for itself. Returns -1 where
 * this already is that process, and anything else only when the replacing failed. Without it the microphone and speech prompts are asked for whatever launched Bridge,
 * which in development is `node` and carries no usage strings.
 */
int voice_run_disclaimed(char *const argv[]);

/** whisper.cpp loaded from `library` with the model at `model`, kept for every pass of one hearing. */
struct voice_whisper;

/** The library and model loaded, or NULL with `why` set to a static reason. */
struct voice_whisper *voice_whisper_open(const char *library, const char *model, const char **why);

/** Frees what `voice_whisper_open` loaded. whisper.cpp's Metal device aborts at exit where a model is still loaded. */
void voice_whisper_close(struct voice_whisper *whisper);

/**
 * Transcribes 16 kHz mono samples. Returns the text, which the caller frees, or NULL with `why` set to a static
 * reason. One pass at a time: the passes of one hearing share the model's state.
 */
char *voice_whisper_text(struct voice_whisper *whisper, const float *samples, size_t count, const char **why);
