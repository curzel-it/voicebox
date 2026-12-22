# VoiceBox

**Text in, speech out, and no model anywhere.** A small speech synthesizer in Rust: a 205 KB engine,
plus about 200 KB for a voice. English and Italian, no dependencies, no network, and hundreds of times
faster than real time on a laptop.

**[Listen to it](https://curzel.it/voicebox/)**

## Quick start

From a checkout, to a WAV file:

```bash
cargo run --release -- "Hull integrity at thirty percent." --voice woman \
  --units voices/en-female.vbu --dictionary voices/en.vbd --out out/hull.wav
```

From Rust:

```toml
[dependencies]
voicebox = { git = "https://github.com/curzel-it/voicebox" }
```

```rust
use voicebox::{render_speech, Dictionary, Options, UnitVoice, Voice};

// a synthetic voice: nothing to load
let speech = render_speech("Hull integrity at thirty percent.", &Options::voice(Voice::ai()));

// a recorded voice and a pronouncing dictionary: bytes from flash, a file, or include_bytes!
let opts = Options {
    units: Some(UnitVoice::parse(include_bytes!("voices/en-female.vbu"))?),
    dictionary: Some(Dictionary::parse(include_bytes!("voices/en.vbd"))?),
    ..Options::voice(Voice::woman())
};
let speech = render_speech("Hull integrity at thirty percent.", &opts);
// speech.samples: Vec<f32>, mono, at speech.sample_rate (44100 unless asked otherwise)
```

You get samples back; playing them is up to your app. The rest of the API is in
[docs/rust-api.md](docs/rust-api.md).

It also runs on Swift, Android, Kotlin Multiplatform and JavaScript:
[docs/platforms.md](docs/platforms.md) has the setup and an example for each.

## Voices

Voices are separate files, so you ship only the ones you need. Rich ones sound better and take four
times the space.

| voice | plain | rich | settings |
| --- | --- | --- | --- |
| English woman | `en-female.vbu`, 217&nbsp;KB | `en-female-rich.vbu`, 870&nbsp;KB | `Voice::woman()` |
| English man | `en-male.vbu`, 213&nbsp;KB | `en-male-rich.vbu`, 824&nbsp;KB | `Voice { f0: 85.0, ..Voice::man() }` |
| Italian woman | `it-female.vbu`, 185&nbsp;KB | `it-female-rich.vbu`, 748&nbsp;KB | `Voice::woman()` |
| Italian man | `it-male.vbu`, 187&nbsp;KB | `it-male-rich.vbu`, 732&nbsp;KB | `Voice { f0: 104.0, ..Voice::man() }` |

- **No voice file at all:** `Voice::man()`, `Voice::woman()` and `Voice::ai()` also work alone. They
  sound more robotic.
- **Add a dictionary** for the common words the spelling rules get wrong: `en.vbd` (64 KB) or `it.vbd`
  (21 KB).
- **For Italian**, also set `lang: Lang::It`.
- **Change any voice** by its fields: `Voice { f0: 120.0, rate: 1.1, ..Voice::ai() }`.

## Writing for it

- **Punctuation** sets the pauses and the tune.
- **Emphasis** is `*stars*` or CAPITALS.
- **Titles** before a name are said whole: `Dr. Smith`. Other abbreviations are not expanded.
- **Numbers** are read digit by digit, so write "forty-two".
- **A word that comes out wrong** can be spelled in ARPABET:
  `opts.lexicon.insert("yacht".into(), "Y AA1 T".into())`.

## Will it run on my hardware?

| one core of | CPU while speaking | faster than real time |
| --- | --- | --- |
| MacBook Air, Apple M3 | 0.2% | about 600× |
| NanoPi R76S, Cortex-A72 at 2.2 GHz | 0.9% | about 110× |
| NanoPi R76S, Cortex-A53 at 2.0 GHz | 2.2% | about 46× |

An 8 second line peaks at 2.1 MB of memory rendered whole, or 45 KB streamed with `UnitStream`.

- **Raspberry Pi and the like:** yes, easily.
- **ESP32, ESP32-S3:** it should fit, streamed, with about 500 KB of flash. Nobody has tried yet.
- **Chips with no floating-point unit** (ESP32-C3): unlikely to keep up.
- **Arduino Uno, Nano, Mega:** no, too little memory.

## Commands

```bash
cargo test --release                                  # every check, a second or so
cargo run --release -- "systems nominal" --voice ai --out out/jx9.wav
cargo run --release -- --all                          # every voice, four lines, to WAV
cargo fmt && cargo clippy --release --all-targets
```

<details>
<summary>More ways to speak, and to measure</summary>

```bash
cargo run --release -- "systems nominal" --f0 150 --rate 1.2  # any voice knob, by field name
cargo run --release --example calibrate               # what each consonant measures, against its target
cargo run --release --example clicks -- --ablate      # the line rendered with one feature removed at a time
cargo run --release -- "systems nominal" --voice woman --units voices/en-female.vbu --dictionary voices/en.vbd
cargo run --release -- "systems nominal" --voice man --f0 85 --units voices/en-male-rich.vbu --dictionary voices/en.vbd
cargo run --release -- "Buongiorno a tutti" --lang it --voice woman --units voices/it-female-rich.vbu --dictionary voices/it.vbd
cargo run --release -- "Buongiorno a tutti" --lang it --voice man --f0 104 --units voices/it-male-rich.vbu --dictionary voices/it.vbd
```

</details>

<details>
<summary>Building and testing each platform</summary>

```bash
tools/build-web.sh && npm test                         # the wasm (committed) and its test in Node
tools/build-apple.sh && (cd platforms/apple && swift test)      # the xcframework, then the Swift test on macOS
tools/build-android.sh                                 # the JNI .so for four ABIs and the AAR
(cd platforms/android && ./gradlew :voicebox:connectedDebugAndroidTest)   # the reference take on a device
(cd platforms/kmp && ./gradlew :voicebox:iosSimulatorArm64Test)           # KMP on the iOS simulator
(cd platforms/ffi && cargo test --release)             # the C door against the library
tools/voice-packs.sh                                   # every file in voices/ as a Swift product and an Android module
```

</details>

<details>
<summary>Making voices and dictionaries</summary>

```bash
cargo run --release --example unit_build -- <corpus> <alignment.txt> voices/en-female.vbu   # a voice from recordings
cargo run --release --example unit_build -- <corpus> <alignment.txt> voices/en-female-rich.vbu --rich
cargo run --release --example unit_build -- <corpus> <alignment.txt> out/v.vbu --cuts out/cuts.tsv --avoid out/avoid.txt --force out/force.txt  # which take each pair got; skip or pick some
cargo run --release --example unit_copy -- <corpus> <alignment.txt> out/copy                # a clip through the coder alone
cargo run --release --example words -- <lines.tsv> out/words --units voices/en-female.vbu --dictionary voices/en.vbd  # many lines, and what each word was said with
cargo run --release --example dictionary -- <cmudict.dict> voices/en.vbd <text> [<text>...] # the words the rules get wrong
cargo run --release --example dictionary -- <words.tsv> voices/it.vbd <counts.txt> --lang it --counts # the same for italian, rebuilt after any change to the letter rules
```

[What makes a good voice](docs/how-it-works.md#making-a-unit-voice)

</details>

## More

- [How it works](docs/how-it-works.md), and its [known limits](docs/how-it-works.md#known-limits-in-full)
- [Platforms](docs/platforms.md): Swift, Android, Kotlin Multiplatform and JavaScript
- [The Rust API](docs/rust-api.md)

## License

[MIT](LICENSE). The files in `voices/` carry [their own terms](voices/NOTICE.md); `en.vbd` must ship with
CMUdict's notice.
