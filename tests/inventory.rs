// the phoneme table has to be well-formed before anything downstream can be trusted.

use voicebox::{is_voiced, is_vowel, phoneme, Kind, PHONEMES};

fn p(name: &str) -> &'static voicebox::Phoneme {
    phoneme(name).unwrap_or_else(|| panic!("no {name}"))
}

#[test]
fn every_row_is_well_formed() {
    assert!(PHONEMES.len() >= 38, "has a usable number of phonemes");
    for p in PHONEMES {
        let n = p.name;
        assert!(p.dur > 0.0 && p.dur < 400.0, "{n} has a positive duration");
        if matches!(
            p.kind,
            Kind::Vowel | Kind::Diphthong | Kind::Glide | Kind::Nasal
        ) {
            let f = p.f.unwrap_or_else(|| panic!("{n} has three formants"));
            assert!(f[0] < f[1] && f[1] < f[2], "{n} formants ascend");
            assert!(f[0] > 150.0 && f[2] < 4000.0, "{n} formants are in range");
        }
        if p.kind == Kind::Diphthong {
            let (f, to) = (
                p.f.unwrap(),
                p.to.unwrap_or_else(|| panic!("{n} has somewhere to go")),
            );
            assert!(
                (to[0] - f[0]).abs() + (to[1] - f[1]).abs() > 150.0,
                "{n} actually moves"
            );
        }
        if p.kind == Kind::Nasal {
            assert!(p.nz > p.np, "{n} has a nasal zero above its pole");
        }
        if p.kind == Kind::Plosive {
            assert!(
                p.burst > 300.0 && p.burst < 6000.0,
                "{n} has a burst frequency"
            );
            assert!(p.vot >= 0.0 && p.vot < 120.0, "{n} has a voice onset time");
        }
        if p.kind == Kind::Fricative && !p.aspirate {
            assert!(p.ff > 500.0 && p.bf > 100.0, "{n} has a noise band");
            assert!(p.amp > 0.0 && p.amp <= 1.0, "{n} has an amplitude");
        }
    }
}

#[test]
fn the_contrasts_one_edited_row_could_break() {
    // voiceless stops aspirate and voiced ones do not: the whole P/B distinction.
    assert!(
        p("P").vot > p("B").vot * 3.0,
        "P aspirates far longer than B"
    );
    assert!(
        p("T").vot > p("D").vot * 3.0,
        "T aspirates far longer than D"
    );
    assert!(
        p("K").vot > p("G").vot * 3.0,
        "K aspirates far longer than G"
    );

    // R is the one english phoneme identified by its third formant.
    assert!(p("R").f.unwrap()[2] < 1500.0, "R has an unusually low F3");
    assert!(
        p("L").f.unwrap()[2] > 2000.0 && p("W").f.unwrap()[2] > 2000.0,
        "no other glide does"
    );

    // how much louder is not asked here: `amp` feeds filters of very different widths. sound.rs measures the audible level.
    assert!(p("S").ff > p("SH").ff, "S is higher than SH");
    assert!(p("S").amp > p("F").amp, "S has more amplitude than F");
}

#[test]
fn the_classes_answer_for_themselves() {
    assert!(is_vowel("AA") && is_vowel("EY"), "vowels are vowels");
    assert!(
        !is_vowel("S") && !is_vowel("M") && !is_vowel("_"),
        "consonants are not"
    );
    assert!(is_voiced("M") && is_voiced("N"), "nasals count as voiced");
    assert!(
        !is_voiced("S") && !is_voiced("F"),
        "voiceless fricatives do not"
    );
    assert!(
        is_voiced("Z") && !is_voiced("S"),
        "Z is voiced and S is not"
    );
    assert!(phoneme("QQ").is_none(), "an unknown name is nothing");
    assert_eq!(p("_").kind, Kind::Silence, "silence exists");
}
