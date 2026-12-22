// pronunciation handed in rather than worked out: a phoneme string with stress digits, and a per-word map standing in for the letter rules. both exist so a host can correct a word this front end gets wrong, so the checks ask what the planner made of it rather than what the parser said.

use std::collections::HashMap;

use voicebox::{
    parse_phonemes, pitch_at, plan_utterance, render_speech, speech_duration, text_to_segments,
    Lang, Options, Segment, Voice, NONE, NUCLEAR, STRESSED,
};

fn names(s: &[Segment]) -> Vec<&'static str> {
    s.iter().map(|s| s.name()).collect()
}
fn stresses(s: &[Segment]) -> Vec<u8> {
    s.iter().map(|s| s.stress()).collect()
}
fn lex(pairs: &[(&str, &str)]) -> HashMap<String, String> {
    pairs
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}
fn segs(text: &str, lexicon: &HashMap<String, String>) -> Vec<Segment> {
    text_to_segments(text, Lang::En, lexicon)
}
// segments split into words at every boundary and pause.
fn words(segments: &[Segment]) -> Vec<Vec<Segment>> {
    let mut out = vec![Vec::new()];
    for s in segments {
        match s {
            Segment::Phone { .. } => out.last_mut().unwrap().push(s.clone()),
            _ => out.push(Vec::new()),
        }
    }
    out.into_iter().filter(|w| !w.is_empty()).collect()
}

#[test]
fn phonemes_written_by_hand() {
    let v = Voice::man();
    assert_eq!(
        names(&parse_phonemes("HH AH L OW")),
        ["HH", "AH", "L", "OW"]
    );
    assert_eq!(
        names(&parse_phonemes("HH ZZZ OW")),
        ["HH", "OW"],
        "nonsense is dropped rather than guessed"
    );

    // what comes out has to be something plan_utterance accepts.
    let spelled = plan_utterance(&parse_phonemes("HH AH1 L B R IY0 CH"), &v);
    assert!(spelled.atoms.len() > 5, "a hand-written string plans atoms");
    assert!(spelled.duration > 300.0, "and lasts a real length of time");
    assert_eq!(
        spelled.syllables.len(),
        2,
        "and has syllables to hang a tune on"
    );
    assert!(
        plan_utterance(&parse_phonemes("HH AH L OW"), &v).duration > 200.0,
        "an unstressed string still makes audio"
    );

    // a stress digit is the most natural way to write stress in ARPABET, and must not take the vowel with it.
    assert_eq!(
        names(&parse_phonemes("K ER1 N AH0 L")),
        ["K", "ER", "N", "AH", "L"]
    );
    assert_eq!(
        stresses(&parse_phonemes("K ER1 N AH0 L")),
        [NONE, STRESSED, NONE, NONE, NONE]
    );
    assert_eq!(
        stresses(&parse_phonemes("K AH0 T AH")),
        [NONE; 4],
        "a 0 is not, and neither is a bare name"
    );
    assert_eq!(
        stresses(&parse_phonemes("M AA1 M AA2")),
        [NONE, STRESSED, NONE, NONE],
        "a 2 defers to a 1"
    );
    assert_eq!(
        stresses(&parse_phonemes("M AA2 M AA0")),
        [NONE, STRESSED, NONE, NONE],
        "but is the stress where there is no 1"
    );
    assert_eq!(
        names(&parse_phonemes("hh ah1 l ow")),
        ["HH", "AH", "L", "OW"],
        "lower case is the same string"
    );
    assert!(
        parse_phonemes("   ").is_empty(),
        "an empty string is no segments"
    );
    // a pause carries a duration this string cannot spell.
    assert_eq!(
        parse_phonemes("HH _ OW").len(),
        2,
        "a pause is not a phoneme here"
    );
    assert!(
        plan_utterance(&parse_phonemes("HH _ OW"), &v)
            .atoms
            .iter()
            .all(|a| a.start.is_finite() && a.end.is_finite()),
        "so a hand-written string never plans an atom of unknown length"
    );
}

// the digit has to reach the tune: a stress that only sets a field is not a stress. measured off the contour where an accent sits, two fifths of the way through the vowel, against the same syllables unmarked - not at a syllable's highest point, which at the start of a phrase is the phrase's own high beginning.
#[test]
fn a_written_stress_reaches_the_tune() {
    let v = Voice::man();
    let tops = |s: &str| -> Vec<f32> {
        let plan = plan_utterance(&parse_phonemes(s), &v);
        plan.syllables
            .iter()
            .map(|syl| pitch_at(&plan.pitch, syl.start + (syl.end - syl.start) * 0.4))
            .collect()
    };
    // a stressed syllable is also longer, which stretches the phrase and so moves its drift a little under the other syllable: that is allowed, a lift is not.
    let (flat, early, late) = (tops("M AA M AA"), tops("M AA1 M AA0"), tops("M AA0 M AA1"));
    assert!(
        early[0] > flat[0] * 1.05 && early[1] <= flat[1] * 1.03,
        "marking the first lifts the first and only the first"
    );
    assert!(
        late[1] > flat[1] * 1.05 && late[0] <= flat[0] * 1.03,
        "marking the second lifts the second and only the second"
    );
}

const LINE: &str = "the banana arrived today";

fn banana() -> HashMap<String, String> {
    // a word the letter rules are known to get wrong, which is the whole reason the option exists.
    lex(&[("banana", "B AX N AE1 N AX"), ("today", "T AX D EY1")])
}

#[test]
fn a_lexicon_stands_where_the_rules_would() {
    let none = HashMap::new();
    let before = segs(LINE, &none);
    let after = segs(LINE, &banana());
    let (wb, wa) = (words(&before), words(&after));

    assert_eq!(
        names(&wb[1]),
        ["B", "AE", "N", "AE", "N", "AE"],
        "the front end says BANANA with the wrong vowels"
    );
    assert_eq!(
        names(&wa[1]),
        ["B", "AX", "N", "AE", "N", "AX"],
        "an entry replaces them"
    );
    assert_eq!(
        (&wa[0], &wa[2]),
        (&wb[0], &wb[2]),
        "and the words either side are untouched"
    );
    assert!(
        wb[1][1].stress() != NONE && wb[1][3].stress() == NONE,
        "the guesser stresses the first syllable"
    );
    assert!(
        wa[1][1].stress() == NONE && wa[1][3].stress() != NONE,
        "a written digit moves the accent to the second"
    );
    assert_eq!(
        wa[1].iter().filter(|s| s.stress() != NONE).count(),
        1,
        "exactly one syllable of an entry is accented"
    );

    // everything downstream of the seam still happens to an entry: the nuclear accent, the pauses, the emphasis.
    let last = words(&segs("it was the banana.", &banana())).pop().unwrap();
    assert!(
        last.iter().any(|s| s.stress() == NUCLEAR),
        "an entry can still take the nuclear accent"
    );
    assert!(
        matches!(after.last(), Some(Segment::Pause { cadence: ".", .. })),
        "a line of entries still ends with a pause"
    );
    let starred = segs("watch the *banana*", &banana());
    let emphatic = |s: &Segment| matches!(s, Segment::Phone { emphatic: true, .. });
    assert!(
        starred.iter().any(emphatic),
        "a starred entry is still emphatic"
    );
    assert_eq!(
        words(&starred)
            .pop()
            .unwrap()
            .iter()
            .filter(|s| emphatic(s))
            .count(),
        1,
        "on the one syllable the entry marked"
    );
}

#[test]
fn keys_are_spelled_the_way_words_are() {
    for key in ["POLICE", "Police", "police"] {
        let w = words(&segs("the police", &lex(&[(key, "P AX L IY1 S")])));
        assert_eq!(
            names(&w[1]).join(" "),
            "P AX L IY S",
            "the key {key} matches"
        );
    }
    let w = words(&segs(
        "the cap\u{2019}n",
        &lex(&[("CAP'N", "K AE1 P AX N")]),
    ));
    assert_eq!(
        names(&w[1]),
        ["K", "AE", "P", "AX", "N"],
        "a curly apostrophe is the same key as a straight one"
    );
}

// an entry with no digits corrects the sounds only, and is stressed exactly as the letter rules would have been.
#[test]
fn an_entry_without_digits_is_left_to_the_guesser() {
    let plain = &words(&segs("the police", &lex(&[("police", "P AX L IY S")])))[1];
    assert!(plain.iter().filter(|s| s.stress() != NONE).count() == 1 && plain[3].stress() != NONE);
    let flat = &words(&segs("of the", &lex(&[("the", "DH IY")])))[1];
    assert!(
        flat.iter().all(|s| s.stress() == NONE),
        "a function word stays flat when its entry writes no digits"
    );
    let lifted = &words(&segs("of the", &lex(&[("the", "DH IY1")])))[1];
    assert!(
        lifted.iter().any(|s| s.stress() != NONE),
        "and takes an accent when it writes one"
    );
}

// a host will hand in a typo eventually, and losing the word is worse than saying it wrong.
#[test]
fn a_bad_entry_changes_nothing() {
    let before = segs(LINE, &HashMap::new());
    assert_eq!(
        segs(LINE, &lex(&[("banana", "ZZZ QQQ"), ("today", "")])),
        before,
        "an entry that spells nothing falls back"
    );
    assert_eq!(
        segs(LINE, &lex(&[("xyzzy", "Z IH1 P")])),
        before,
        "a key that never comes up changes nothing"
    );
}

// through the whole pipeline, because that is how a host reaches it.
#[test]
fn a_lexicon_reaches_the_samples() {
    let plain = Options::voice(Voice::man());
    let with = Options {
        lexicon: banana(),
        ..Options::voice(Voice::man())
    };
    let (rb, ra) = (render_speech(LINE, &plain), render_speech(LINE, &with));
    assert_eq!(
        names(&words(&ra.segments)[1]),
        ["B", "AX", "N", "AE", "N", "AX"]
    );
    assert_ne!(
        ra.samples.len(),
        rb.samples.len(),
        "and it reaches the samples"
    );

    // an entry is local: the words planned before it come out to the same millisecond.
    let first_diff =
        (0..rb.plan.atoms.len()).find(|&i| ra.plan.atoms.get(i) != Some(&rb.plan.atoms[i]));
    let first_diff = first_diff.expect("the plan does change");
    assert!(
        first_diff >= words(&rb.segments)[0].len(),
        "but nothing before the word that changed"
    );

    let colonel = Options {
        lexicon: lex(&[("colonel", "K ER1 N AH0 L")]),
        ..Options::default()
    };
    assert_ne!(
        speech_duration("colonel.", &colonel),
        speech_duration("colonel.", &Options::default()),
        "a lexicon entry is timed as what it says, not as what it is spelt"
    );
}
