# Hello Agent!

**VoiceBox** - a small speech synthesizer in Rust with no model in it. Text in, samples out: a
pronunciation front end, a prosody planner, and one of two mouths that turn the pair into audio - a
Klatt cascade, or units of measured speech through a lattice. The README is how a host uses it; this
page is the rules.

**`src/lib.rs` is the contract.** Adding to it is free; changing what something already there means
breaks a host. The version lives in `Cargo.toml` and nothing else. Every change raises the
second number (0.3.0 -> 0.4.0), in the same commit as the change.

## Handling a Task

1. For non-trivial tasks, use the built-in plan mode to create a plan before implementing
2. Ask me any questions on things that are uncertain about the plan (when necessary)
3. Implement, run the tests, format and clippy, and **listen to it** - the README has the commands
4. Review and cleanup, remove unnecessary comments
5. Commit
6. Enjoy!

## Testing, committing, shipping

- **The checks measure real audio.** `cargo test --release` runs about a second: the phoneme
  table, both front ends, stress, the lexicon, timing and the synthesizer's output, plus
  `tests/discipline.rs`, which reads the source to keep the rules below honest.
  `render_speech` is a pure function of its arguments, so most of them listen to real samples
  rather than reading state; `tests/common/mod.rs` holds the measuring tools they share.
- **A recognizer's transcript cannot hear either.** It called a unit voice nobody could follow
  nearly perfect. Its likelihood of the true sentence given the audio ranked every version the way
  a listener did; use that (`--probe`), and still listen.
- **The suite cannot hear, and that is not a figure of speech.** Every genuine bug it ever found was
  found after an ear located it first - a frication filter with unity gain at DC, jitter computed and
  thrown away, stops released where English releases nothing. **Ask what the ear noticed and write
  that down as a check**; every group in `tests/sound.rs` exists because somebody heard something.
- **Break a new check on purpose and watch it go red** before you trust it. A check that cannot
  fail is worse than no check, because it is also an alibi.
- **Levels are measured, never chosen.** `examples/calibrate.rs` renders each fricative and each
  burst between two vowels and prints what it came out at. Change a bandwidth, a filter shape or a
  branch gain and every number in the `amp` and `bamp` columns of `src/phonemes.rs` has to be
  measured again - they are not taste settings. Average over seeds: a burst is 9ms of noise, and a
  calibration fitted to one draw is fitted to a coin flip.
- **Commands live in the README**, under `## Commands`, and only there.
- **Commit often.** Small focused commits, each leaving `cargo test --release` green.

## Style and Guidelines

- Work on main; use git worktrees only for parallel subagents, merge each into main as soon as it is
  done and remove it, never leave one orphaned
- **No dependencies**, ever - not at runtime, not for tests, not for tools. Two exceptions. The
  Android glue (`platforms/android/jni`) depends on the `jni` crate, and nothing else anywhere may.
  And outside the repository, the reading a voice is cut from and the recognizer a voice is scored
  with are made by Python on the machine that builds voices. `LOCAL.md` says where.
- **The crate loads nothing and embeds nothing.** A unit voice and a dictionary are bytes a host
  hands in; `src/` never opens a file, and the formant tract needs neither. The files in `voices/`
  are data beside the crate, with their own notice. The same goes for every platform package: the
  engine package carries no voice. A voice travels as its own pack, generated from `voices/` by
  `tools/voice-packs.sh`, or as bytes a host brings.
- **`unsafe` lives in `platforms/`, never in `src/`.** The C door (`platforms/ffi`, the `vb_*`
  functions) is where raw pointers are, and every platform goes through it. Swift, wasm and
  Kotlin/Native call it directly. The JNI glue calls it from Rust.
- **One take on every platform.** "Hull integrity at thirty percent." (woman, `en-female.vbu` +
  `en.vbd`) is pinned in `platforms/ffi/tests/reference.rs`, `web/test.mjs`, the Swift test, the
  Android `DeviceTest` and the KMP `iosTest`. Each pins its length, energy and eight samples within
  tolerances. They are not pinned bit for bit, because `sin` and `exp` come from each platform's own
  maths library and wasm differs from native by 6e-7. When the take moves, update all five in the
  same commit. After changing `src/`, rerun `tools/build-web.sh` (its wasm is committed) and the
  platform tests the change could reach.
- **The C header, `Native.kt`, `voicebox.js` and `voicebox.d.ts` are written by hand.**
  `tests/discipline.rs` checks the header against the door and `Native.kt` against the JNI glue. It
  also checks that every voice has a pack on every platform and that every package carries the
  `Cargo.toml` version.
- **No model, ever.** Nothing in `src/` or `voices/` is weights. A voice file is frames measured
  from audio; that the audio was read by a model is the builder's business, not the runtime's.
- **f32 throughout.** The embedded targets this is for have a single-precision FPU and emulate
  doubles in software.
- **No audio device.** The crate hands back samples; playing them is the host's business.
- **A voice is a row of numbers, never a branch.** Three voices share one engine and nothing
  downstream of `src/voices.rs` asks who is speaking. A new voice is a constructor; a new `if` is a
  bug.
- **A new phoneme is a row in `src/phonemes.rs`**, and its level is whatever calibration says.
- **A comment is an invariant, a unit, or a coupling. One line.** Rationale goes in the commit message.
- **One feature one file.** If a file starts handling more than one, split it.

## Architecture

- **`src/lib.rs` defines nothing.** It re-exports from the file that owns each thing.
- **The library is a pure function of text.** `render_speech` gives the same samples for the same
  text, voice and seed, on any machine. That is what lets the tests measure real audio.
- **Text knows about letters, and nothing below `text.rs` does.** `english.rs` and `italian.rs`
  are the only files that have heard of spelling; `prosody.rs` and `synth.rs` deal in phonemes and
  numbers. A third language is a table, not an architecture change.
- **`prosody.rs` decides timing and pitch; `synth.rs` makes noise.** Neither does any of the
  other's work.
- **The mouths share everything above them.** `unit_synth.rs` reads the same plan `synth.rs` does;
  a unit voice changes how long a sound lasts and nothing else about the plan. Neither mouth knows
  the other exists.
- **A unit voice lives or dies on its alignment.** A voice cut on loose boundaries is noise, and no
  choice of units rescues it. Change the aligner in `examples/unit_build.rs` and score the result
  with `--probe` before believing it.
- **The cascade and the noise branch are different filters and must stay different.** A Klatt
  resonator has unity gain at DC on purpose; using one for frication passes the entire low end of
  white noise, and every burst carries a thump.
- **A render and a duration ask one plan.** `speech.rs` builds it once for both, so
  `speech_duration` can never disagree with the samples.
- **Plosive releases ship off.** `burst: 0.0` on all three voices, because every version of a
  release was heard as a click. Do not quietly turn it back on without listening.
