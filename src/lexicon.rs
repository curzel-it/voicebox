// pronunciation written by hand rather than worked out from spelling: ARPABET with stress digits, AH1 primary, AH2 secondary, AH0 or bare unstressed.

use std::collections::HashMap;

use crate::phonemes::phoneme;
use crate::segment::Segment;
use crate::stress::{NONE, STRESSED};

// how a word is spelled as a key here and in text.rs: upper case, and the curly apostrophe straightened.
pub fn word_key(word: &str) -> String {
    word.to_uppercase().replace('\u{2019}', "'")
}

// a phoneme name and an optional stress digit, and nothing else: `_` is not one of these, because a pause carries a duration a phoneme string cannot spell.
fn token(t: &str) -> Option<(&'static str, u8)> {
    let (name, digit) = match t.as_bytes().last() {
        Some(d @ b'0'..=b'2') => (&t[..t.len() - 1], d - b'0'),
        _ => (t, 0),
    };
    if name.is_empty() || !name.bytes().all(|c| c.is_ascii_uppercase()) {
        return None;
    }
    phoneme(name).map(|p| (p.name, digit))
}

// space-separated so a phoneme string can sit beside a line of dialogue and still be read: HH AH1 L OW.
pub fn parse_phonemes(text: &str) -> Vec<Segment> {
    let key = word_key(text);
    let marks: Vec<(&'static str, u8)> = key.split_whitespace().filter_map(token).collect();

    // one level of word stress is all this pipeline has, so a secondary mark is an accent only where nothing claims primary.
    let primary = marks.iter().any(|m| m.1 == 1);
    marks
        .into_iter()
        .map(|(name, digit)| {
            let stressed = digit == 1 || (digit == 2 && !primary);
            Segment::phone(name, if stressed { STRESSED } else { NONE })
        })
        .collect()
}

// a host's own pronunciations, parsed once per call. an entry that spells nothing sayable is left out, so the word falls back to the letter rules instead of vanishing.
pub fn pronunciations(lexicon: &HashMap<String, String>) -> HashMap<String, Vec<Segment>> {
    lexicon
        .iter()
        .filter_map(|(word, phones)| {
            let segments = parse_phonemes(phones);
            (!segments.is_empty()).then(|| (word_key(word), segments))
        })
        .collect()
}
