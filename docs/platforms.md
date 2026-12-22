# Platforms

Each platform has one class with `speak`, `sampleRate`, `duration`, `phonemes` and `set`. The Swift and
Android libraries have to be built from a checkout first; the build commands are in the
[README](../README.md#commands).

## Swift

`platforms/apple`: SwiftPM, product `VoiceBox`, plus one product for each voice you want.

```swift
import VoiceBox
import VoiceBoxEnFemale
import VoiceBoxEnDictionary

let vb = try VoiceBox(voice: .woman, units: EnFemale.bytes, dictionary: EnDictionary.bytes)
let samples = vb.speak("Hull integrity at thirty percent.")   // [Float] at vb.sampleRate
```

## Android

`platforms/android`: Gradle module `:voicebox`, plus one module for each voice you want.

```kotlin
// Android: implementation(project(":voicebox")), plus the :voice-* modules you want
val vb = VoiceBox(units = EnFemale.bytes(context), dictionary = EnDictionary.bytes(context))
val samples = vb.speak("Hull integrity at thirty percent.")   // FloatArray at vb.sampleRate
vb.close()
```

## Kotlin Multiplatform

`platforms/kmp`: `:voicebox`, for Android and iOS. It needs both the Swift and the Android builds. Voices
are bytes: from the Android modules, or from files in the iOS app bundle.

## JavaScript

`package.json` and `web/`: wasm, for the browser and Node. Voices are `voicebox/voices/<file>`, fetched or
imported as needed.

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

## Voice packs

| Swift product | Android module |
| --- | --- |
| `VoiceBoxEnFemale` | `:voice-en-female` |
| `VoiceBoxEnFemaleRich` | `:voice-en-female-rich` |
| `VoiceBoxEnMale` | `:voice-en-male` |
| `VoiceBoxEnMaleRich` | `:voice-en-male-rich` |
| `VoiceBoxItFemale` | `:voice-it-female` |
| `VoiceBoxItFemaleRich` | `:voice-it-female-rich` |
| `VoiceBoxItMale` | `:voice-it-male` |
| `VoiceBoxItMaleRich` | `:voice-it-male-rich` |
| `VoiceBoxEnDictionary` | `:voice-en-dictionary` |
| `VoiceBoxItDictionary` | `:voice-it-dictionary` |

## Good to know

- **Build before you link.** The xcframework and the Android `.so` files are build outputs and are
  not committed. `web/voicebox.wasm` is committed, so a git install of the npm package works.
- **No published binaries yet.** `Package.swift` points at the local xcframework, so a SwiftPM
  dependency has to be a local checkout.
- **What's covered by tests.** Every platform's test speaks the same reference line and checks its
  length, energy and eight samples. Covered: macOS through `swift test`, the iOS simulator through
  KMP, an Android device, Node, and Rust.
- **Not bit-identical across platforms.** Platforms differ by at most 6e-7, because `sin` and `exp`
  come from each platform's own maths library. That is 122 dB under the signal.
- **Bad input is refused, not fatal.** Setters answer false or throw on what they refuse (a voice
  name, a language, bytes that aren't a voice), and nothing a host passes crashes the engine.
