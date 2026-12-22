// which syllable of a word carries the stress. spelling decides it, so this file has heard of letters and nothing below text.rs has. a wrong stress reads as a foreign accent.

use crate::phonemes::is_vowel;

// one entry per syllable: the index of its vowel in the phoneme list.
pub fn syllable_indices(phones: &[&str]) -> Vec<usize> {
    (0..phones.len()).filter(|&i| is_vowel(phones[i])).collect()
}

// endings that fix the stress a set number of syllables back from the last one: the number is how many syllables the ending itself spends.
const SUFFIX_BACK: [(&str, usize); 14] = [
    ("GRAPHY", 2),
    ("ESQUE", 0),
    ("ENCY", 2),
    ("ANCY", 2),
    ("ICAL", 2),
    ("ETTE", 0),
    ("ITY", 2),
    ("IFY", 2),
    ("OGY", 2),
    ("ICS", 1),
    ("ESE", 0),
    ("EER", 0),
    ("OON", 0),
    ("IC", 1),
];

// prefixes that never take the stress themselves. A is deliberately absent: it would catch ANcestor and AMplifier.
const UNSTRESSED_PREFIXES: [&str; 16] = [
    "PRE", "CON", "COM", "PRO", "PER", "SUR", "FOR", "SUB", "BE", "DE", "RE", "EX", "IN", "IM",
    "DI", "OB",
];

// agentive and participial endings: they hang off a verb stem and leave the stress on it.
const STEM_ENDINGS: [&str; 5] = ["ANCE", "ANT", "ER", "OR", "EN"];

// -ATOR hangs off an -ATE verb and inherits that verb's stress, which the default already finds.
const STEM_BLOCKED: [&str; 2] = ["ATOR", "ATORS"];

// words where the prefix rule finds a prefix that is not one - REgister is not re+gister.
const NOT_PREFIXED: [&str; 8] = [
    "REGISTER",
    "REGISTERS",
    "REGISTERED",
    "RELEVANT",
    "RESTAURANT",
    "RESTAURANTS",
    "DICTATOR",
    "DICTATORS",
];

// words the rules above get wrong and that are common enough not to tolerate, leaning on their second syllable.
const ON_SECOND: [&str; 83] = [
    "ABOUT",
    "ABOVE",
    "AGAIN",
    "AGAINST",
    "AGO",
    "ALERT",
    "ALONE",
    "ALONG",
    "ALTHOUGH",
    "AMONG",
    "ANOTHER",
    "AROUND",
    "ASIDE",
    "AWAY",
    "BECAUSE",
    "BECOME",
    "BEFORE",
    "BEGIN",
    "BEHIND",
    "BELIEVE",
    "BELOW",
    "BENEATH",
    "BESIDE",
    "BETWEEN",
    "BEYOND",
    "CONTAIN",
    "CONTROL",
    "DECIDE",
    "DEPEND",
    "DESTROY",
    "DETECT",
    "DEVELOP",
    "DEVELOPED",
    "DEVELOPING",
    "DEVELOPMENT",
    "DIRECT",
    "ENGAGE",
    "ENOUGH",
    "ESCAPE",
    "EXCEPT",
    "FORGET",
    "FORGOT",
    "HELLO",
    "IGNORE",
    "INSIDE",
    "OBTAIN",
    "OCCUR",
    "PATROL",
    "PERHAPS",
    "POLICE",
    "PREPARE",
    "PROTECT",
    "PROVIDE",
    "RECEIVE",
    "RELEASE",
    "REMAIN",
    "REMOVE",
    "REPAIR",
    "REPEAT",
    "REPLACE",
    "REPORT",
    "REQUEST",
    "REQUIRE",
    "RESPOND",
    "RESULT",
    "RETREAT",
    "RETURN",
    "REVEAL",
    "REVIEW",
    "SECURE",
    "TODAY",
    "TONIGHT",
    "UNTIL",
    "UPON",
    "WITHOUT",
    "PERCENT",
    "IMMEDIATE",
    "WITHDRAWAL",
    "DETECTED",
    "INITIATE",
    "REMAINING",
    "GOODBYE",
    "GOODBYES",
];

fn written_stress(word: &str) -> Option<usize> {
    if word == "RECOMMEND" {
        return Some(2);
    }
    ON_SECOND.contains(&word).then_some(1)
}

fn ends_with_any(word: &str, endings: &[&str]) -> bool {
    endings
        .iter()
        .any(|e| word.len() > e.len() && word.ends_with(e))
}

// the index into `phones` of the stressed vowel, or None for a word with no vowel.
pub fn english_stress(word: &str, phones: &[&str]) -> Option<usize> {
    let nuclei = syllable_indices(phones);
    let n = nuclei.len();
    if n <= 1 {
        return nuclei.first().copied();
    }

    // english never leans on a schwa, so a rule that lands on one is refused rather than followed.
    let pick = |at: isize| -> Option<usize> {
        if at < 0 || at as usize >= n {
            return None;
        }
        let i = nuclei[at as usize];
        (phones[i] != "AX").then_some(i)
    };
    let n = n as isize;

    // -TION, -SION, -CIAN: the stress lands on the syllable immediately before the ending, always. matched on sound, where the ending is unambiguous.
    let len = phones.len();
    let ends_in_tion = len >= 3
        && phones[len - 1] == "N"
        && phones[len - 2] == "AX"
        && (phones[len - 3] == "SH" || phones[len - 3] == "ZH");
    if ends_in_tion {
        if let Some(at) = pick(n - 2) {
            return Some(at);
        }
    }

    if let Some(at) = written_stress(word).and_then(|w| pick(w as isize)) {
        return Some(at);
    }

    for (suffix, back) in SUFFIX_BACK {
        if !word.ends_with(suffix) || word.len() <= suffix.len() {
            continue;
        }
        if let Some(at) = pick(n - 1 - back as isize) {
            return Some(at);
        }
    }

    // a prefixed stem carrying an agentive ending keeps the stress on the stem, which is the syllable straight after the prefix - comPUTer, imPORTant.
    if n >= 3
        && !NOT_PREFIXED.contains(&word)
        && !ends_with_any(word, &STEM_BLOCKED)
        && ends_with_any(word, &STEM_ENDINGS)
        && UNSTRESSED_PREFIXES.iter().any(|p| word.starts_with(p))
    {
        if let Some(at) = pick(1) {
            return Some(at);
        }
    }

    // otherwise the first syllable, unless it is a schwa: nothing is ever stressed on one.
    nuclei
        .iter()
        .copied()
        .find(|&i| phones[i] != "AX")
        .or(Some(nuclei[0]))
}

pub fn italian_stress(word: &str, phones: &[&str]) -> Option<usize> {
    let nuclei = syllable_indices(phones);
    if nuclei.len() <= 1 {
        return nuclei.first().copied();
    }
    // a word ending in an I and one more vowel is nearly always stressed before the I: `STOria`, `STUdio`. the ones that are not, `farmaCIa`, want a lexicon entry or an accent.
    let ends_in_i =
        phones.len() >= 2 && phones[phones.len() - 2] == "IY" && is_vowel(phones[phones.len() - 1]);
    if ends_in_i && nuclei.len() >= 3 {
        return Some(nuclei[nuclei.len() - 3]);
    }
    // endings that put a long word's stress one syllable further back: `meccanico`, `possibile`, `bellissimo`. three syllables split, `amico` against `pubblico`, and want the dictionary.
    let back = [
        "ICO", "ICA", "ICI", "ICHE", "ABILE", "IBILE", "EVOLE", "ABILI", "IBILI", "EVOLI",
    ]
    .iter()
    .any(|e| word.to_uppercase().ends_with(e))
        && nuclei.len() >= 4
        || ["ISSIMO", "ISSIMA", "ISSIMI", "ISSIME"]
            .iter()
            .any(|e| word.to_uppercase().ends_with(e));
    if back && nuclei.len() >= 3 {
        return Some(nuclei[nuclei.len() - 3]);
    }
    // penultimate far more often than not.
    Some(nuclei[nuclei.len() - 2])
}
