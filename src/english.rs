// english spelling to phonemes: an ordered list of context rules walked left to right over a word, first match wins.
//
// notation and most of the rules are from NRL Report 7948 (Elovitz et al., 1976, US Naval Research Laboratory - a government work, public domain), which reported ~90% of words correct on ordinary text.
//
// A rule is (left, match, right, phonemes). `match` is literal letters. The contexts are patterns:
//
//   (space)  a word boundary
//   #        one or more vowel letters
//   :        zero or more consonant letters
//   ^        one consonant letter
//   .        one voiced consonant
//   +        one front vowel (E, I, Y)
//   &        one sibilant
//   @        a consonant that kills the Y in a long U (T, S, R, D, L, Z, N, J, TH, CH, SH)
//   %        a suffix (E, ER, ES, ED, ING, ELY)
//
// Left contexts read right-to-left from the match; right contexts read left-to-right after it.
// An empty context matches anything. Order inside a letter is priority: specific before general,
// and every letter ends with a catch-all so the walk can never stall.

use crate::segment::{phones, Phone};

const SUFFIXES: [&[u8]; 6] = [b"ELY", b"ING", b"ES", b"ED", b"ER", b"E"];

fn is_v(c: Option<u8>) -> bool {
    matches!(c, Some(b'A' | b'E' | b'I' | b'O' | b'U' | b'Y'))
}
fn is_c(c: Option<u8>) -> bool {
    matches!(c, Some(x) if x.is_ascii_uppercase() && !matches!(x, b'A' | b'E' | b'I' | b'O' | b'U'))
}
fn is_voiced(c: Option<u8>) -> bool {
    matches!(c, Some(x) if b"BDVGJLMNRWZ".contains(&x))
}
fn is_front(c: Option<u8>) -> bool {
    matches!(c, Some(b'E' | b'I' | b'Y'))
}
fn is_sibilant(c: Option<u8>) -> bool {
    matches!(c, Some(x) if b"SCGZXJ".contains(&x))
}
fn is_u_killer(c: Option<u8>) -> bool {
    matches!(c, Some(x) if b"TSRDLZNJ".contains(&x))
}

fn at(s: &[u8], k: isize) -> Option<u8> {
    if k < 0 {
        None
    } else {
        s.get(k as usize).copied()
    }
}

// walk the pattern backwards from the character just before the match.
fn match_left(s: &[u8], i: usize, pat: &str) -> bool {
    let mut k = i as isize - 1;
    for &c in pat.as_bytes().iter().rev() {
        match c {
            b'#' => {
                if !is_v(at(s, k)) {
                    return false;
                }
                while k >= 0 && is_v(at(s, k)) {
                    k -= 1;
                }
            }
            b':' => {
                while k >= 0 && is_c(at(s, k)) {
                    k -= 1;
                }
            }
            b'^' => {
                if !is_c(at(s, k)) {
                    return false;
                }
                k -= 1;
            }
            b'.' => {
                if !is_voiced(at(s, k)) {
                    return false;
                }
                k -= 1;
            }
            b'+' => {
                if !is_front(at(s, k)) {
                    return false;
                }
                k -= 1;
            }
            b'&' => {
                if at(s, k) == Some(b'H') && matches!(at(s, k - 1), Some(b'C' | b'S')) {
                    k -= 2;
                } else if is_sibilant(at(s, k)) {
                    k -= 1;
                } else {
                    return false;
                }
            }
            b'@' => {
                if at(s, k) == Some(b'H') && matches!(at(s, k - 1), Some(b'T' | b'C' | b'S')) {
                    k -= 2;
                } else if is_u_killer(at(s, k)) {
                    k -= 1;
                } else {
                    return false;
                }
            }
            _ => {
                if at(s, k) != Some(c) {
                    return false;
                }
                k -= 1;
            }
        }
    }
    true
}

fn match_right(s: &[u8], j: usize, pat: &str) -> bool {
    let mut k = j as isize;
    let len = s.len() as isize;
    for &c in pat.as_bytes() {
        match c {
            b'#' => {
                if !is_v(at(s, k)) {
                    return false;
                }
                while k < len && is_v(at(s, k)) {
                    k += 1;
                }
            }
            b':' => {
                while k < len && is_c(at(s, k)) {
                    k += 1;
                }
            }
            b'^' => {
                if !is_c(at(s, k)) {
                    return false;
                }
                k += 1;
            }
            b'.' => {
                if !is_voiced(at(s, k)) {
                    return false;
                }
                k += 1;
            }
            b'+' => {
                if !is_front(at(s, k)) {
                    return false;
                }
                k += 1;
            }
            b'&' => {
                if at(s, k) == Some(b'H') && matches!(at(s, k + 1), Some(b'C' | b'S')) {
                    k += 2;
                } else if is_sibilant(at(s, k)) {
                    k += 1;
                } else {
                    return false;
                }
            }
            b'@' => {
                if is_u_killer(at(s, k)) {
                    k += 1;
                } else {
                    return false;
                }
            }
            b'%' => {
                let rest = &s[(k.max(0) as usize).min(s.len())..];
                match SUFFIXES.iter().find(|suf| rest.starts_with(suf)) {
                    Some(suf) => k += suf.len() as isize,
                    None => return false,
                }
            }
            _ => {
                if at(s, k) != Some(c) {
                    return false;
                }
                k += 1;
            }
        }
    }
    true
}

type Rule = (&'static str, &'static str, &'static str, &'static str);

// grouped by the letter each rule starts on, which is also how it is searched.
static RULES: &[Rule] = &[
    // ---- A -----------------------------------------------------------------
    (" ", "A", " ", "AX"),
    (" ", "ARE", " ", "AA R"),
    (" ", "AR", "O", "AX R"),
    ("", "AR", "#", "EH R"),
    ("^", "AS", "#", "EY S"),
    ("", "A", "WA", "AX"),
    ("", "AW", "", "AO"),
    (" :", "ANY", "", "EH N IY"),
    ("", "A", "^+#", "EY"),
    ("#:", "ALLY", " ", "AX L IY"),
    (" ", "AL", "#", "AX L"),
    ("", "AGAIN", "", "AX G EH N"),
    ("#:", "AG", "E", "IH JH"),
    ("", "A", "^+:#", "AE"),
    (" :", "A", "^+ ", "EY"),
    ("", "A", "^%", "EY"),
    (" ", "ARR", "", "AX R"),
    ("", "ARR", "", "AE R"),
    (" :", "AR", " ", "AA R"),
    ("", "AR", " ", "ER"),
    ("", "AR", "", "AA R"),
    ("", "AIR", "", "EH R"),
    ("", "AI", "", "EY"),
    (" ", "AY", "", "EY"),
    ("", "AU", "", "AO"),
    ("#:", "AL", " ", "AX L"),
    ("#:", "ALS", " ", "AX L Z"),
    ("", "ALK", "", "AO K"),
    ("", "AL", "^", "AO L"),
    (" :", "ABLE", "", "EY B AX L"),
    ("", "ABLE", "", "AX B AX L"),
    ("", "ANG", "+", "EY N JH"),
    ("", "A", "", "AE"),
    // ---- B -----------------------------------------------------------------
    ("", "BYES", " ", "B AY Z"),
    ("", "BYE", " ", "B AY"),
    ("", "BYE", "BYE", "B AY"),
    (" ", "BE", "^#", "B IH"),
    (" ", "BEING", "", "B IY IH NG"),
    (" ", "BOTH", " ", "B OW TH"),
    (" ", "BUS", "#", "B IH Z"),
    ("", "BUIL", "", "B IH L"),
    ("", "B", "B", ""),
    ("", "B", "", "B"),
    // ---- C -----------------------------------------------------------------
    (" ", "CH", "^", "K"),
    ("^E", "CH", "", "K"),
    ("", "CH", "", "CH"),
    (" S", "CI", "#", "S AY"),
    ("", "CI", "A", "SH"),
    ("", "CI", "O", "SH"),
    ("", "CI", "EN", "SH"),
    ("", "CITY", "", "S IH T IY"),
    ("", "C", "+", "S"),
    ("", "CK", "", "K"),
    ("", "COM", "%", "K AH M"),
    ("", "C", "C", ""),
    ("", "C", "", "K"),
    // ---- D -----------------------------------------------------------------
    ("#:", "DED", " ", "D IH D"),
    (".E", "D", " ", "D"),
    ("#:^E", "D", " ", "T"),
    (" ", "DE", "^#", "D IH"),
    (" ", "DO", " ", "D UW"),
    (" ", "DOES", "", "D AH Z"),
    (" ", "DOING", "", "D UW IH NG"),
    (" ", "DOW", "", "D AW"),
    ("", "DU", "A", "JH UW"),
    ("", "D", "D", ""),
    ("", "D", "", "D"),
    // ---- E -----------------------------------------------------------------
    // the silent final E.
    ("#:", "E", " ", ""),
    ("'^:", "E", " ", ""),
    (" :", "E", " ", "IY"),
    ("#", "ED", " ", "D"),
    ("#:", "E", "D ", ""),
    ("", "EV", "ER", "EH V"),
    ("", "E", "^%", "IY"),
    ("", "ERI", "#", "IY R IY"),
    ("", "ERI", "", "EH R IH"),
    ("#:", "ER", "#", "ER"),
    ("", "ER", "#", "EH R"),
    ("", "ER", "", "ER"),
    (" ", "EVEN", "", "IY V EH N"),
    ("#:", "E", "W", ""),
    ("@", "EW", "", "UW"),
    ("", "EW", "", "Y UW"),
    ("", "E", "O", "IY"),
    ("#:&", "ES", " ", "IH Z"),
    ("#:", "E", "S ", ""),
    ("#:", "ELY", " ", "L IY"),
    ("#:", "EMENT", "", "M EH N T"),
    ("", "EFUL", "", "F UH L"),
    ("", "EE", "", "IY"),
    ("", "EARN", "", "ER N"),
    (" ", "EAR", "^", "ER"),
    ("", "EAD", "", "EH D"),
    ("#:", "EA", " ", "IY AX"),
    ("", "EA", "SU", "EH"),
    ("", "EA", "", "IY"),
    ("", "EIGH", "", "EY"),
    ("", "EI", "", "IY"),
    (" ", "EYE", "", "AY"),
    ("", "EY", "", "IY"),
    ("", "EU", "", "Y UW"),
    ("", "E", "", "EH"),
    // ---- F -----------------------------------------------------------------
    ("", "FUL", "", "F UH L"),
    ("", "F", "F", ""),
    ("", "F", "", "F"),
    // ---- G -----------------------------------------------------------------
    ("", "GIV", "", "G IH V"),
    (" ", "G", "I^", "G"),
    ("", "GE", "T", "G EH"),
    ("SU", "GGES", "", "G JH EH S"),
    ("", "GG", "", "G"),
    (" B#", "G", "", "G"),
    ("", "G", "+", "JH"),
    ("", "GREAT", "", "G R EY T"),
    ("#", "GH", "", ""),
    ("", "G", "", "G"),
    // ---- H -----------------------------------------------------------------
    (" ", "HAV", "", "HH AE V"),
    (" ", "HERE", "", "HH IY R"),
    (" ", "HOUR", "", "AW ER"),
    ("", "HOW", "", "HH AW"),
    ("", "H", "#", "HH"),
    ("", "H", "", ""),
    // ---- I -----------------------------------------------------------------
    (" ", "IN", "", "IH N"),
    (" ", "I", " ", "AY"),
    ("", "IN", "D", "AY N"),
    ("", "IER", "", "IY ER"),
    ("#:R", "IED", " ", "IY D"),
    ("", "IED", " ", "AY D"),
    ("", "IEN", "", "IY EH N"),
    ("", "IE", "T", "AY EH"),
    (" :", "I", "%", "AY"),
    ("", "I", "%", "IY"),
    ("", "IE", "", "IY"),
    ("", "I", "^+:#", "IH"),
    ("", "IR", "#", "AY R"),
    ("", "IZ", "%", "AY Z"),
    ("", "IS", "%", "AY Z"),
    ("", "I", "D%", "AY"),
    ("+^", "I", "^+", "IH"),
    ("", "I", "T%", "AY"),
    ("#:^", "I", "^+", "IH"),
    ("", "I", "^+", "AY"),
    ("", "IR", "", "ER"),
    ("", "IGH", "", "AY"),
    ("", "ILD", "", "AY L D"),
    ("", "IGN", " ", "AY N"),
    ("", "IGN", "^", "AY N"),
    ("", "IGN", "%", "AY N"),
    ("", "IQUE", "", "IY K"),
    ("", "I", "", "IH"),
    // ---- J -----------------------------------------------------------------
    ("", "J", "", "JH"),
    // ---- K -----------------------------------------------------------------
    (" ", "K", "N", ""),
    ("", "K", "", "K"),
    // ---- L -----------------------------------------------------------------
    ("", "LO", "C#", "L OW"),
    ("L", "L", "", ""),
    ("#:^", "L", "%", "AX L"),
    ("", "LEAD", "", "L IY D"),
    ("", "L", "", "L"),
    // ---- M -----------------------------------------------------------------
    ("", "MOV", "", "M UW V"),
    ("", "M", "M", ""),
    ("", "M", "", "M"),
    // ---- N -----------------------------------------------------------------
    ("E", "NG", "+", "N JH"),
    ("", "NG", "R", "NG G"),
    ("", "NG", "#", "NG G"),
    ("", "NGL", "%", "NG G AX L"),
    ("", "NG", "", "NG"),
    ("", "NK", "", "NG K"),
    (" ", "NOW", " ", "N AW"),
    ("", "N", "N", ""),
    ("", "N", "", "N"),
    // ---- O -----------------------------------------------------------------
    ("", "OF", " ", "AX V"),
    ("", "OROUGH", "", "ER OW"),
    ("#:", "OR", " ", "ER"),
    ("#:", "ORS", " ", "ER Z"),
    ("", "OR", "", "AO R"),
    (" ", "ONE", "", "W AH N"),
    ("", "OW", "", "OW"),
    (" ", "OVER", "", "OW V ER"),
    ("", "OV", "", "AH V"),
    ("", "O", "^%", "OW"),
    ("", "O", "^EN", "OW"),
    ("", "O", "^I#", "OW"),
    ("", "OL", "D", "OW L"),
    ("", "OUGHT", "", "AO T"),
    ("", "OUGH", "", "AH F"),
    (" ", "OU", "", "AW"),
    ("H", "OU", "S#", "AW"),
    ("", "OUS", "", "AX S"),
    ("", "OUR", "", "AO R"),
    ("", "OULD", "", "UH D"),
    ("^", "OU", "^L", "AH"),
    ("", "OUP", "", "UW P"),
    ("", "OU", "", "AW"),
    ("", "OY", "", "OY"),
    ("", "OING", "", "OW IH NG"),
    ("", "OI", "", "OY"),
    ("", "OOR", "", "AO R"),
    ("", "OOK", "", "UH K"),
    ("", "OOD", "", "UH D"),
    ("", "OO", "", "UW"),
    ("", "O", "E", "OW"),
    ("", "O", " ", "OW"),
    ("", "OA", "", "OW"),
    (" ", "ONLY", "", "OW N L IY"),
    (" ", "ONCE", "", "W AH N S"),
    ("", "ON'T", "", "OW N T"),
    ("C", "O", "N", "AA"),
    ("", "O", "NG", "AO"),
    (" :^", "O", "N", "AH"),
    ("I", "ON", "", "AX N"),
    ("#:", "ON", " ", "AX N"),
    ("#^", "ON", "", "AX N"),
    ("", "O", "ST ", "OW"),
    ("", "OF", "^", "AO F"),
    ("", "OTHER", "", "AH DH ER"),
    ("", "OSS", " ", "AO S"),
    ("#:^", "OM", "", "AH M"),
    ("", "O", "", "AA"),
    // ---- P -----------------------------------------------------------------
    ("", "PH", "", "F"),
    ("", "PEOP", "", "P IY P"),
    ("", "POW", "", "P AW"),
    ("", "PUT", " ", "P UH T"),
    ("", "P", "P", ""),
    ("", "P", "", "P"),
    // ---- Q -----------------------------------------------------------------
    ("", "QUAR", "", "K W AO R"),
    ("", "QU", "", "K W"),
    ("", "Q", "", "K"),
    // ---- R -----------------------------------------------------------------
    (" ", "RE", "^#", "R IY"),
    ("", "R", "R", ""),
    ("", "R", "", "R"),
    // ---- S -----------------------------------------------------------------
    ("", "SH", "", "SH"),
    ("#", "SION", "", "ZH AX N"),
    ("", "SOME", "", "S AH M"),
    ("#", "SUR", "#", "ZH ER"),
    ("", "SUR", "#", "SH ER"),
    ("#", "SU", "#", "ZH UW"),
    ("#", "SSU", "#", "SH UW"),
    ("#", "SED", " ", "Z D"),
    ("#", "S", "#", "Z"),
    ("", "SAID", "", "S EH D"),
    ("^", "SION", "", "SH AX N"),
    ("", "S", "S", ""),
    (".", "S", " ", "Z"),
    ("#:.E", "S", " ", "Z"),
    ("#:^##", "S", " ", "Z"),
    ("#:^#", "S", " ", "S"),
    ("U", "S", " ", "S"),
    (" :#", "S", " ", "Z"),
    (" ", "SCH", "", "S K"),
    ("", "S", "C+", ""),
    ("#", "SM", "", "Z M"),
    ("#", "SN", "'", "Z AX N"),
    ("", "S", "", "S"),
    // ---- T -----------------------------------------------------------------
    (" ", "THE", " ", "DH AX"),
    ("", "TO", " ", "T UW"),
    ("", "THAT", " ", "DH AE T"),
    (" ", "THIS", " ", "DH IH S"),
    (" ", "THEY", "", "DH EY"),
    (" ", "THERE", "", "DH EH R"),
    ("", "THER", "", "DH ER"),
    ("", "THEIR", "", "DH EH R"),
    (" ", "THAN", " ", "DH AE N"),
    (" ", "THEM", " ", "DH EH M"),
    ("", "THESE", " ", "DH IY Z"),
    (" ", "THEN", "", "DH EH N"),
    ("", "THROUGH", "", "TH R UW"),
    ("", "THOSE", "", "DH OW Z"),
    ("", "THOUGH", " ", "DH OW"),
    (" ", "THUS", "", "DH AH S"),
    ("", "TH", "", "TH"),
    ("#:", "TED", " ", "T IH D"),
    ("S", "TI", "#N", "CH"),
    ("", "TI", "O", "SH"),
    ("", "TI", "A", "SH"),
    ("", "TIEN", "", "SH AX N"),
    ("", "TUR", "#", "CH ER"),
    ("", "TU", "A", "CH UW"),
    (" ", "TWO", "", "T UW"),
    ("", "T", "T", ""),
    ("", "T", "", "T"),
    // ---- U -----------------------------------------------------------------
    (" ", "UN", "I", "Y UW N"),
    (" ", "UN", "", "AH N"),
    (" ", "UPON", "", "AX P AO N"),
    ("@", "UR", "#", "UH R"),
    ("", "UR", "#", "Y UH R"),
    ("", "UR", "", "ER"),
    ("", "U", "^ ", "AH"),
    ("", "U", "^^", "AH"),
    ("", "UY", "", "AY"),
    (" G", "U", "#", ""),
    ("G", "U", "%", ""),
    ("G", "U", "#", "W"),
    ("#N", "U", "", "Y UW"),
    ("@", "U", "", "UW"),
    ("", "U", "", "Y UW"),
    // ---- V -----------------------------------------------------------------
    ("", "VIEW", "", "V Y UW"),
    ("", "V", "", "V"),
    // ---- W -----------------------------------------------------------------
    (" ", "WERE", "", "W ER"),
    ("", "WA", "S", "W AA"),
    ("", "WA", "T", "W AA"),
    ("", "WHERE", "", "W EH R"),
    ("", "WHAT", "", "W AA T"),
    ("", "WHOL", "", "HH OW L"),
    ("", "WHO", "", "HH UW"),
    ("", "WH", "", "W"),
    ("", "WAR", "", "W AO R"),
    ("", "WOR", "^", "W ER"),
    ("", "WR", "", "R"),
    ("", "W", "", "W"),
    // ---- X -----------------------------------------------------------------
    (" ", "X", "", "Z"),
    ("", "X", "", "K S"),
    // ---- Y -----------------------------------------------------------------
    ("", "YOUNG", "", "Y AH NG"),
    (" ", "YOU", "", "Y UW"),
    (" ", "YES", "", "Y EH S"),
    (" ", "Y", "", "Y"),
    ("#:^", "Y", " ", "IY"),
    ("#:^", "Y", "I", "IY"),
    (" :", "YE", " ", "AY"),
    (" :", "YE", "S ", "AY"),
    (" :", "YE", "D ", "AY"),
    (" :", "Y", " ", "AY"),
    (" :", "Y", "#", "AY"),
    (" :", "Y", "^+:#", "IH"),
    (" :", "Y", "^#", "AY"),
    ("", "Y", "", "IH"),
    // ---- Z -----------------------------------------------------------------
    ("", "Z", "Z", ""),
    ("", "Z", "", "Z"),
    // ---- Digits ------------------------------------------------------------
    // spoken, not spelled.
    ("", "0", "", "Z IY R OW"),
    ("", "1", "", "W AH N"),
    ("", "2", "", "T UW"),
    ("", "3", "", "TH R IY"),
    ("", "4", "", "F AO R"),
    ("", "5", "", "F AY V"),
    ("", "6", "", "S IH K S"),
    ("", "7", "", "S EH V AX N"),
    ("", "8", "", "EY T"),
    ("", "9", "", "N AY N"),
];

// words the rules get wrong often enough not to tolerate. an entry here is a rule that failed, so a long list means the rules need fixing rather than the list needs growing.
static EXCEPTIONS: &[(&str, &str)] = &[
    ("OF", "AX V"),
    ("THE", "DH AX"),
    ("A", "AX"),
    ("TO", "T UW"),
    ("IS", "IH Z"),
    ("WAS", "W AA Z"),
    ("ARE", "AA R"),
    ("YOU", "Y UW"),
    ("YOUR", "Y AO R"),
    ("ONE", "W AH N"),
    ("TWO", "T UW"),
    ("SAID", "S EH D"),
    ("DOES", "D AH Z"),
    ("DONE", "D AH N"),
    ("GONE", "G AO N"),
    ("SOME", "S AH M"),
    ("COME", "K AH M"),
    ("WHERE", "W EH R"),
    ("THERE", "DH EH R"),
    ("THEIR", "DH EH R"),
    ("WHAT", "W AH T"),
    ("WHO", "HH UW"),
    ("WHOSE", "HH UW Z"),
    ("ONCE", "W AH N S"),
    ("AGAIN", "AX G EH N"),
    ("ANY", "EH N IY"),
    ("MANY", "M EH N IY"),
    ("EYE", "AY"),
    ("FRIEND", "F R EH N D"),
    ("GREAT", "G R EY T"),
    ("HEART", "HH AA R T"),
    ("MOVE", "M UW V"),
    ("LOSE", "L UW Z"),
    ("LIVE", "L IH V"),
    ("GIVE", "G IH V"),
    ("HAVE", "HH AE V"),
    ("BEEN", "B IH N"),
    ("VERY", "V EH R IY"),
    ("WOMAN", "W UH M AX N"),
    ("ENGINE", "EH N JH IH N"),
    ("IRON", "AY ER N"),
    ("ROUTE", "R UW T"),
];

// the rules for one first letter, in priority order. ~30 rules instead of ~330.
fn bucket(c: u8) -> impl Iterator<Item = &'static Rule> {
    RULES.iter().filter(move |r| r.1.as_bytes()[0] == c)
}

// case is folded up because the rules are written in capitals.
pub fn word_to_phonemes(word: &str) -> Vec<Phone> {
    let clean: String = word
        .to_uppercase()
        .chars()
        .filter(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '\'')
        .collect();
    if clean.is_empty() {
        return Vec::new();
    }

    if let Some((_, exact)) = EXCEPTIONS.iter().find(|(w, _)| *w == clean) {
        return phones(exact).map(Phone::plain).collect();
    }

    // the boundary is a real character so a rule can simply write " " and mean it.
    let s = format!(" {clean} ");
    let s = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 1;
    let mut guard = 0;

    while i < s.len() - 1 && guard < 400 {
        guard += 1;
        let hit = bucket(s[i]).find(|(left, m, right, _)| {
            s[i..].starts_with(m.as_bytes())
                && (left.is_empty() || match_left(s, i, left))
                && (right.is_empty() || match_right(s, i + m.len(), right))
        });

        // an unknown character is skipped rather than guessed at. silence beats a wrong noise.
        let Some((_, m, _, spoken)) = hit else {
            i += 1;
            continue;
        };
        out.extend(phones(spoken).map(Phone::plain));
        i += m.len();
    }

    out
}
