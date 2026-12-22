// the two front ends, against words whose pronunciation is not in dispute. every expectation here is something the rules already get right, so a failure means a rule was broken rather than that the ruleset is incomplete.

use std::collections::HashMap;

use voicebox::{english_phonemes, italian_phonemes, text_to_segments, Lang, Segment};

fn en(w: &str) -> Vec<&'static str> {
    english_phonemes(w).iter().map(|p| p.name).collect()
}
fn it(w: &str) -> Vec<&'static str> {
    italian_phonemes(w).iter().map(|p| p.name).collect()
}
fn say_en(w: &str) -> String {
    en(w).join(" ")
}
fn say_it(w: &str) -> String {
    it(w).join(" ")
}

#[test]
fn english_letters() {
    // the silent final E, and the long vowel it leaves behind.
    assert_eq!(en("MATE"), ["M", "EY", "T"]);
    assert_eq!(en("MAT"), ["M", "AE", "T"]);
    assert_eq!(en("HOPE")[1], "OW", "HOPE has a long vowel");
    assert_eq!(en("HOP")[1], "AA", "HOP has a short one");

    // digraphs, where a letter pair is one sound and neither letter is it.
    for (word, start) in [
        ("SHIP", "SH "),
        ("CHIP", "CH "),
        ("PHONE", "F "),
        ("THICK", "TH "),
        ("QUICK", "K W "),
        ("WRITE", "R "),
        ("KNOW", "N "),
        // soft and hard C and G, decided by the letter after.
        ("CITY", "S "),
        ("CAT", "K "),
        ("GEM", "JH "),
        ("GOT", "G "),
    ] {
        assert!(
            say_en(word).starts_with(start),
            "{word} starts {start}: {}",
            say_en(word)
        );
    }
    assert!(say_en("RING").ends_with("NG"), "RING ends NG");
    assert_eq!(say_en("BACK"), "B AE K", "BACK has one K and no C");

    // the suffix everybody's first attempt gets wrong.
    assert!(say_en("NATION").ends_with("SH AX N"));
    assert!(say_en("MISSION").ends_with("SH AX N"));

    // plural S voices after a voiced sound and does not after a voiceless one.
    assert!(say_en("DOGS").ends_with('Z'));
    assert!(say_en("CATS").ends_with('S'));

    // the irregulars that are too common to mispronounce.
    assert_eq!(en("THE"), ["DH", "AX"]);
    assert_eq!(en("OF"), ["AX", "V"]);
    assert_eq!(en("ONE"), ["W", "AH", "N"]);
    assert_eq!(en("SAID"), ["S", "EH", "D"]);
    assert_eq!(en("HAVE"), ["HH", "AE", "V"]);

    // a final YE is one long vowel, alone or at the end of a compound.
    assert_eq!(en("GOODBYE"), ["G", "UH", "D", "B", "AY"]);
    for (word, said) in [
        ("BYE", "B AY"),
        ("DYE", "D AY"),
        ("RYE", "R AY"),
        ("DYED", "D AY D"),
    ] {
        assert_eq!(say_en(word), said, "{word}");
    }
    assert_eq!(en("YES"), ["Y", "EH", "S"]);
    assert_eq!(say_en("GOODBYES"), "G UH D B AY Z");
    assert_eq!(say_en("BYERS"), "B AY ER Z", "BYERS is not a goodbye");

    // digits are spoken.
    assert_eq!(en("3"), ["TH", "R", "IY"]);
    assert_eq!(en("9"), ["N", "AY", "N"]);

    // the walk must always terminate and always produce something for a real word.
    for w in [
        "THROUGH",
        "STRENGTHS",
        "RHYTHM",
        "QUEUE",
        "ANTIDISESTABLISHMENT",
        "X",
        "A",
        "I",
    ] {
        assert!(!en(w).is_empty(), "{w} produces phonemes");
    }
    assert!(en("!!!").is_empty(), "punctuation alone produces nothing");
    assert!(en("").is_empty(), "an empty string produces nothing");
}

// doubled letters are one sound. the collapse lives in text.rs because italian genuinely contrasts long consonants, so it is checked through the layer that decides.
#[test]
fn doubled_letters_are_one_sound() {
    let spoken = |w: &str| -> Vec<&'static str> {
        text_to_segments(w, Lang::En, &HashMap::new())
            .iter()
            .filter(|s| matches!(s, Segment::Phone { .. }))
            .map(|s| s.name())
            .collect()
    };
    assert_eq!(
        spoken("recommend").iter().filter(|p| **p == "M").count(),
        1,
        "RECOMMEND has a single M"
    );
    assert_eq!(
        spoken("letter").iter().filter(|p| **p == "T").count(),
        1,
        "LETTER has a single T"
    );
    assert_eq!(spoken("hull"), ["HH", "AH", "L"]);
}

#[test]
fn italian_letters() {
    assert_eq!(it("CIAO"), ["CH", "AA", "O"]);
    assert_eq!(it("CHI"), ["K", "IY"]);
    // gn and gl are one sound each, not N or L with a Y after.
    assert_eq!(it("GNOMO"), ["NJ", "O", "M", "O"]);
    // the I of GLI and SCI is a vowel unless another vowel follows it.
    assert_eq!(it("GLI"), ["LJ", "IY"]);
    assert_eq!(it("AGLIO"), ["AA", "LJ", "O"]);
    assert_eq!(it("SCIARPA"), ["SH", "AA", "R", "P", "AA"]);
    // between vowels italian holds a Z and an SC as though they were written twice.
    assert_eq!(it("USCIRE"), ["UW", "SSH", "IY", "R", "E"]);
    assert_eq!(it("PESCE"), ["P", "E", "SSH", "E"]);
    assert_eq!(it("AZIONE"), ["AA", "TTS", "Y", "O", "N", "E"]);
    // a doubled consonant is a sound of its own, and which one, the letter after the pair decides: soft before E and I.
    assert_eq!(it("OGGI"), ["O", "JJH", "IY"]);
    assert_eq!(it("PIOGGIA"), ["P", "Y", "O", "JJH", "AA"]);
    assert_eq!(it("ACCENTO"), ["AA", "CCH", "E", "N", "T", "O"]);
    assert_eq!(it("PIZZA"), ["P", "IY", "TTS", "AA"]);
    assert_eq!(it("ACQUA"), ["AA", "KK", "W", "AA"]);
    // an accented vowel is its letter, not a gap in the word; the grave is the open one.
    assert_eq!(it("CITTÀ"), ["CH", "IY", "TT", "AA"]);
    assert_eq!(it("PERCHÉ"), ["P", "E", "R", "K", "E"]);
    assert_eq!(it("È"), ["EH"]);
    assert_eq!(it("NÒTTE"), ["N", "AO", "TT", "E"]);
    // an I or a U leaning on the next vowel is a glide; at the end of a word it keeps its syllable, except where the I is only spelling and after G.
    assert_eq!(it("PIEDE"), ["P", "Y", "EH", "D", "E"]);
    assert_eq!(it("UOMO"), ["W", "AO", "M", "O"]);
    assert_eq!(it("BUONO"), ["B", "W", "AO", "N", "O"]);
    assert_eq!(it("STORIA"), ["S", "T", "O", "R", "IY", "AA"]);
    assert_eq!(it("MIO"), ["M", "IY", "O"]);
    assert_eq!(it("TUO"), ["T", "UW", "O"]);
    assert_eq!(it("VECCHIA"), ["V", "E", "KK", "Y", "AA"]);
    assert_eq!(it("SEGUE"), ["S", "E", "G", "W", "E"]);
    for (word, start) in [
        ("SCENA", "SH "),
        ("SCUOLA", "S K "),
        ("GHIACCIO", "G Y "),
        ("GENTE", "JH "),
        ("QUATTRO", "K W "),
        ("ZERO", "TS "),
        ("HANNO", "AA "), // H is always silent
        ("SOLE", "S "),   // a voiceless S where it is not between vowels
    ] {
        assert!(
            say_it(word).starts_with(start),
            "{word} starts {start}: {}",
            say_it(word)
        );
    }

    // an elided `ci` stays soft and an elided `gli` stays one sound, whichever apostrophe is typed.
    assert_eq!(it("C'È"), ["CH", "EH"]);
    assert_eq!(it("C\u{2019}È"), ["CH", "EH"]);
    assert_eq!(it("C'ERA"), ["CH", "E", "R", "AA"]);
    assert_eq!(it("GL'INNI"), ["LJ", "IY", "NN", "IY"]);
    assert_eq!(it("ANCH'IO"), it("ANCH\u{2019}IO"));
    assert_eq!(it("ANCH'IO"), ["AA", "N", "K", "IY", "O"]);

    // an unmarked E or O is the closed one: off the stress italian has no other, and on it a dictionary says when it opens.
    assert_eq!(
        it("PATELIMOLU"),
        ["P", "AA", "T", "E", "L", "IY", "M", "O", "L", "UW"]
    );
    assert!(say_it("CASA").contains('Z'), "CASA has a voiced S");

    // doubled against single: `sette` is not `sete`, and nothing is marked long any more, it is a different sound.
    assert_eq!(it("SETE"), ["S", "E", "T", "E"]);
    assert_eq!(it("SETTE"), ["S", "E", "TT", "E"]);
    assert_eq!(it("CANNE"), ["K", "AA", "NN", "E"]);
    assert!(
        !italian_phonemes("CANNE").iter().any(|p| p.long),
        "CANNE says NN rather than a long N"
    );
}

// written down because they are wrong: a rule change that fixes one of these should be noticed rather than pass silently.
#[test]
fn known_misses_still_say_something() {
    for w in ["COLONEL", "CHOIR", "YACHT", "SUBTLE", "BUSINESS"] {
        assert!(en(w).len() >= 2, "{w} still produces something sayable");
    }
}
