//! VoiceBox - a small speech synthesizer with no model in it. Text in, samples out.
//!
//! ```
//! use voicebox::{render_speech, Options, Voice};
//! let speech = render_speech("Hull integrity at thirty percent.", &Options::voice(Voice::ai()));
//! assert!(speech.duration > 1.0);
//! ```

mod dictionary;
mod english;
mod italian;
mod lexicon;
mod math;
mod phonemes;
mod prosody;
mod rng;
mod segment;
mod speech;
mod stress;
mod synth;
mod text;
mod titles;
mod unit_synth;
mod unit_voice;
mod voices;
mod wav;
mod word_stress;

// the public face: re-exports only, nothing is defined here.
pub use dictionary::{Dictionary, DictionaryError};
pub use english::word_to_phonemes as english_phonemes;
pub use italian::word_to_phonemes as italian_phonemes;
pub use lexicon::parse_phonemes;
pub use phonemes::{is_voiced, is_vowel, kin, phoneme, Kind, Phoneme, PHONEMES};
pub use prosody::{
    pitch_at, plan_timed, plan_utterance, Atom, AtomKind, PhoneSpan, PitchPoint, Plan, Syllable,
    MIN_AUDIBLE_GAP, SILENCE,
};
pub use segment::{Phone, Segment};
pub use speech::{render_speech, speech_duration, Options, Speech, DEFAULT_SAMPLE_RATE};
pub use stress::{NONE, NUCLEAR, STRESSED};
pub use synth::{render_utterance, DEFAULT_SEED};
pub use text::{text_to_segments, text_to_segments_with, Lang};
pub use unit_synth::{render_unit_plan, unit_lengths, Tube, UnitStream, UNIT_BLOCK};
pub use unit_voice::{
    Halves, Leftover, Span, Unit, UnitError, UnitFrame, UnitParts, UnitVoice, MAX_ORDER,
};
pub use voices::{Voice, VOICE_NAMES};
pub use wav::encode_wav;
