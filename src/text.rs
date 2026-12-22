// the boundary between writing and speech: above it everything is letters, below it nothing knows what one is. stress is guessed from spelling unless a lexicon entry writes it down - a wrong stress reads as an accent.

use std::collections::HashMap;

use crate::dictionary::Dictionary;
use crate::lexicon::{pronunciations, word_key};
use crate::phonemes::is_vowel;
use crate::segment::{Phone, Segment};
use crate::stress::{NONE, NUCLEAR, STRESSED};
use crate::titles::expand_titles;
use crate::word_stress::{english_stress, italian_stress};
use crate::{english, italian};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    It,
}

impl Lang {
    // anything that is not italian is english, as an unknown language always was.
    pub fn parse(code: &str) -> Self {
        if code.eq_ignore_ascii_case("it") {
            Lang::It
        } else {
            Lang::En
        }
    }

    fn front(self, word: &str) -> Vec<Phone> {
        match self {
            Lang::En => english::word_to_phonemes(word),
            Lang::It => italian::word_to_phonemes(word),
        }
    }

    fn stress(self, word: &str, phones: &[&str]) -> Option<usize> {
        match self {
            Lang::En => english_stress(word, phones),
            Lang::It => italian_stress(word, phones),
        }
    }

    // unstressed by default: flattening these is most of what stops synthetic speech sounding like a list.
    fn function_words(self) -> &'static [&'static str] {
        match self {
            Lang::En => &[
                "THE", "A", "AN", "OF", "TO", "IN", "IS", "IT", "AS", "AT", "BE", "BY", "ON", "OR",
                "AND", "ARE", "BUT", "FOR", "FROM", "HAS", "HAD", "WAS", "WERE", "WITH", "THAT",
                "THIS", "WILL", "WOULD", "CAN", "COULD", "DO", "DOES", "NOT", "NO", "SO", "IF",
                "YOUR", "YOU", "ITS", "THEIR", "THEY", "WE", "I", "MY", "ME", "HE", "SHE", "HIS",
                "HER",
            ],
            Lang::It => &[
                "IL", "LO", "LA", "I", "GLI", "LE", "UN", "UNO", "UNA", "DI", "DA", "IN", "CON",
                "SU", "PER", "TRA", "FRA", "E", "O", "CHE", "NON", "SI", "CI", "NE", "AL", "DEL",
                "NEL", "SUL", "DAL", "COL", "MI", "TI", "LI", "SE", "MA", "HO", "HA", "SONO", "E'",
                "VI", "DELLO", "DELLA", "DELLE", "DEGLI", "DEI", "DALLO", "DALLA", "DALLE",
                "DAGLI", "DAI", "NELLO", "NELLA", "NELLE", "NEGLI", "NEI", "SULLO", "SULLA",
                "SULLE", "SUGLI", "SUI", "ALLO", "ALLA", "ALLE", "AGLI", "AI", "COI", "È",
            ],
        }
    }

    // read aloud rather than spelled.
    fn spoken_symbols(self) -> [(char, &'static str); 6] {
        match self {
            Lang::En => [
                ('%', "PERCENT"),
                ('+', "PLUS"),
                ('&', "AND"),
                ('=', "EQUALS"),
                ('°', "DEGREES"),
                ('/', "SLASH"),
            ],
            Lang::It => [
                ('%', "PERCENTO"),
                ('+', "PIU"),
                ('&', "E"),
                ('=', "UGUALE"),
                ('°', "GRADI"),
                ('/', "BARRA"),
            ],
        }
    }
}

// how long a speaker stops, and what the pitch does arriving. a comma keeps the pitch up: the sentence is not over.
fn break_for(c: char) -> Option<(f32, &'static str)> {
    match c {
        ',' => Some((190.0, ",")),
        ';' | ':' => Some((240.0, ",")),
        '.' => Some((340.0, ".")),
        '!' => Some((340.0, "!")),
        '?' => Some((340.0, "?")),
        _ => None,
    }
}

fn expand_symbols(text: &str, lang: Lang) -> String {
    let mut out = text.to_string();
    for (sym, word) in lang.spoken_symbols() {
        out = out.replace(sym, &format!(" {word} "));
    }
    out
}

// ALL CAPS in a mixed-case line is a shout, *stars* are a lean; both add one step of emphasis.
fn is_emphatic(raw: &str, whole_line_is_caps: bool) -> bool {
    if raw.len() >= 2 && raw.starts_with('*') && raw.ends_with('*') {
        return true;
    }
    if whole_line_is_caps {
        return false;
    }
    raw.chars().count() > 1
        && raw == raw.to_uppercase()
        && raw.bytes().any(|c| c.is_ascii_uppercase())
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\'' || c == '\u{2019}'
}

enum Token<'a> {
    Word(&'a str),
    Break(f32, &'static str),
}

// words keep their apostrophes and the stars that mark emphasis; a break is one punctuation mark; everything else separates.
fn tokens(s: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        let (start, c) = chars[i];
        let starred = c == '*' && chars.get(i + 1).is_some_and(|&(_, n)| is_word_char(n));
        if starred || is_word_char(c) {
            let mut j = i + usize::from(starred);
            while j < chars.len() && is_word_char(chars[j].1) {
                j += 1;
            }
            if j < chars.len() && chars[j].1 == '*' {
                j += 1;
            }
            let end = chars.get(j).map_or(s.len(), |&(b, _)| b);
            out.push(Token::Word(&s[start..end]));
            i = j;
            continue;
        }
        if let Some((dur, cadence)) = break_for(c) {
            out.push(Token::Break(dur, cadence));
        }
        i += 1;
    }
    out
}

pub fn text_to_segments(text: &str, lang: Lang, lexicon: &HashMap<String, String>) -> Vec<Segment> {
    text_to_segments_with(text, lang, lexicon, None)
}

// the same, with a dictionary asked after the host's own lexicon and before the letter rules. a dictionary is for one language; text in any other walks past it.
pub fn text_to_segments_with(
    text: &str,
    lang: Lang,
    lexicon: &HashMap<String, String>,
    dictionary: Option<&Dictionary>,
) -> Vec<Segment> {
    let dictionary = dictionary.filter(|d| d.lang() == lang);
    let said = pronunciations(lexicon);
    let text = expand_titles(text, lang, |word| said.contains_key(word));
    let source = expand_symbols(&text, lang);
    let whole_line_is_caps = source == source.to_uppercase();
    let funcs = lang.function_words();

    let mut out: Vec<Segment> = Vec::new();
    let mut last_break_at = 0;

    for token in tokens(&source) {
        let raw_token = match token {
            Token::Break(dur, cadence) => {
                mark_nuclear(&mut out, last_break_at);
                out.push(Segment::Pause { dur, cadence });
                last_break_at = out.len();
                continue;
            }
            Token::Word(w) => w,
        };

        let bare = raw_token.replace('*', "");
        let upper = word_key(&bare);
        // a lexicon entry answers exactly where the letter rules would have, so everything after this line happens to it unchanged.
        let raw: Vec<Phone> = match said.get(&upper) {
            Some(segments) => segments
                .iter()
                .map(|s| Phone {
                    name: s.name(),
                    long: false,
                    stress: s.stress(),
                })
                .collect(),
            // a dictionary knows where a word's stress falls, but not that a function word in a sentence carries none.
            None => match dictionary.and_then(|d| d.lookup(&upper)) {
                Some(mut phones) => {
                    if funcs.contains(&upper.as_str()) {
                        phones.iter_mut().for_each(|p| p.stress = NONE);
                    }
                    phones
                }
                None => lang.front(&bare),
            },
        };
        if raw.is_empty() {
            continue;
        }

        let mut names: Vec<&'static str> = Vec::new();
        let mut longs = Vec::new();
        let mut marks = Vec::new();
        for p in raw {
            // two of the same consonant is a spelling, not a sound - english has no geminates inside a word. italian does contrast them, which is why its front end flags length instead of repeating the letter.
            if names.last() == Some(&p.name) && !is_vowel(p.name) && !p.long {
                continue;
            }
            names.push(p.name);
            longs.push(p.long);
            marks.push(p.stress);
        }

        // a pronunciation that writes its own stress is taken at its word, function words included; one that does not is guessed at.
        let written = marks.iter().any(|&s| s != NONE);
        let hit = if written || funcs.contains(&upper.as_str()) {
            None
        } else {
            lang.stress(&upper, &names)
        };
        let emph = is_emphatic(raw_token, whole_line_is_caps);

        if !out.is_empty() && !matches!(out.last(), Some(Segment::Pause { .. })) {
            out.push(Segment::Boundary);
        }

        for i in 0..names.len() {
            let stress = if written {
                marks[i]
            } else if hit == Some(i) {
                STRESSED
            } else {
                NONE
            };
            out.push(Segment::Phone {
                name: names[i],
                stress,
                long: longs[i],
                emphatic: emph && stress != NONE,
            });
        }
    }

    mark_nuclear(&mut out, last_break_at);

    // A line with no terminal punctuation still has to stop somewhere.
    if !out.is_empty() && !matches!(out.last(), Some(Segment::Pause { .. })) {
        out.push(Segment::Pause {
            dur: 240.0,
            cadence: ".",
        });
    }

    out
}

// the nuclear accent is the last stressed syllable before a pause, not the loudest: it is where an english sentence puts its turn.
fn mark_nuclear(segments: &mut [Segment], from: usize) {
    let from = from.min(segments.len());
    for s in segments[from..].iter_mut().rev() {
        if let Segment::Phone { stress, .. } = s {
            if *stress == STRESSED {
                *stress = NUCLEAR;
                return;
            }
        }
    }
}
