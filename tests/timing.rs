// stress, pauses and the tune: what separates somebody talking from a list being read out.

use std::collections::HashMap;

use voicebox::{
    is_vowel, pitch_at, plan_utterance, render_speech, speech_duration, text_to_segments, Atom,
    AtomKind, Lang, Options, Plan, Segment, Voice, MIN_AUDIBLE_GAP, NUCLEAR, STRESSED, VOICE_NAMES,
};

fn segs(text: &str) -> Vec<Segment> {
    text_to_segments(text, Lang::En, &HashMap::new())
}
fn plan(text: &str, v: &Voice) -> Plan {
    plan_utterance(&segs(text), v)
}
fn with(f: impl FnOnce(&mut Voice)) -> Voice {
    let mut v = Voice::man();
    f(&mut v);
    v
}
fn emphatic(s: &Segment) -> bool {
    matches!(s, Segment::Phone { emphatic: true, .. })
}
fn cadence_of(s: &[Segment], c: &str) -> Option<f32> {
    s.iter().find_map(|s| match s {
        Segment::Pause { dur, cadence } if *cadence == c => Some(*dur),
        _ => None,
    })
}

#[test]
fn text_into_segments() {
    let line = segs("Hull integrity at thirty percent.");
    assert!(line.len() > 10, "produces segments");
    assert!(
        matches!(line.last(), Some(Segment::Pause { cadence: ".", .. })),
        "ends with a falling pause"
    );
    assert!(line.contains(&Segment::Boundary), "words are separated");
    assert_eq!(
        line.iter().filter(|s| s.stress() == NUCLEAR).count(),
        1,
        "exactly one nuclear accent per phrase"
    );
    let nuclear = line.iter().position(|s| s.stress() == NUCLEAR).unwrap();
    let last_stressed = line.iter().rposition(|s| s.stress() == STRESSED).unwrap();
    assert!(
        nuclear > last_stressed,
        "the nuclear accent is the last stressed one"
    );

    assert!(
        matches!(
            segs("Are you certain?").last(),
            Some(Segment::Pause { cadence: "?", .. })
        ),
        "a question rises"
    );
    let comma = segs("Wait, listen.");
    assert!(
        cadence_of(&comma, ",").unwrap() < cadence_of(&comma, ".").unwrap(),
        "a comma is shorter than a full stop"
    );
    assert_eq!(
        comma.iter().filter(|s| s.stress() == NUCLEAR).count(),
        2,
        "a comma phrase gets its own nuclear accent"
    );

    // function words are flat: most of what stops synthesis sounding like a robot reading.
    assert!(
        segs("the ship of the line")
            .iter()
            .filter(|s| s.stress() != 0)
            .count()
            <= 2,
        "THE and OF carry no stress"
    );

    assert!(
        segs("Watch the HEAT.").iter().any(emphatic),
        "a shouted word is marked emphatic"
    );
    assert!(
        segs("Watch the *heat*.").iter().any(emphatic),
        "a starred word is marked emphatic"
    );
    assert!(
        !segs("WATCH THE HEAT.").iter().any(emphatic),
        "a line that is ALL capitals is not all emphatic"
    );

    let it = text_to_segments("finestra", Lang::It, &HashMap::new());
    let vowels: Vec<&Segment> = it
        .iter()
        .filter(|s| matches!(s, Segment::Phone { .. }) && is_vowel(s.name()))
        .collect();
    assert!(
        vowels.len() == 3 && vowels[1].stress() != 0,
        "finestra is stressed on the second of three vowels"
    );
}

#[test]
fn the_plan() {
    let v = Voice::man();
    let p = plan("Hull integrity at thirty percent.", &v);
    assert!(p.atoms.len() > 20, "has atoms");
    assert!(p.duration > 500.0 && p.duration < 6000.0, "has a duration");
    let mut last = -1.0;
    for a in &p.atoms {
        assert!(
            a.start >= last - 0.001 && a.end >= a.start,
            "atoms are laid end to end in order"
        );
        last = a.start;
    }
    assert!(
        (p.atoms.last().unwrap().end - p.duration).abs() < 1.0,
        "the last atom ends at the stated duration"
    );
    assert!(
        p.atoms.iter().all(|a| a.end > a.start),
        "no atom has zero length"
    );

    // a P is three events, not one: the check that catches a plosive collapsing into silence.
    let pop = plan("papa", &v);
    assert!(
        pop.atoms.iter().any(|a| a.kind == AtomKind::Burst),
        "a voiceless stop makes a burst"
    );
    assert!(
        pop.atoms.iter().any(|a| a.kind == AtomKind::Aspirate),
        "a voiceless stop aspirates"
    );
    assert!(
        pop.atoms
            .iter()
            .any(|a| a.kind == AtomKind::Silence && a.av == 0.0),
        "and has a silent closure"
    );
    let bob = plan("bob", &v);
    assert!(
        bob.atoms
            .iter()
            .any(|a| a.kind == AtomKind::Silence && a.av > 0.0),
        "a voiced stop has a voice bar"
    );
    assert!(
        !bob.atoms.iter().any(|a| a.kind == AtomKind::Aspirate),
        "a voiced stop does not aspirate"
    );

    let hat = plan("hat", &v);
    let asp = hat
        .atoms
        .iter()
        .find(|a| a.kind == AtomKind::Aspirate)
        .expect("an H aspirates");
    let f = asp.f.expect("an H is given the following vowel's formants");
    assert!(
        (f[1] - 1720.0 * v.tract).abs() <= 120.0,
        "and they are the vowel's, not a schwa's"
    );

    assert!(
        plan("sss", &v)
            .atoms
            .iter()
            .any(|a| a.kind == AtomKind::Fric && a.af > 0.0),
        "a fricative makes frication"
    );
    assert!(
        plan("mmm", &v)
            .atoms
            .iter()
            .any(|a| a.kind == AtomKind::Nasal && a.nz > a.np),
        "a nasal opens a nasal zero"
    );
}

// when a stop is released and when it simply shuts. somebody heard 60ms puffs of whispered schwa where english releases nothing.
#[test]
fn stops_release_only_into_a_vowel() {
    let v = Voice::man();
    let asps = |t: &str| {
        plan(t, &v)
            .atoms
            .iter()
            .filter(|a| a.kind == AtomKind::Aspirate)
            .count()
    };
    // asked of one stop rather than the whole line: `at thirty` holds two, and only the second is released into a vowel.
    let aspirates_at = |t: &str, first: bool| -> bool {
        let p = plan(t, &v);
        let bursts: Vec<&Atom> = p
            .atoms
            .iter()
            .filter(|a| a.kind == AtomKind::Burst)
            .collect();
        let burst = if first {
            bursts[0]
        } else {
            bursts[bursts.len() - 1]
        };
        p.atoms
            .iter()
            .find(|a| a.start >= burst.end)
            .is_some_and(|a| a.kind == AtomKind::Aspirate)
    };
    assert!(asps("papa") > 0, "a stop before a vowel aspirates");
    assert!(
        !aspirates_at("at thirty", true),
        "the T of AT before THIRTY does not"
    );
    assert!(
        aspirates_at("at thirty", false),
        "but the T of THIRTY still does"
    );
    assert!(
        !aspirates_at("percent.", false),
        "the T ending PERCENT before a pause does not"
    );
    assert!(
        aspirates_at("at all", true),
        "a stop released across a word boundary into a vowel still does"
    );
    assert!(asps("top") > 0, "TOP aspirates");
    assert_eq!(
        asps("stop"),
        0,
        "STOP does not - it is sheltering behind the S"
    );

    // unreleased is not absent: a stub of a burst, or the word sounds cut off. asked with releases on, since the voices ship with them off.
    let loud = with(|v| v.burst = 1.0);
    let held = *plan("percent.", &loud)
        .atoms
        .iter()
        .rfind(|a| a.kind == AtomKind::Burst)
        .unwrap();
    let free = *plan("tap", &loud)
        .atoms
        .iter()
        .find(|a| a.kind == AtomKind::Burst)
        .unwrap();
    assert!(held.af > 0.0, "an unreleased stop still bursts");
    assert!(
        held.af < free.af * 0.5,
        "but far more quietly than the same stop released"
    );
    assert!(
        held.end - held.start < free.end - free.start,
        "and more briefly"
    );

    let p = plan("Hull integrity at thirty percent.", &v);
    for a in p.atoms.iter().filter(|a| a.kind == AtomKind::Aspirate) {
        let after = p
            .atoms
            .iter()
            .find(|x| x.start >= a.end && x.kind != AtomKind::Silence);
        assert!(
            after.is_some_and(|x| matches!(x.kind, AtomKind::Voice | AtomKind::Nasal)),
            "every aspiration in a real line runs straight into a voiced segment"
        );
    }
}

// a 16ms gap punched a 43dB hole 1.7 glottal periods wide and registered as a tick at each end.
#[test]
fn no_silence_too_short_to_hear_as_one() {
    let lines = [
        "Hull integrity at thirty percent.",
        "all systems nominal and the hull is holding",
        "Are you certain? There is no coming back.",
        "stop that, right now",
    ];
    let gap = |a: &Atom| a.kind == AtomKind::Silence && a.av == 0.0;
    for name in VOICE_NAMES {
        for text in lines {
            let p = plan(text, &Voice::named(name));
            let short = p
                .atoms
                .iter()
                .filter(|a| gap(a) && a.end - a.start < MIN_AUDIBLE_GAP)
                .count();
            assert_eq!(
                short, 0,
                "{name}: a silence too short to hear as one in {text:?}"
            );
        }
    }
    let small = plan("all systems", &with(|v| v.word_gap = 20.0));
    assert!(
        !small
            .atoms
            .iter()
            .any(|a| gap(a) && a.end - a.start == 20.0),
        "a gap under the floor is dropped"
    );
    let big = plan("all systems", &with(|v| v.word_gap = 70.0));
    assert!(
        big.atoms
            .iter()
            .any(|a| gap(a) && (a.end - a.start - 70.0).abs() < 0.1),
        "a gap over it is kept"
    );
    assert!(
        Voice::man().word_gap == 0.0 && Voice::woman().word_gap == 0.0,
        "neither person separates their words"
    );
    assert!(
        Voice::ai().word_gap >= MIN_AUDIBLE_GAP,
        "the machine does, and audibly"
    );
}

#[test]
fn the_tune() {
    let v = Voice::man();
    // measured where the voice stops, not where the buffer does.
    let end_of = |p: &Plan| {
        let spoken = p
            .atoms
            .iter()
            .rfind(|x| x.av > 0.0 || x.af > 0.0 || x.ah > 0.0)
            .unwrap();
        pitch_at(&p.pitch, spoken.end)
    };
    let statement = end_of(&plan("You are certain.", &v));
    let question = end_of(&plan("You are certain?", &v));
    assert!(
        statement < v.f0 * 0.85,
        "a statement falls below the base pitch"
    );
    assert!(question > v.f0 * 1.2, "a question rises above it");
    assert!(question > statement * 1.6, "and the two differ a lot");

    let long = plan("the ship of the line was very old indeed", &v);
    assert!(
        pitch_at(&long.pitch, long.duration * 0.8) < pitch_at(&long.pitch, long.duration * 0.1),
        "a long phrase drifts downward"
    );

    let first_vowel = |p: &Plan| {
        p.atoms
            .iter()
            .find(|x| x.kind == AtomKind::Voice && x.f.is_some())
            .map_or(0.0, |a| a.end - a.start)
    };
    assert!(
        first_vowel(&plan("cat", &v)) > first_vowel(&plan("the", &v)),
        "stress lengthens a vowel"
    );

    let slow = plan("all systems nominal.", &with(|v| v.rate = 0.5));
    let fast = plan("all systems nominal.", &with(|v| v.rate = 1.5));
    assert!(
        slow.duration > fast.duration * 2.2,
        "rate is a real multiplier"
    );

    // the machine is flatter than the people, deliberately.
    let spread = |v: Voice| {
        let p = plan("all systems nominal.", &v);
        let (lo, hi) = p.pitch.iter().fold((f32::MAX, 0.0f32), |(lo, hi), x| {
            (lo.min(x.hz), hi.max(x.hz))
        });
        hi / lo
    };
    assert!(
        spread(Voice::ai()) < spread(Voice::man()),
        "the AI is flatter than the man"
    );
    assert!(
        spread(Voice::woman()) >= spread(Voice::man()) * 0.95,
        "the woman is not flatter than the man"
    );
    assert!(plan("", &v).atoms.is_empty(), "an empty line still plans");
}

// the same number off the plan instead of the samples: only the sharing makes the cheap answer worth having.
#[test]
fn the_duration_without_the_audio() {
    let lines = [
        "Hull integrity at thirty percent.",
        "Are you God?",
        "No.",
        "",
        "Mostly I have... other preferences.",
    ];
    for name in VOICE_NAMES {
        for lang in [Lang::En, Lang::It] {
            for text in lines {
                let opts = Options {
                    lang,
                    ..Options::voice(Voice::named(name))
                };
                assert_eq!(
                    speech_duration(text, &opts),
                    render_speech(text, &opts).duration,
                    "{name} {lang:?} {text:?}"
                );
            }
        }
    }
    let slow = Options::voice(with(|v| v.rate = 0.5));
    let fast = Options::voice(with(|v| v.rate = 1.5));
    assert!(
        speech_duration("all systems nominal.", &slow)
            > speech_duration("all systems nominal.", &fast) * 2.2,
        "a bent voice is timed bent, not as the row it came from"
    );
    // seconds: a five-word sentence is a few seconds and never a few thousand.
    let d = speech_duration("Hull integrity at thirty percent.", &Options::default());
    assert!((d - 2.4).abs() <= 1.5, "the answer is in seconds ({d})");
}

// heard beside the old tune and preferred: a phrase's first accent is its highest, and a statement falls as soon as its nucleus is over instead of waiting for the end. both measured on the teacher's reading.
#[test]
fn a_statement_peaks_early_and_falls_off_its_nucleus() {
    let v = Voice::woman();
    let p = plan("Take two tablets with water after every meal.", &v);
    let peak = |s: &voicebox::Syllable| {
        (0..=20)
            .map(|i| pitch_at(&p.pitch, s.start + (s.end - s.start) * i as f32 / 20.0))
            .fold(0.0, f32::max)
    };
    let accented: Vec<_> = p.syllables.iter().filter(|s| s.stress != 0).collect();
    let first = peak(accented[0]);
    assert!(
        accented[1..]
            .iter()
            .all(|s| 12.0 * (first / peak(s)).log2() > 1.0),
        "the first accent is the highest, by more than a semitone"
    );

    let p = plan("I left it on the table for you.", &v);
    let nucleus = p.syllables.iter().find(|s| s.stress == NUCLEAR).unwrap();
    let after = nucleus.end + 250.0;
    assert!(
        pitch_at(&p.pitch, after) < v.f0 * 0.85,
        "a quarter of a second after the nucleus the statement has already fallen"
    );
}
