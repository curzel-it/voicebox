// which syllable a word leans on. every expectation here is a syllable index rather than a vowel name: whether the vowel is the right one is english.rs's business, and several of these words still get it wrong.

use std::collections::HashMap;

use voicebox::{is_vowel, text_to_segments, Lang, Segment, NONE};

fn say(word: &str, lang: Lang) -> Vec<Segment> {
    text_to_segments(word, lang, &HashMap::new())
        .into_iter()
        .filter(|s| matches!(s, Segment::Phone { .. }))
        .collect()
}

// counted in syllables, not in segments: the nth vowel of the word.
fn stressed_syllable(word: &str, lang: Lang) -> Option<usize> {
    say(word, lang)
        .iter()
        .filter(|s| is_vowel(s.name()))
        .position(|s| s.stress() != NONE)
}

fn leans_on(words: &[(&str, usize)]) {
    let wrong: Vec<String> = words
        .iter()
        .filter(|(w, at)| stressed_syllable(w, Lang::En) != Some(*at))
        .map(|(w, at)| {
            format!(
                "{w} should lean on {at}, leans on {:?}",
                stressed_syllable(w, Lang::En)
            )
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

fn all_on(words: &[&str], at: usize) {
    leans_on(&words.iter().map(|w| (*w, at)).collect::<Vec<_>>());
}

#[test]
fn english_word_stress() {
    // the words the first-syllable default got wrong, which is most of the latin half of the language and nearly all of the half a ship computer speaks.
    all_on(
        &[
            "about",
            "because",
            "today",
            "police",
            "contain",
            "report",
            "hello",
            "alert",
            "computer",
            "commander",
            "important",
            "director",
            "forgotten",
            "surrender",
            "develop",
            "integrity",
            "emergency",
        ],
        1,
    );
    // and the words it got right, which are the native ones: a rule that fixes the list above by moving one of these has made things worse.
    all_on(
        &[
            "sector", "pressure", "damage", "critical", "systems", "power", "warning", "oxygen",
            "airlock", "docking", "cargo", "status", "weapon", "shields", "engine",
        ],
        0,
    );
    all_on(&["hull", "breach", "core"], 0);
}

#[test]
fn the_rules_behind_it() {
    // a prefix plus an agentive ending: the stress sits on the stem, the syllable after the prefix.
    all_on(
        &[
            "container",
            "remember",
            "reporter",
            "detector",
            "performer",
            "consultant",
            "importance",
            "perimeter",
        ],
        1,
    );
    // the same prefixes with no such ending keep the stress at the front: the check that stops the prefix rule being applied on its own.
    all_on(
        &[
            "confidence",
            "company",
            "interval",
            "industry",
            "president",
            "excellent",
            "instrument",
        ],
        0,
    );
    // -ATOR hangs off an -ATE verb and keeps that verb's stress.
    all_on(&["regulator", "decorator", "indicator", "commentator"], 0);
    // and the words where the prefix is not one: REgister is not re+gister.
    all_on(&["register", "dictator", "relevant", "restaurant"], 0);
    // endings that fix the stress a set distance from the end of the word.
    leans_on(&[
        ("electric", 1),
        ("physics", 0),
        ("critical", 0),
        ("security", 1),
        ("biology", 1),
        ("identify", 1),
        ("balloon", 1),
        ("engineer", 2),
    ]);
    // -TION is matched on sound rather than spelling, and still wins.
    leans_on(&[("nation", 0), ("information", 2)]);
    // the words the rules still miss, written down by hand.
    leans_on(&[("percent", 1), ("recommend", 2), ("immediate", 1)]);
}

// english never leans on a schwa: a rule that lands on one has been handed a syllable english.rs got wrong, and taking it anyway is worse than missing.
#[test]
fn nothing_is_stressed_on_a_schwa() {
    let on_schwa: Vec<&str> = [
        "withdrawal",
        "banana",
        "integrity",
        "computer",
        "about",
        "emergency",
        "commander",
        "percent",
    ]
    .into_iter()
    .filter(|w| {
        say(w, Lang::En)
            .iter()
            .any(|s| s.stress() != NONE && s.name() == "AX")
    })
    .collect();
    assert!(on_schwa.is_empty(), "stressed on a schwa: {on_schwa:?}");
}

#[test]
fn italian_long_words_lean_back_on_their_endings() {
    for (word, at) in [
        ("meccanico", 1),
        ("politico", 1),
        ("possibile", 1),
        ("bellissimo", 1),
    ] {
        assert_eq!(stressed_syllable(word, Lang::It), Some(at), "{word}");
    }
    // three syllables split, and the rule leaves them alone.
    assert_eq!(stressed_syllable("amico", Lang::It), Some(1), "amico");
}

#[test]
fn italian_is_penultimate() {
    assert_eq!(
        stressed_syllable("finestra", Lang::It),
        Some(1),
        "finestra leans on the second of three"
    );
    assert_eq!(
        stressed_syllable("cane", Lang::It),
        Some(0),
        "a two-syllable word leans on the first"
    );
}
