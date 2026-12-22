// italian spelling to phonemes. longest match wins, so multi-letter entries sit above the single letters that would swallow their first character. an unmarked E or O is the closed one, è and ò the open ones; a doubled consonant is a phoneme of its own (TT, SS, CCH), never a repeat. the trilled R is not modelled.

use crate::segment::{phones, Phone};
use crate::stress::STRESSED;

fn is_vowel(c: Option<u8>) -> bool {
    matches!(c, Some(b'A' | b'E' | b'I' | b'O' | b'U'))
}

fn is_front(c: Option<u8>) -> bool {
    matches!(c, Some(b'E' | b'I'))
}

// (letters, phonemes, only when the next letter is a front vowel)
static RULES: &[(&str, &str, bool)] = &[
    // Trigraphs and digraphs first - the whole reason this is an ordered list.
    // an elided word keeps the sound its lost vowel gave it: `c'è` is `ci è`, `gl'italiani` is `gli italiani`.
    ("C'", "CH", false),
    ("GL'", "LJ", false),
    ("GLI", "LJ", false),
    ("GN", "NJ", false),
    ("SCI", "SH", false),
    ("SCE", "SH E", false),
    ("CQU", "KK W", false),
    ("SCH", "S K", false),
    ("CHE", "K E", false),
    ("CH", "K", false),
    ("GHE", "G E", false),
    ("GH", "G", false),
    ("CIA", "CH AA", false),
    ("CIE", "CH E", false),
    ("CIO", "CH O", false),
    ("CIU", "CH UW", false),
    ("GIA", "JH AA", false),
    ("GIE", "JH E", false),
    ("GIO", "JH O", false),
    ("GIU", "JH UW", false),
    ("QU", "K W", false),
    // soft and hard C and G: the following letter decides.
    ("C", "CH", true),
    ("C", "K", false),
    ("G", "JH", true),
    ("G", "G", false),
    // Z is an affricate. Voicing is lexical and unwritten; the voiceless one is far more common.
    ("Z", "TS", false),
    // S is voiced between vowels and voiceless everywhere else.
    ("S", "S", false),
    ("A", "AA", false),
    ("E", "E", false),
    ("I", "IY", false),
    ("O", "O", false),
    ("U", "UW", false),
    ("B", "B", false),
    ("D", "D", false),
    ("F", "F", false),
    ("H", "", false), // silent, always, with no exceptions worth the line
    ("L", "L", false),
    ("M", "M", false),
    ("N", "N", false),
    ("P", "P", false),
    ("R", "R", false),
    ("T", "T", false),
    ("V", "V", false),
    // Not native, but they turn up in loanwords and in a spaceship's vocabulary.
    ("J", "Y", false),
    ("K", "K", false),
    ("W", "V", false),
    ("X", "K S", false),
    ("Y", "IY", false),
    ("0", "DZ EH R O", false),
    ("1", "UW N O", false),
    ("2", "D UW E", false),
    ("3", "T R EH", false),
    ("4", "K W AA TT R O", false),
    ("5", "CH IY N K W E", false),
    ("6", "S EH IY", false),
    ("7", "S EH TT E", false),
    ("8", "AO TT O", false),
    ("9", "N AO V E", false),
];

// how an accented letter is said: the grave is the open vowel, every other accent only places the stress.
#[derive(Clone, Copy, PartialEq)]
enum Accent {
    None,
    Stress,
    Open,
}

// an accented vowel is its plain letter, said with the word's stress: italian writes the accent exactly where its penultimate habit fails, as in `città` and `perché`, and a dictionary writes it everywhere.
fn plain(c: char) -> (char, Accent) {
    match c {
        'À' | 'Á' => ('A', Accent::Stress),
        'È' | 'Ò' => (if c == 'È' { 'E' } else { 'O' }, Accent::Open),
        'É' => ('E', Accent::Stress),
        'Ì' | 'Í' => ('I', Accent::Stress),
        'Ó' => ('O', Accent::Stress),
        'Ù' | 'Ú' => ('U', Accent::Stress),
        other => (other, Accent::None),
    }
}

// the sound a consonant makes when its letter is doubled, or when italian holds it between vowels anyway.
fn held(name: &'static str) -> &'static str {
    match name {
        "P" => "PP",
        "B" => "BB",
        "T" => "TT",
        "D" => "DD",
        "K" => "KK",
        "G" => "GG",
        "S" => "SS",
        "SH" => "SSH",
        "F" => "FF",
        "V" => "VV",
        "M" => "MM",
        "N" => "NN",
        "L" => "LL",
        "R" => "RR",
        "CH" => "CCH",
        "JH" => "JJH",
        "TS" => "TTS",
        "DZ" => "DDZ",
        other => other,
    }
}

fn open(name: &'static str) -> &'static str {
    match name {
        "E" => "EH",
        "O" => "AO",
        other => other,
    }
}

pub fn word_to_phonemes(word: &str) -> Vec<Phone> {
    let letters: Vec<(char, Accent)> = word
        .to_uppercase()
        .replace('\u{2019}', "'")
        .chars()
        .map(plain)
        .filter(|(c, _)| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '\'')
        .collect();
    let clean: String = letters.iter().map(|&(c, _)| c).collect();
    // a word of one vowel has nowhere else to put its stress, and the commonest of them, `è`, carries none in a sentence.
    let several = letters
        .iter()
        .filter(|&&(c, _)| is_vowel(Some(c as u8)))
        .count()
        > 1;
    let s = clean.as_bytes();
    let marked: Vec<Accent> = letters.iter().map(|&(_, m)| m).collect();
    let at = |k: isize| {
        if k < 0 {
            None
        } else {
            s.get(k as usize).copied()
        }
    };

    let mut out = Vec::new();
    let mut i = 0usize;
    let mut guard = 0;

    while i < s.len() && guard < 400 {
        guard += 1;
        // a doubled consonant is one sound, held: `canne` is not `can-ne`. what sound, the letter after the pair decides: the GG of `oggi` is soft because of the I.
        let here = Some(s[i]);
        let doubled = !is_vowel(here) && s[i].is_ascii_uppercase() && at(i as isize + 1) == here;
        let from = i + usize::from(doubled);
        let hit = RULES.iter().find(|(letters, _, front)| {
            s[from..].starts_with(letters.as_bytes())
                && (!front || is_front(at((from + letters.len()) as isize)))
        });
        let Some(&(letters, spoken, _)) = hit else {
            i += 1;
            continue;
        };

        let before = at(i as isize - 1);
        let next = at((from + letters.len()) as isize);
        let last_pair = from + letters.len() + 1 == s.len() && marked[s.len() - 1] == Accent::None;
        let spoken = match letters {
            // Intervocalic S voices. It needs the letter BEFORE as well as the one after, and nothing else in this table does.
            "S" if !doubled && is_vowel(before) && is_vowel(next) => "Z",
            // the I of GLI and SCI is only a spelling before another vowel - `aglio`, `sciarpa` - and a vowel of its own everywhere else: `gli`, `uscire`.
            "GLI" if !is_vowel(next) => "LJ IY",
            "SCI" if !is_vowel(next) => "SH IY",
            // an I leaning on the vowel after it is a glide, `piede`, `chiesa`; at the very end of a word the two keep a syllable each, `storia`, `mio`, but not after CH and GH, where the I is only spelling: `vecchia`.
            "I" if is_vowel(next)
                && (!last_pair || before == Some(b'H'))
                && marked[from] == Accent::None =>
            {
                "Y"
            }
            // a U leaning on the vowel after it glides the same way, `guerra`, `fuoco`, `uomo`; at the end of a word it keeps its syllable, `tuo`, except after a G: `segue`.
            "U" if is_vowel(next)
                && (!last_pair || before == Some(b'G'))
                && marked[from] == Accent::None =>
            {
                "W"
            }
            // the O of UO and the E of IE are the open ones, `fuoco`, `piede`, unless an accent says otherwise.
            "O" | "E"
                if before == Some(if letters == "O" { b'U' } else { b'I' })
                    && from + 1 < s.len()
                    && marked[from] == Accent::None =>
            {
                if letters == "O" {
                    "AO"
                } else {
                    "EH"
                }
            }
            _ => spoken,
        };
        // between two vowels italian holds a Z and an SC as if they were written twice: `azione`, `pesce`.
        let hold = doubled || (is_vowel(before) && matches!(letters, "Z" | "SCI" | "SCE"));

        // the accent sits on a letter; the stress goes to the vowel that letter spells, and a grave opens it.
        let accent = (from..from + letters.len())
            .map(|k| marked[k])
            .find(|&m| m != Accent::None)
            .unwrap_or(Accent::None);
        out.extend(phones(spoken).enumerate().map(|(n, name)| {
            let vowel = crate::phonemes::is_vowel(name);
            let name = if hold && n == 0 { held(name) } else { name };
            Phone {
                name: if vowel && accent == Accent::Open {
                    open(name)
                } else {
                    name
                },
                long: false,
                stress: if several && accent != Accent::None && vowel {
                    STRESSED
                } else {
                    0
                },
            }
        }));
        i = from + letters.len();
    }

    out
}
