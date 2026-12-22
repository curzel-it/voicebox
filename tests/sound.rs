// the synthesizer, measured rather than described: every check here reads the rendered samples. this is the file that catches the bug class where the phonemes are perfect, the plan is perfect, and the buffer is silence.

mod common;

use common::{peak, peak_near, periodicity, prominence, rms, rms_all};
use voicebox::*;

const SR: u32 = 44_100;
const SRF: f64 = SR as f64;

fn ms_to_sample(ms: f32) -> usize {
    (ms as f64 / 1000.0 * SRF).floor() as usize
}

fn steady_man() -> Voice {
    Voice {
        jitter: 0.0,
        shimmer: 0.0,
        range: 0.0,
        ..Voice::man()
    }
}

fn phones(names: &[&str]) -> Vec<Segment> {
    names
        .iter()
        .map(|n| Segment::phone(phoneme(n).unwrap().name, 0))
        .collect()
}

fn render(text: &str, v: Voice) -> Speech {
    render_speech(text, &Options::voice(v))
}

// one phoneme alone, and the window that is actually it rather than the silence and ring-out either side.
struct Sustain {
    buf: Vec<f32>,
    from: usize,
    to: usize,
}

impl Sustain {
    fn new(name: &str, v: &Voice) -> Self {
        let plan = plan_utterance(&phones(&[name]), v);
        let buf = render_utterance(&plan, v, SR, DEFAULT_SEED);
        let start = plan.atoms[0].start;
        let end = plan.atoms[plan.atoms.len() - 1].end;
        let at = |u: f32| ms_to_sample(start + (end - start) * u);
        Sustain {
            from: at(0.35),
            to: at(0.9),
            buf,
        }
    }

    // the strongest harmonic near a frequency rather than the value on it.
    fn at(&self, freq: f64) -> f64 {
        peak_near(&self.buf, self.from, self.to, freq, SRF, 0.075)
    }

    fn res(&self, freq: f64) -> f64 {
        prominence(&self.buf, self.from, self.to, freq, SRF)
    }

    fn rms(&self) -> f64 {
        rms(&self.buf, self.from, self.to)
    }
}

fn f(name: &str) -> [f64; 3] {
    let p = phoneme(name).unwrap().f.unwrap();
    [p[0] as f64, p[1] as f64, p[2] as f64]
}

fn nz(name: &str) -> f64 {
    phoneme(name).unwrap().nz as f64
}

fn atom_window(a: &Atom) -> (usize, usize) {
    (ms_to_sample(a.start), ms_to_sample(a.end))
}

#[test]
fn it_makes_a_sound_at_all() {
    let hello = render("Hull integrity at thirty percent.", Voice::man());
    let s = &hello.samples;
    assert!(s.len() > 1000, "returns samples");
    assert!(rms_all(s) > 0.01, "the samples are not silence");
    assert!(peak(s) <= 1.0, "nothing clips");
    assert!(peak(s) > 0.3, "it uses most of the headroom");
    assert!(
        hello.duration > 0.5 && hello.duration < 8.0,
        "the duration is reported in seconds"
    );
    assert!(
        (s.len() as f32 / hello.sample_rate as f32 - hello.duration).abs() < 0.15,
        "the buffer is about as long as the duration says"
    );
    assert!(s.iter().all(|x| x.is_finite()), "no sample is NaN");

    let empty = render("", Voice::man());
    assert!(
        empty.samples.iter().all(|x| x.is_finite()),
        "an empty line renders"
    );

    let punct = render("...", Voice::man());
    assert!(rms_all(&punct.samples) < 0.02, "punctuation alone is quiet");
}

#[test]
fn the_same_input_gives_the_same_output() {
    let with_seed = |seed| {
        render_speech(
            "all systems nominal",
            &Options {
                seed,
                ..Options::voice(Voice::ai())
            },
        )
    };
    let a = with_seed(7);
    let b = with_seed(7);
    assert_eq!(
        a.samples, b.samples,
        "same text, same voice, same seed - sample for sample"
    );
    let c = with_seed(8);
    assert!(
        a.samples.iter().zip(&c.samples).any(|(x, y)| x != y),
        "a different seed gives different noise"
    );
}

// the claim the whole library rests on: a vowel is its formants. if these fail it is not speech.
#[test]
fn the_vowels_are_where_the_table_says() {
    let man = steady_man();
    for name in ["IY", "EH", "AE", "AA", "AO", "UW", "ER"] {
        let s = Sustain::new(name, &man);
        let [f1, f2, _] = f(name);
        assert!(
            s.res(f1) > 1.4,
            "{name} resonates at F1 {f1}Hz ({})",
            s.res(f1)
        );
        // F2 on a close vowel sits between widely spaced harmonics, so the bar is lower - a real property of a low-pitched voice, not a defect.
        assert!(
            s.res(f2) > 0.6,
            "{name} resonates at F2 {f2}Hz ({})",
            s.res(f2)
        );
    }

    // the pairs a listener actually uses to tell one vowel from another.
    let heed = Sustain::new("IY", &man);
    let hod = Sustain::new("AA", &man);
    assert!(
        hod.at(730.0) > heed.at(730.0) * 2.0,
        "AA has far more energy at 730Hz than IY does"
    );
    assert!(
        heed.at(2290.0) > hod.at(2290.0) * 2.0,
        "IY has far more energy at 2290Hz than AA does"
    );
}

#[test]
fn the_fricatives_are_where_their_bands_are() {
    let man = steady_man();
    let sss = Sustain::new("S", &man);
    let shh = Sustain::new("SH", &man);
    assert!(sss.rms() > 0.01, "S makes noise");
    // against a frequency well outside the band: a sibilant's band is 1.4kHz wide, so anything 500Hz away is still inside it.
    assert!(
        sss.at(5500.0) > sss.at(1000.0) * 4.0,
        "S puts its energy up at 5.5kHz and not down at 1kHz"
    );
    assert!(
        sss.at(5500.0) > shh.at(5500.0),
        "S is brighter than SH up there"
    );
    assert!(
        shh.at(2900.0) > sss.at(2900.0),
        "SH is stronger than S at 2.9kHz"
    );
    assert!(
        rms_all(&Sustain::new("F", &man).buf) < rms_all(&sss.buf),
        "F is much quieter than S"
    );
}

// nothing noisy may rival the vowels: an /s/ in `percent` once measured +1.2dB against the mean vowel of its own sentence. loose at 5dB on purpose - a guard against the class of mistake, not a second calibration.
#[test]
fn no_noise_event_rivals_the_vowels() {
    for (text, v) in [
        ("Hull integrity at thirty percent.", Voice::man()),
        ("This vessel has suffered a fifth failure.", Voice::woman()),
        ("All systems nominal.", Voice::ai()),
    ] {
        let label = v.label.clone();
        let r = render(text, v);
        let lvl = |a: &Atom| {
            let (x, y) = atom_window(a);
            rms(&r.samples, x, y)
        };
        let vowels: Vec<f64> = r
            .plan
            .atoms
            .iter()
            .filter(|a| a.kind == AtomKind::Voice)
            .map(lvl)
            .collect();
        let mean = vowels.iter().sum::<f64>() / vowels.len() as f64;
        let loudest = r
            .plan
            .atoms
            .iter()
            .filter(|a| matches!(a.kind, AtomKind::Fric | AtomKind::Aspirate))
            .map(lvl)
            .fold(0.0, f64::max);
        assert!(
            loudest < mean * 0.56,
            "{label}: no noise event comes within 5dB of the vowels ({loudest} vs {mean})"
        );
        assert!(
            loudest > mean * 0.02,
            "{label}: and the noise is still audible"
        );
    }
}

// and no burst may come near the vowels either: measured on peaks, because a 9ms transient barely moves an average. with releases turned on, since the shipped voices have them off but the mechanism must stay correct.
#[test]
fn no_burst_rivals_the_vowels() {
    const SEEDS: u32 = 8; // one draw of 9ms of noise peaks anywhere from 33% to 104% of the vowels
    for (text, v) in [
        ("Hull integrity at thirty percent.", Voice::man()),
        ("Big dogs bark back.", Voice::woman()),
        ("Take a good look.", Voice::ai()),
    ] {
        let label = v.label.clone();
        let (mut loudest, mut quietest_loudest) = (0.0, f64::MAX);
        for seed in 1..=SEEDS {
            let mut options = Options::voice(Voice {
                burst: 1.0,
                ..v.clone()
            });
            options.seed = seed;
            let r = render_speech(text, &options);
            let pk = |a: &Atom| {
                let from = ms_to_sample(a.start);
                let to = ((a.end as f64 / 1000.0 * SRF).ceil() as usize).min(r.samples.len());
                peak(&r.samples[from..to])
            };
            let of = |kind: AtomKind| -> Vec<f64> {
                r.plan
                    .atoms
                    .iter()
                    .filter(|a| a.kind == kind)
                    .map(pk)
                    .collect()
            };
            let vowels = of(AtomKind::Voice);
            let mean_vowel = vowels.iter().sum::<f64>() / vowels.len() as f64;
            let top = of(AtomKind::Burst).into_iter().fold(0.0, f64::max) / mean_vowel;
            loudest += top / SEEDS as f64;
            quietest_loudest = f64::min(quietest_loudest, top);
        }
        // what must never happen is a burst at or above vowel level; where exactly it sits below that is calibration's decision.
        assert!(
            loudest < 0.8,
            "{label}: no burst rivals the vowels ({loudest:.2})"
        );
        assert!(quietest_loudest > 0.03, "{label}: bursts are still there");
    }
}

// the voice bar has to hum, not tick: a resonator that stops ringing before the next glottal spike makes a blip per pulse inside a shut mouth.
#[test]
fn the_voice_bar_hums() {
    let v = steady_man();
    let plan = plan_utterance(&phones(&["AA", "B", "AA"]), &v);
    let buf = render_utterance(&plan, &v, SR, DEFAULT_SEED);
    let closure = plan
        .atoms
        .iter()
        .find(|a| a.kind == AtomKind::Silence && a.av > 0.0)
        .expect("a voiced stop has a voice bar to measure");
    // from 25ms in, so this measures the bar and not the vowel dying into it.
    let from = ms_to_sample(closure.start + 25.0);
    let to = ms_to_sample(closure.end);
    let w = (SRF * 0.0015) as usize;
    let mut envelope = Vec::new();
    let mut i = from;
    while i + w < to {
        envelope.push(rms(&buf, i, i + w));
        i += w;
    }
    let mean = envelope.iter().sum::<f64>() / envelope.len() as f64;
    let sd =
        (envelope.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / envelope.len() as f64).sqrt();
    assert!(mean > 0.002, "the voice bar is audible ({mean})");
    assert!(
        sd / mean < 0.6,
        "and it is a hum rather than one blip per glottal pulse ({})",
        sd / mean
    );
    assert!(mean < 0.08, "and it stays well under the speech");
}

// a stop must contain a genuinely quiet stretch. no silence, no stop - it becomes a fricative.
#[test]
fn a_stop_closes_the_mouth() {
    let papa = render("papa", Voice::man());
    let s = &papa.samples;
    let w = (SRF * 0.02) as usize;
    let mut quietest = f64::INFINITY;
    let mut i = 0;
    while i + w < s.len() {
        quietest = quietest.min(rms(s, i, i + w));
        i += w;
    }
    assert!(
        quietest < rms_all(s) * 0.2,
        "a stop closes the mouth properly"
    );
}

// a nasal has a hole in its spectrum where the zero is, and that hole is the nasal: without it the segment is a quiet vowel.
#[test]
fn a_nasal_has_a_notch() {
    let man = steady_man();
    let mmm = Sustain::new("M", &man);
    let hod = Sustain::new("AA", &man);
    assert!(
        mmm.at(nz("M")) < mmm.at(300.0) * 0.5,
        "M has a notch at its nasal zero"
    );
    assert!(nz("N") != nz("M"), "N puts its notch somewhere else");
    assert!(
        hod.at(nz("M")) > mmm.at(nz("M")),
        "a vowel has no such notch"
    );
}

#[test]
fn the_three_voices_are_three_voices() {
    for name in VOICE_NAMES {
        let r = render("all systems nominal", Voice::named(name));
        assert!(rms_all(&r.samples) > 0.01, "{name} makes a sound");
        assert!(peak(&r.samples) <= 1.0, "{name} does not clip");
    }

    // the formants must move with the tract and not with the pitch - a man pitched up is not a woman. not measured on the woman at her own pitch: at 196Hz AA's F2 lands between harmonics.
    let f2 = f("AA")[1];
    let short_aa = Sustain::new(
        "AA",
        &Voice {
            tract: 1.17,
            ..steady_man()
        },
    );
    let hod = Sustain::new("AA", &steady_man());
    assert!(
        short_aa.at(f2 * 1.17) > short_aa.at(f2),
        "a shorter tract moves F2 up with it"
    );
    assert!(
        hod.at(f2) > hod.at(f2 * 1.17),
        "the reference tract leaves it where the table put it"
    );
    assert!(
        Voice::woman().tract > Voice::man().tract,
        "and the woman's tract really is the shorter one"
    );

    // the machine is steady and the people are not, which is the entire difference.
    let wobble = |v: Voice| v.jitter + v.shimmer;
    assert_eq!(
        wobble(Voice::ai()),
        0.0,
        "the AI has no jitter and no shimmer"
    );
    assert!(
        wobble(Voice::man()) > 0.0 && wobble(Voice::woman()) > 0.0,
        "both people do"
    );

    // quantized pitch sits on a grid; the point is that it steps rather than glides.
    assert!(
        Voice::ai().quantize > 0.0,
        "the AI snaps its pitch to a grid"
    );
    assert!(
        Voice::man().quantize == 0.0 && Voice::woman().quantize == 0.0,
        "the people do not"
    );
}

// the jitter has to reach the audio: declaring it on the voice is not the same as the periods differing in length. the pitch is pinned to 100Hz, exactly 441 samples at 44.1k, so the lag is whole and the correlation means what it says.
fn periodicity_with(v: Voice) -> f64 {
    let v = Voice {
        f0: 100.0,
        range: 0.0,
        ..v
    };
    let mut plan = plan_utterance(&phones(&["AA"]), &v);
    plan.pitch = vec![PitchPoint { t: 0.0, hz: 100.0 }];
    periodicity(
        &render_utterance(&plan, &v, SR, DEFAULT_SEED),
        (SR / 100) as usize,
    )
}

#[test]
fn jitter_reaches_the_audio() {
    let still = Voice {
        jitter: 0.0,
        shimmer: 0.0,
        breath: 0.0,
        ..Voice::man()
    };
    let buzzer = periodicity_with(still.clone());
    let jittered = periodicity_with(Voice {
        jitter: 0.05,
        ..still
    });
    assert!(
        buzzer > 0.85,
        "with no jitter every cycle is nearly identical ({buzzer})"
    );
    assert!(
        jittered < buzzer - 0.02,
        "jitter genuinely breaks the periodicity up ({jittered} vs {buzzer})"
    );

    // the shipped voices at one pitch, so the comparison is about their throats and not their registers.
    let throat = |v: Voice| {
        periodicity_with(Voice {
            jitter: v.jitter,
            shimmer: v.shimmer,
            breath: v.breath,
            oq: v.oq,
            ..Voice::man()
        })
    };
    let ai = throat(Voice::ai());
    assert!(
        throat(Voice::man()) < ai - 0.01 && throat(Voice::woman()) < ai - 0.01,
        "the shipped human voices are less periodic than the machine"
    );
}

#[test]
fn it_survives_being_driven_badly() {
    let long = "all systems nominal ".repeat(40);
    for (what, text) in [
        ("a very long line", long.as_str()),
        ("one letter", "a"),
        ("numbers", "3 2 1"),
        ("symbols", "50% + 20°"),
        ("mixed scripts", "perché 42 ok"),
        ("only spaces", "     "),
        ("a wall of punctuation", "?!?!.,;: - -"),
    ] {
        let r = render(text, Voice::man());
        assert!(
            r.samples.iter().all(|x| x.is_finite()),
            "{what} gives finite samples"
        );
    }

    // extreme voice settings must not produce NaN, infinities or a blown-out buffer.
    let man = Voice::man;
    for (what, v) in [
        ("a very low pitch", Voice { f0: 55.0, ..man() }),
        ("a very high pitch", Voice { f0: 400.0, ..man() }),
        (
            "a tiny tract",
            Voice {
                tract: 0.6,
                ..man()
            },
        ),
        (
            "a huge tract",
            Voice {
                tract: 1.6,
                ..man()
            },
        ),
        (
            "no bandwidth",
            Voice {
                bw_scale: 0.15,
                ..man()
            },
        ),
        (
            "all bandwidth",
            Voice {
                bw_scale: 3.0,
                ..man()
            },
        ),
        (
            "maximum jitter",
            Voice {
                jitter: 0.3,
                shimmer: 0.5,
                ..man()
            },
        ),
        ("zero rate guard", Voice { rate: 0.2, ..man() }),
    ] {
        let r = render("systems nominal", v);
        assert!(
            r.samples.iter().all(|x| x.is_finite()),
            "{what} stays finite"
        );
        assert!(peak(&r.samples) <= 1.0, "{what} stays in range");
    }
}

// the default is what people hear, so it gets its own check rather than being implied by the ones above, which turn releases back on. four rounds of listening said the same thing: any burst is a click.
#[test]
fn the_shipped_voices_are_clean() {
    let line = "Big dogs take a good look back.";
    for name in VOICE_NAMES {
        let v = Voice::named(name);
        assert_eq!(v.burst, 0.0, "{name} ships with releases off");
        let r = render(line, v.clone());
        let atoms = &r.plan.atoms;
        let bursts: Vec<&Atom> = atoms.iter().filter(|a| a.kind == AtomKind::Burst).collect();
        assert!(!bursts.is_empty(), "{name} still plans the release events");
        assert!(
            bursts.iter().all(|a| a.af == 0.0),
            "{name} but makes no noise in them"
        );
        // the timing must not move when the knob does, or turning releases back on would reshape every word.
        let loud = render(line, Voice { burst: 1.0, ..v });
        assert!(
            (loud.plan.duration - r.plan.duration).abs() < 0.001,
            "{name} keeps identical timing with releases on or off"
        );
        // and the consonants still have to be identifiable without them.
        assert!(
            atoms
                .iter()
                .any(|a| a.kind == AtomKind::Silence && a.av == 0.0 && a.end - a.start > 40.0),
            "{name} still closes the mouth for a stop"
        );
        assert!(
            atoms
                .iter()
                .any(|a| a.kind == AtomKind::Aspirate && a.ah > 0.0),
            "{name} still aspirates a voiceless release"
        );
        assert!(
            atoms
                .iter()
                .any(|a| a.kind == AtomKind::Silence && a.f.is_some()),
            "{name} still bends the formants toward the closure"
        );
    }
}
