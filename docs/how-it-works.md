# How VoiceBox works

The long version. The [README](../README.md) has the short one, and the diagram.

**Pronunciation.** English uses the letter-to-sound rules of NRL Report 7948 (Elovitz et al., 1976,
US Naval Research Laboratory - a public-domain government work), which scored ~90% of words and
~97% of phonemes correct on ordinary text. Measured more strictly, against a dictionary, the rules
alone agree on about two words in three; with `en.vbd`, about nineteen in twenty. Italian spelling is
nearly a phonetic transcription already, and leaves out only which E and O are open and, sometimes,
where the stress falls. That is what `it.vbd` is for.

**Stress.** Which syllable a word leans on is guessed from its spelling: endings that fix it
(`-ity`, `-ic`, `-ency`, `-tion`), a rule for a prefixed stem carrying an agentive ending
(`comPUTer`, `imPORTant`, `conTAINer` - but `CONfidence`, which has no such ending), a short list of
words the rules miss, and the first syllable otherwise. Italian is penultimate instead - right most
of the time, and an accent when it is not.

Unstressed vowels are deliberately **not** reduced to a schwa. It was built and listened to: a 60 ms
schwa on a formant voice carries almost nothing, and it cost more in intelligibility than it bought
in rhythm. The length contrast between a leaned-on syllable and its neighbours therefore comes from
`stress_stretch` in `prosody.rs` alone, and is smaller than a real mouth's.

**Prosody.** A phrase's pitch starts about two semitones high, comes down quickly over its first
third and then sinks slowly; every stressed syllable is an accent on that line, the last one before
each pause a larger one; and the punctuation has the end - a fall that starts half a second out and
has arrived before the last sound, or a late turn upward for a comma or a question. A question ends
about 1.6× higher than the same words as a statement. The shape was measured from the reading the
unit voice is cut from rather than chosen: `unit_build --melody` prints the plan beside the reader.

A unit voice's rhythm is measured the same way (`--rhythm`): a stressed vowel is hardly longer than
the unit that says it, an unstressed one is shorter, and a phrase slows down in its last syllable.
The formant voice keeps its own table and its own stretch.

**Synthesis, by formants.** A Klatt cascade: a glottal pulse, differentiated for lip radiation,
through five resonators, a nasal pole and zero that cancel until something is nasal, and a parallel
frication branch joined at the end.

**Synthesis, by units.** Each phoneme is the second half of one diphone and the first half of the
next, their frames laid along the time the plan gave it and interpolated between. A stop's release
keeps its recorded speed while the closure before it takes up the slack. The excitation is a pulse
train at the plan's pitch, smeared by three all-pass sections, as far up the band as the frame says
the sound was still voice; above that it is noise puffed out at each pulse, and plain noise where
the frame says the sound was unvoiced. A bare pulse train buzzes, and beside it this was plainly the
better one. Last comes the post-filter a telephone codec ends with, which pushes down what lies
between the formant peaks.

**A rich voice.** `unit_build --rich` also keeps what each cut's frames leave behind of the
recording once the tract and the loudness are taken out, and the place of every glottal pulse. A
voice that carries them is spoken with them: a voiced stretch is the recording's own glottal cycles,
each laid whole around a pulse at the plan's pitch and overlapping its neighbours, and an unvoiced
one is the recording's own burst or hiss played straight. It is the difference between a voice
excited by something made up and one excited by what a throat did, and it costs bytes. To cost fewer,
only the lower half of the band is kept, as every other sample, and each sample is four bits naming
one of sixteen levels the builder settles on for that voice; the silent samples in between are what
fills the upper half, with the lower half's mirror image. `voices/en-female-rich.vbu` is 870 KB
where the plain voice is 217 KB, and `voices/it-female-rich.vbu` is 748 KB where the plain one is
185 KB. `--leftover-bits` and `--leftover-whole` trade size for closeness: all of it at eight bits is
2.7 MB.

## The three voice rows

A voice is a row of numbers describing a body, and no code downstream asks who is speaking:

- **man** - the reference. F0 108 Hz, tract 1.0.
- **woman** - F0 196 Hz and a tract 17% shorter, so every formant moves up with it. Pitch alone
  does not do this: a man's voice pitched up sounds like a man on helium, because the formants
  should not have moved with it.
- **ai** - the same body with the imperfections set to zero. No jitter, no shimmer, pitch snapped to
  whole tones, narrow bandwidths, a flat delivery, and real gaps between words. People do not sound
  like that, and the ear notices.

With a unit voice, `f0`, `range`, `rate`, `quantize`, `jitter`, `shimmer` and `breath` mean what they
always did, and `tract` plays the units faster or slower, which moves every formant.

## Italian's own sounds

**Italian** has seven vowels, with an open and a closed E and O, and its doubled consonants are
sounds of their own: `sette` has a TT, held with the mouth shut, where `sete` has a T. The Italian
voices have recordings of both, and keep each stressed vowel apart from the same vowel unstressed,
which is most of why they can be followed. The letter rules say every unmarked E and O closed;
`it.vbd` has the common words where they are not, said with a northern accent (`nòtte`, `sèmbra`,
`meccànico`). An accent written in the text counts too: è and ò are open, é and ó closed.

## Writing a pronunciation

ARPABET, the names in `PHONEMES`, space separated. A stress digit is optional: `1` is the accent,
`2` a secondary one that is only an accent where nothing claims primary, `0` or a bare name neither.
Write no digits at all and the word is stressed by the same guess as any other. An entry that
spells nothing sayable falls back to the letter rules, because losing a word is worse than saying
it wrong.

If a whole line has to be exactly right, hand in its phonemes directly:
`parse_phonemes` reads them into segments for `plan_utterance`, and any phonemizer that writes
ARPABET will do.

## Across platforms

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

## Making a unit voice

A voice is cut from recordings of one speaker and a phoneme-level alignment of them, by
`examples/unit_build.rs`, in well under a minute for a few hours of speech. What decides whether the
result is speech or noise, in the order it was learned:

- **Where the sound boundaries fall matters more than everything else together.** The builder
  re-draws every boundary it is given - three bell curves per phoneme, a Viterbi pass, fifteen
  rounds - and a voice cut without that is unintelligible.
- **An even reading beats an expressive one.** The voices here are cut from sentences read by
  text-to-speech models: 3,300 for English, chosen to say every pair of phonemes several times, and
  2,400 for Italian. The same builder on a 24-hour audiobook does clearly worse.
- **Half the band is half the voice.** At 11 kHz the file is a third smaller and every /s/ is a
  lisp: a sibilant lives between 4 and 8 kHz. The voice is cut at the recordings' own 22 kHz.
- **What does not matter:** keeping several recordings of a pair and choosing between them, picking
  units by pitch, and how far a unit is stretched.

`--ladder` renders one sentence four ways for an ear, and `--probe` renders held-out sentences five
ways for a recognizer. A recognizer's transcript cannot tell a good voice from a bad one; how likely
it finds the true sentence given the audio can, and that is what was used.

## Known limits, in full

- **Pronunciation is rules and word lists.** English words outside both can come out wrong: `yacht`
  and `choir` do. `tests/letters.rs` lists known misses rather than hiding them, and your own
  `lexicon` is the way to fix one.
- **So is stress.** Without a dictionary entry, `REGister` and `RESTaurant` only land on the right
  syllable because they are written down by hand in `src/word_stress.rs`. Italian is assumed
  penultimate unless an accent or `it.vbd` says otherwise.
- **No reading of numbers, or of abbreviations beyond titles.**
- **Recorded voices have a metallic edge.** A plain voice's excitation is pulses and noise, not a
  throat. A rich one has less of it and is four times the size.
- **Not yet run on a microcontroller**, though the numbers say it should fit an ESP32. `UnitStream` hands out a line 32 samples at a time at the
  voice's own 22,050 Hz and allocates nothing once started, but the front end and the plan still use
  `std` and the heap. `render_speech` renders the whole line into a buffer.
- **Plosive releases ship off** (`burst: 0.0`) in the formant voices: a stop release was heard as a
  click at every level, so a word-initial /t/ leans on its aspiration instead. Turn `burst` up to add
  them; the timing is identical either way.
- **Two languages.** A third is a table, not an architecture change.
- **No singing, no whispering**, no emotion beyond emphasis.
