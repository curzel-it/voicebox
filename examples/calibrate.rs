// what each fricative and burst should be turned down to, measured rather than guessed. the numbers it prints are the `amp` and `bamp` columns in src/phonemes.rs, and when those are edited this is how they are checked.
//
//   cargo run --release --example calibrate
//
// a fricative is much quieter than a vowel: /s/ and /sh/ about 10dB under an adjacent one, /f/ and /th/ 20 or more. at vowel level it stops being a speech sound and becomes a burst of static with speech either side.

use voicebox::{phoneme, plan_utterance, render_utterance, Atom, AtomKind, Plan, Segment, Voice};

const SR: u32 = 44_100;

// every measurement is averaged over this many seeds: a burst is 9ms of noise, so a single render has over 1.5dB of standard deviation. a calibration fitted to one seed is fitted to a coin flip.
const SEEDS: u32 = 16;

// in dB relative to the vowels around it. these describe the noise only - a voiced fricative has voicing under it as well, and measuring the pair together makes a calibration chase its own tail.
// a doubled sound is the single one held, at the single one's level.
const FRICATIVE_DB: [(&str, f64); 13] = [
    ("S", -11.0),
    ("SH", -10.0),
    ("Z", -18.0),
    ("ZH", -17.0),
    ("F", -20.0),
    ("V", -26.0),
    ("TH", -21.0),
    ("DH", -27.0),
    ("SS", -11.0),
    ("SSH", -10.0),
    ("ZZ", -18.0),
    ("FF", -20.0),
    ("VV", -26.0),
];

// a burst is a transient, so it is measured peak against peak: 9ms barely moves an average, and the peak is what the ear reacts to.
const BURST_DB: [(&str, f64); 20] = [
    ("P", -15.0),
    ("B", -19.0),
    ("T", -10.0),
    ("D", -15.0),
    ("K", -11.0),
    ("G", -16.0),
    ("CH", -12.0),
    ("JH", -16.0),
    ("PP", -15.0),
    ("BB", -19.0),
    ("TT", -10.0),
    ("DD", -15.0),
    ("KK", -11.0),
    ("GG", -16.0),
    ("CCH", -12.0),
    ("JJH", -16.0),
    ("TS", -10.0),
    ("TTS", -10.0),
    ("DZ", -15.0),
    ("DDZ", -15.0),
];

fn seed(k: u32) -> u32 {
    1 + k * 7919
}

// averaged in dB rather than in amplitude: it is a gain being set, the errors are multiplicative.
fn mean_db(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

fn rms(b: &[f32], (from, to): (usize, usize)) -> f64 {
    let s: f64 = b[from..to].iter().map(|&x| (x as f64).powi(2)).sum();
    (s / (to - from).max(1) as f64).sqrt()
}

fn peak(b: &[f32], (from, to): (usize, usize)) -> f64 {
    b[from..to]
        .iter()
        .fold(0.0, |p, &x| p.max((x as f64).abs()))
}

fn sample(ms: f32) -> f64 {
    ms as f64 / 1000.0 * SR as f64
}

// between two AAs, which is the context the relative level is defined in.
fn between_vowels(name: &'static str, v: &Voice) -> Plan {
    let name = phoneme(name).unwrap().name;
    plan_utterance(
        &[
            Segment::phone("AA", 0),
            Segment::phone(name, 0),
            Segment::phone("AA", 0),
        ],
        v,
    )
}

fn line(name: &str, target: f64, got: f64, now: f32, tolerance: f64) {
    let wanted = now as f64 * 10f64.powf((target - got) / 20.0);
    let off = (got - target).abs();
    let verdict = if off > tolerance {
        format!("OFF BY {off:.1}dB")
    } else {
        "ok".into()
    };
    println!("{name:<11} {target:>4}dB  {got:>7.1}dB   {now:.3} -> {wanted:.3}   {verdict}");
}

fn main() {
    let still = Voice {
        jitter: 0.0,
        shimmer: 0.0,
        range: 0.0,
        ..Voice::man()
    };

    println!("fricative   target   measured   amp now -> amp should be");
    println!("---------------------------------------------------------");
    for (name, target) in FRICATIVE_DB {
        let mut plan = between_vowels(name, &still);
        // silence the voicing under the fricative so what is measured is the hiss `amp` controls. the vowels either side keep theirs - they are the reference.
        for a in plan.atoms.iter_mut().filter(|a| a.kind == AtomKind::Fric) {
            a.av = 0.0;
        }
        let win = |a: &Atom| {
            let s = a.start + (a.end - a.start) * 0.2;
            let e = a.start + (a.end - a.start) * 0.9;
            (sample(s).floor() as usize, sample(e).floor() as usize)
        };
        let vowels: Vec<&Atom> = plan
            .atoms
            .iter()
            .filter(|a| a.kind == AtomKind::Voice)
            .collect();
        let Some(fric) = plan.atoms.iter().find(|a| a.kind == AtomKind::Fric) else {
            println!("{name:<11} - no fricative atom produced");
            continue;
        };
        let draws: Vec<f64> = (0..SEEDS)
            .map(|k| {
                let buf = render_utterance(&plan, &still, SR, seed(k));
                let level =
                    vowels.iter().map(|a| rms(&buf, win(a))).sum::<f64>() / vowels.len() as f64;
                20.0 * (rms(&buf, win(fric)) / level).log10()
            })
            .collect();
        line(
            name,
            target,
            mean_db(&draws),
            phoneme(name).unwrap().amp,
            3.5,
        );
    }

    println!("\nburst       target   measured   bamp now -> bamp should be");
    println!("---------------------------------------------------------");
    // measured with releases turned on, which the shipped voices do not have: `burst: 0` zeroes every release, so the voice as it ships would render silence and report every plosive 80dB under target.
    let popper = Voice {
        burst: 1.0,
        ..still
    };
    for (name, target) in BURST_DB {
        let plan = between_vowels(name, &popper);
        let win = |a: &Atom| {
            (
                sample(a.start).floor() as usize,
                sample(a.end).ceil() as usize,
            )
        };
        let vowels: Vec<&Atom> = plan
            .atoms
            .iter()
            .filter(|a| a.kind == AtomKind::Voice)
            .collect();
        let Some(burst) = plan.atoms.iter().find(|a| a.kind == AtomKind::Burst) else {
            println!("{name:<11} - no burst produced");
            continue;
        };
        let draws: Vec<f64> = (0..SEEDS)
            .map(|k| {
                let buf = render_utterance(&plan, &popper, SR, seed(k));
                let level =
                    vowels.iter().map(|a| peak(&buf, win(a))).sum::<f64>() / vowels.len() as f64;
                20.0 * (peak(&buf, win(burst)) / level).log10()
            })
            .collect();
        line(
            name,
            target,
            mean_db(&draws),
            phoneme(name).unwrap().bamp,
            2.0,
        );
    }
}
