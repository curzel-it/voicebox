// the pronouncing dictionary: bytes read in place, asked after a host's own lexicon and before the letter rules.

use std::collections::HashMap;

use voicebox::*;

const WORDS: &[u8] = include_bytes!("../voices/en.vbd");

fn dictionary() -> Dictionary<'static> {
    Dictionary::parse(WORDS).expect("the shipped dictionary reads")
}

fn names(text: &str, lexicon: &HashMap<String, String>, with: bool) -> Vec<&'static str> {
    let dictionary = dictionary();
    text_to_segments_with(text, Lang::En, lexicon, with.then_some(&dictionary))
        .iter()
        .filter(|s| matches!(s, Segment::Phone { .. }))
        .map(|s| s.name())
        .collect()
}

#[test]
fn the_shipped_dictionary_fits_its_budget() {
    assert!(WORDS.len() <= 64 * 1024, "{} bytes", WORDS.len());
    assert!(dictionary().len() > 3000, "{} words", dictionary().len());
}

// the rules read COLONEL letter by letter; the dictionary knows better.
#[test]
fn a_word_the_rules_get_wrong_is_put_right() {
    let none = HashMap::new();
    assert_ne!(names("colonel", &none, false), ["K", "ER", "N", "AX", "L"]);
    assert_eq!(names("colonel", &none, true), ["K", "ER", "N", "AX", "L"]);
    assert_eq!(names("Colonel", &none, true), names("COLONEL", &none, true));
}

#[test]
fn a_word_it_does_not_hold_is_left_to_the_rules() {
    let none = HashMap::new();
    assert!(dictionary().lookup("ZXQVBORP").is_none());
    assert_eq!(
        names("zxqvborp", &none, true),
        names("zxqvborp", &none, false)
    );
}

#[test]
fn a_hosts_own_word_wins() {
    let mine = HashMap::from([("colonel".to_string(), "K OW1 L".to_string())]);
    assert_eq!(names("colonel", &mine, true), ["K", "OW", "L"]);
}

// a dictionary stresses every word it lists, and a sentence does not stress its function words.
#[test]
fn a_function_word_stays_unstressed() {
    let dictionary = dictionary();
    let segments = text_to_segments_with(
        "of the people",
        Lang::En,
        &HashMap::new(),
        Some(&dictionary),
    );
    let stresses: Vec<u8> = segments
        .iter()
        .take_while(|s| !matches!(s, Segment::Phone { name: "P", .. }))
        .map(|s| s.stress())
        .collect();
    assert!(stresses.iter().all(|&s| s == NONE), "{stresses:?}");
}

#[test]
fn the_italian_one_answers_italian_only() {
    let bytes: &[u8] = include_bytes!("../voices/it.vbd");
    let italian = Dictionary::parse(bytes).unwrap();
    assert_eq!(italian.lang(), Lang::It);
    assert_eq!(dictionary().lang(), Lang::En);
    let lexicon = HashMap::new();
    let names = |segments: Vec<Segment>| -> Vec<&'static str> {
        segments
            .iter()
            .filter(|s| matches!(s, Segment::Phone { .. }))
            .map(|s| s.name())
            .collect()
    };
    // the open vowels the rules cannot see.
    assert_eq!(
        names(text_to_segments_with(
            "notte",
            Lang::It,
            &lexicon,
            Some(&italian)
        )),
        ["N", "AO", "TT", "E"]
    );
    assert_eq!(
        names(text_to_segments("notte", Lang::It, &lexicon)),
        ["N", "O", "TT", "E"]
    );
    assert_eq!(
        text_to_segments_with("notte", Lang::En, &lexicon, Some(&italian)),
        text_to_segments("notte", Lang::En, &lexicon)
    );
}

#[test]
fn it_is_english_only() {
    let dictionary = dictionary();
    let lexicon = HashMap::new();
    assert_eq!(
        text_to_segments_with("colonel", Lang::It, &lexicon, Some(&dictionary)),
        text_to_segments("colonel", Lang::It, &lexicon)
    );
}

#[test]
fn every_word_packed_is_found_again() {
    let names: Vec<&str> = PHONEMES.iter().map(|p| p.name).collect();
    let (k, ow) = (
        names.iter().position(|&n| n == "K").unwrap() as u8,
        names.iter().position(|&n| n == "OW").unwrap() as u8,
    );
    let words: Vec<(String, Vec<(u8, u8)>)> = (0..100)
        .map(|i| (format!("W{:03}", i * 7 % 100), vec![(k, 0), (ow, 1)]))
        .collect();
    let bytes = Dictionary::pack(&names, &words);
    let packed = Dictionary::parse(&bytes).unwrap();
    assert_eq!(packed.len(), 100);
    for (word, _) in &words {
        let said = packed
            .lookup(word)
            .unwrap_or_else(|| panic!("{word} was lost"));
        assert_eq!(said.len(), 2);
        assert_eq!(
            (said[0].name, said[1].name, said[1].stress),
            ("K", "OW", STRESSED)
        );
    }
    for stranger in ["", "A", "W", "W0000", "W050A", "ZZZ"] {
        assert!(packed.lookup(stranger).is_none(), "{stranger} was found");
    }
}

#[test]
fn a_damaged_dictionary_is_refused_rather_than_read() {
    assert_eq!(
        Dictionary::parse(b"VBU1").unwrap_err(),
        DictionaryError::NotADictionary
    );
    assert_eq!(
        Dictionary::parse(&WORDS[..8]).unwrap_err(),
        DictionaryError::Truncated
    );
    for cut in (0..WORDS.len()).step_by(499) {
        assert!(Dictionary::parse(&WORDS[..cut]).is_err(), "cut at {cut}");
    }
    // whatever a flipped byte makes of it, reading it and looking a word up must not panic.
    for at in (4..WORDS.len()).step_by(211) {
        let mut bent = WORDS.to_vec();
        bent[at] ^= 0xff;
        if let Ok(dictionary) = Dictionary::parse(&bent) {
            for word in ["COLONEL", "THE", "ZEBRA", "A"] {
                dictionary.lookup(word);
            }
        }
    }
}

// the same line is longer or shorter for the words the dictionary changes, and a duration still agrees with a render.
#[test]
fn a_duration_knows_about_the_dictionary() {
    let opts = Options {
        dictionary: Some(dictionary()),
        ..Options::default()
    };
    let line = "The colonel was comfortable.";
    assert_eq!(
        render_speech(line, &opts).duration,
        speech_duration(line, &opts)
    );
    assert_ne!(
        speech_duration(line, &opts),
        speech_duration(line, &Options::default())
    );
}
