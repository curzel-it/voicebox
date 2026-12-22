# VoiceBox

**Text in, speech out, and no model anywhere.** A small speech synthesizer in Rust that fits a talking
voice in about 200 KB.

- **Small:** a 205 KB engine, plus about 200 KB for a voice
- **Fast:** hundreds of times faster than real time on a laptop
- **Self-contained:** no dependencies, no weights, no network
- **Everywhere:** Rust, Swift, Android, Kotlin Multiplatform and JavaScript
- **Two languages:** English and Italian

## Voices

<table>
  <thead>
    <tr><th rowspan="2" align="left">line</th><th colspan="2">woman</th><th colspan="2">man</th></tr>
    <tr><th>plain</th><th>rich</th><th>plain</th><th>rich</th></tr>
  </thead>
  <tbody>
    <tr><th colspan="5" align="left">English</th></tr>
    <tr>
      <td>The lights are on, the door is open, and dinner is almost ready.</td>
      <td align="center"><a href="samples/en-female-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-female-rich-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-rich-1.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr>
      <td>Are you sure you want to leave the party so soon?</td>
      <td align="center"><a href="samples/en-female-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-female-rich-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-rich-2.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr>
      <td>Text goes in, and speech comes out. There is no model in here, only a small voice and a few rules.</td>
      <td align="center"><a href="samples/en-female-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-female-rich-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/en-male-rich-3.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr><td><em>voice file</em></td><td align="center"><code>en-female.vbu</code><br>217&nbsp;KB</td><td align="center"><code>en-female-rich.vbu</code><br>870&nbsp;KB</td><td align="center"><code>en-male.vbu</code><br>213&nbsp;KB</td><td align="center"><code>en-male-rich.vbu</code><br>824&nbsp;KB</td></tr>
    <tr><td><em>settings</em></td><td colspan="2" align="center"><code>Voice::woman()</code></td><td colspan="2" align="center"><code>Voice { f0: 85.0, ..Voice::man() }</code></td></tr>
  </tbody>
  <tbody>
    <tr><th colspan="5" align="left">Italian</th></tr>
    <tr>
      <td>Le luci sono accese, la porta è aperta, e la cena è quasi pronta.</td>
      <td align="center"><a href="samples/it-female-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-female-rich-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-1.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-rich-1.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr>
      <td>Sei sicuro di voler partire senza salutare nessuno?</td>
      <td align="center"><a href="samples/it-female-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-female-rich-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-2.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-rich-2.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr>
      <td>Entra una frase, ed esce una voce. Qui dentro non abita nessun modello, solo una piccola voce e poche regole.</td>
      <td align="center"><a href="samples/it-female-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-female-rich-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-3.mp3">▶&nbsp;play</a></td>
      <td align="center"><a href="samples/it-male-rich-3.mp3">▶&nbsp;play</a></td>
    </tr>
    <tr><td><em>voice file</em></td><td align="center"><code>it-female.vbu</code><br>185&nbsp;KB</td><td align="center"><code>it-female-rich.vbu</code><br>748&nbsp;KB</td><td align="center"><code>it-male.vbu</code><br>187&nbsp;KB</td><td align="center"><code>it-male-rich.vbu</code><br>732&nbsp;KB</td></tr>
    <tr><td><em>settings</em></td><td colspan="2" align="center"><code>Voice::woman()</code></td><td colspan="2" align="center"><code>Voice { f0: 104.0, ..Voice::man() }</code></td></tr>
  </tbody>
</table>

Three synthetic voices need no file at all: [man](samples/formant-man.mp3),
[woman](samples/formant-woman.mp3) and [ai](samples/formant-ai.mp3).

- **Voices come separately from the engine**, so you ship only the ones you need and save the space.
- **Add a dictionary** for the common words the spelling rules get wrong: `en.vbd` (64 KB) or `it.vbd`
  (21 KB). For Italian, also set `lang: Lang::It`.
- **Sources and terms** are in [NOTICE](voices/NOTICE.md): the voices were cut from speech made by
  text-to-speech models.

Every voice can be bent:

```rust
let opts = Options {
    voice: Voice { f0: 120.0, rate: 1.1, ..Voice::ai() },
    ..Options::default()
};
```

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

You get samples back; playing them is up to your app.

## Will it run on my hardware?

<table>
  <thead>
    <tr><th align="left">one core of</th><th align="left">CPU while speaking</th><th align="left">faster than real time</th></tr>
  </thead>
  <tbody>
    <tr><td>MacBook Air, Apple M3</td><td>0.2%</td><td>about 600×</td></tr>
    <tr><td>NanoPi R76S, Cortex-A72 at 2.2 GHz</td><td>0.9%</td><td>about 110×</td></tr>
    <tr><td>NanoPi R76S, Cortex-A53 at 2.0 GHz</td><td>2.2%</td><td>about 46×</td></tr>
  </tbody>
  <thead>
    <tr><th align="left">an 8 second line</th><th align="left">peak memory</th><th align="left">of which</th></tr>
  </thead>
  <tbody>
    <tr><td>streamed, <code>UnitStream</code></td><td>45&nbsp;KB</td><td>30 KB of heap, 15 KB of stack</td></tr>
    <tr><td>rendered whole, <code>render_speech</code></td><td>2.1 MB</td><td>nearly all samples</td></tr>
  </tbody>
</table>

- **Raspberry Pi and the like:** yes, easily.
- **ESP32, ESP32-S3:** it should fit, streamed, with about 500 KB of flash. Nobody has tried yet.
- **Chips with no floating-point unit** (ESP32-C3): unlikely to keep up.
- **Arduino Uno, Nano, Mega:** no, too little memory.

## How it works

```
 "Hull integrity at thirty percent."
        │
        ▼
 1. Pronounce   letters to phonemes      your lexicon, then a dictionary, then spelling rules
        │
        ▼
 2. Stress      which syllables lean     and where the line pauses
        │
        ▼
 3. Plan        how long, how high       every sound gets a length, every phrase a tune
        │
        ├────────────────────────┐
        ▼                        ▼
 4. Formant tract           Unit voice
    a mouth made of maths   recorded speech, re-sung to the plan
        │                        │
        └───────────┬────────────┘
                    ▼
               f32 samples
```

A **formant tract** makes sound from a model of the throat and mouth, so it needs no data. A **unit
voice** joins tiny pieces of measured speech. Everything before that last step is shared.

[The long version](docs/how-it-works.md)

## Writing for it

- **Punctuation** sets the pauses and the tune.
- **Emphasis** is `*stars*` or CAPITALS.
- **Titles** before a name are said whole: `Dr. Smith`.
- **Numbers** are read digit by digit, so write "forty-two".

If a word comes out wrong, spell it in ARPABET:

```rust
opts.lexicon.insert("yacht".into(), "Y AA1 T".into());
```

## Platforms

<table>
  <thead>
    <tr><th align="left">platform</th><th align="left">where</th><th align="left">voices</th><th align="left">build</th></tr>
  </thead>
  <tbody>
    <tr><td>Rust</td><td>this crate</td><td><code>include_bytes!</code> what you need</td><td><code>cargo build</code></td></tr>
    <tr><td>Swift</td><td><code>platforms/apple</code>: SwiftPM, product <code>VoiceBox</code></td><td><details><summary>10 products, one for each file</summary><code>VoiceBoxEnFemale</code><br><code>VoiceBoxEnFemaleRich</code><br><code>VoiceBoxEnMale</code><br><code>VoiceBoxEnMaleRich</code><br><code>VoiceBoxItFemale</code><br><code>VoiceBoxItFemaleRich</code><br><code>VoiceBoxItMale</code><br><code>VoiceBoxItMaleRich</code><br><code>VoiceBoxEnDictionary</code><br><code>VoiceBoxItDictionary</code></details></td><td><code>tools/build-apple.sh</code></td></tr>
    <tr><td>Android</td><td><code>platforms/android</code>: Gradle module <code>:voicebox</code></td><td><details><summary>10 modules, one for each file</summary><code>:voice-en-female</code><br><code>:voice-en-female-rich</code><br><code>:voice-en-male</code><br><code>:voice-en-male-rich</code><br><code>:voice-it-female</code><br><code>:voice-it-female-rich</code><br><code>:voice-it-male</code><br><code>:voice-it-male-rich</code><br><code>:voice-en-dictionary</code><br><code>:voice-it-dictionary</code></details></td><td><code>tools/build-android.sh</code></td></tr>
    <tr><td>KMP</td><td><code>platforms/kmp</code>: <code>:voicebox</code>, Android and iOS</td><td>bytes: the Android modules, or files in the iOS app bundle</td><td>both of the above</td></tr>
    <tr><td>JavaScript</td><td><code>package.json</code> + <code>web/</code>: wasm, browser and Node</td><td><code>voicebox/voices/&lt;file&gt;</code>, fetched or imported as needed</td><td><code>tools/build-web.sh</code></td></tr>
  </tbody>
</table>

Each has one class with `speak`, `sampleRate`, `duration`, `phonemes` and `set`.

```swift
import VoiceBox
import VoiceBoxEnFemale
import VoiceBoxEnDictionary

let vb = try VoiceBox(voice: .woman, units: EnFemale.bytes, dictionary: EnDictionary.bytes)
let samples = vb.speak("Hull integrity at thirty percent.")   // [Float] at vb.sampleRate
```

```kotlin
// Android: implementation(project(":voicebox")), plus the :voice-* modules you want
val vb = VoiceBox(units = EnFemale.bytes(context), dictionary = EnDictionary.bytes(context))
val samples = vb.speak("Hull integrity at thirty percent.")   // FloatArray at vb.sampleRate
vb.close()
```

```js
// npm install github:curzel-it/voicebox
import { VoiceBox, fetchVoice } from "voicebox";
const vb = await VoiceBox.create({
  voice: "woman",
  units: await fetchVoice(new URL("voicebox/voices/en-female.vbu", import.meta.url)),
  dictionary: await fetchVoice(new URL("voicebox/voices/en.vbd", import.meta.url)),
});
const samples = vb.speak("Hull integrity at thirty percent.");   // Float32Array at vb.sampleRate
vb.free();
```

The Swift and Android libraries have to be built from a checkout first: there are no published
binaries yet.

## The Rust API

`render_speech` is most of it. It also returns the timed sounds, for moving a mouth.

<details>
<summary>Everything else</summary>

<table>
  <thead>
    <tr><th align="left">item</th><th align="left">what it is</th></tr>
  </thead>
  <tbody>
    <tr><td><code>render_speech(text, &amp;opts)</code></td><td>text to samples; deterministic for the same text, voice and seed</td></tr>
    <tr><td><code>speech_duration(text, &amp;opts)</code></td><td>how long saying it would take, in seconds, without synthesizing it</td></tr>
    <tr><td><code>Options</code></td><td><code>voice</code>, <code>lang</code>, <code>lexicon</code>, <code>dictionary</code>, <code>units</code>, <code>sample_rate</code>, <code>seed</code></td></tr>
    <tr><td><code>UnitVoice::parse(bytes)</code></td><td>a unit voice read in place; put it in <code>Options::units</code></td></tr>
    <tr><td><code>Dictionary::parse(bytes)</code></td><td>a pronouncing dictionary read in place; put it in <code>Options::dictionary</code></td></tr>
    <tr><td><code>Voice::man()</code> / <code>woman()</code> / <code>ai()</code></td><td>the three; every field is public, so bend one with struct update syntax</td></tr>
    <tr><td><code>Voice::set(key, value)</code></td><td>one knob by its field name, as the command line does it</td></tr>
    <tr><td><code>text_to_segments(text, lang, &amp;lexicon)</code></td><td>stop after pronunciation, e.g. to cache it</td></tr>
    <tr><td><code>plan_utterance(&amp;segments, &amp;voice)</code></td><td>stop after timing, e.g. for lipsync</td></tr>
    <tr><td><code>render_utterance(&amp;plan, &amp;voice, sr, seed)</code></td><td>the formant synthesizer alone</td></tr>
    <tr><td><code>render_unit_plan(&amp;plan, &amp;voice, &amp;units, sr, seed)</code></td><td>the unit synthesizer alone</td></tr>
    <tr><td><code>UnitStream::new(&amp;plan, &amp;voice, &amp;units, seed)</code></td><td>the same line 32 samples at a time, for a device with no room for it</td></tr>
    <tr><td><code>PHONEMES</code> / <code>parse_phonemes(str)</code></td><td>the inventory, and a phoneme string read into segments <code>plan_utterance</code> takes</td></tr>
    <tr><td><code>encode_wav(&amp;samples, sr)</code></td><td>16-bit mono PCM</td></tr>
  </tbody>
</table>

</details>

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

## Known limits

- Unusual English words can come out wrong; `lexicon` fixes them.
- Numbers and most abbreviations are not expanded.
- Recorded voices have a metallic edge, the rich ones less.
- Not yet run on a microcontroller.
- No singing, whispering or emotion beyond emphasis.

## License

[MIT](LICENSE). The files in `voices/` carry [their own terms](voices/NOTICE.md); `en.vbd` must ship with
CMUdict's notice.
