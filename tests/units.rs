// the unit voice, measured: a voice file read from bytes, and the samples it turns a plan into.

mod common;

use common::rms;
use voicebox::*;

const VOICE: &[u8] = include_bytes!("../voices/en-female.vbu");
const SR: u32 = 44_100;
const LINE: &str = "Hull integrity at thirty percent. Recommend immediate withdrawal.";

fn units() -> UnitVoice<'static> {
    UnitVoice::parse(VOICE).expect("the shipped voice reads")
}

fn steady(f0: f32) -> Voice {
    Voice {
        f0,
        range: 0.0,
        jitter: 0.0,
        shimmer: 0.0,
        ..Voice::woman()
    }
}

fn with(v: Voice) -> Options<'static> {
    Options {
        units: Some(units()),
        ..Options::voice(v)
    }
}

fn say(text: &str, v: Voice) -> Speech {
    render_speech(text, &with(v))
}

fn window(span: &PhoneSpan) -> (usize, usize) {
    let at = |ms: f32| (ms as f64 / 1000.0 * SR as f64) as usize;
    let third = (span.end - span.start) / 3.0;
    (at(span.start + third), at(span.end - third))
}

#[test]
fn the_shipped_voice_fits_a_microcontroller() {
    let voice = units();
    assert!(VOICE.len() <= 256 * 1024, "{} bytes", VOICE.len());
    assert!(voice.units() > 1000, "{} units", voice.units());
    // italian's sounds are not english's: a voice says every phoneme itself or through the one nearest it.
    for p in PHONEMES {
        assert!(
            voice.filed(p.name).is_some(),
            "{} has nothing to be said with",
            p.name
        );
    }
}

#[test]
fn every_pair_of_phonemes_has_something_to_say() {
    let voice = units();
    let silence = voice.id(SILENCE).unwrap();
    for a in 0..voice.phonemes() as u8 {
        for b in 0..voice.phonemes() as u8 {
            if a == silence && b == silence {
                continue;
            }
            let (exit, entry) = voice.pair(a, b);
            assert!(
                exit.len + entry.len > 0,
                "{} {} is nothing at all",
                voice.name(a),
                voice.name(b)
            );
        }
    }
}

#[test]
fn a_frame_survives_its_bytes() {
    let mut frame = UnitFrame::SILENT;
    frame.gain = 0.02;
    frame.voicing = 1.0;
    frame.reach = 0.4;
    for (i, k) in frame.k.iter_mut().enumerate().take(12) {
        *k = 0.9 - 0.15 * i as f32;
    }
    let mut bytes = Vec::new();
    frame.encode(12, &mut bytes);
    assert_eq!(bytes.len(), UnitFrame::size(12));
    let back = UnitFrame::decode(&bytes, 12);
    assert!((back.gain / frame.gain - 1.0).abs() < 0.03);
    assert_eq!(back.voicing, 1.0);
    assert!(
        (back.reach - 0.4).abs() < 0.01,
        "reach came back {}",
        back.reach
    );
    for (a, b) in frame.k.iter().zip(&back.k) {
        assert!((a - b).abs() < 0.02, "{a} came back {b}");
    }
}

#[test]
fn a_damaged_voice_is_refused_rather_than_read() {
    assert_eq!(UnitVoice::parse(b"RIFF").unwrap_err(), UnitError::NotAVoice);
    assert_eq!(
        UnitVoice::parse(&VOICE[..9]).unwrap_err(),
        UnitError::Truncated
    );
    for cut in (0..VOICE.len()).step_by(997) {
        assert!(UnitVoice::parse(&VOICE[..cut]).is_err(), "cut at {cut}");
    }
    // whatever a flipped byte makes of the header and the index, reading and speaking it must not panic.
    for at in (4..2400).step_by(7) {
        let mut bent = VOICE.to_vec();
        bent[at] ^= 0xff;
        if let Ok(voice) = UnitVoice::parse(&bent) {
            let opts = Options {
                units: Some(voice),
                ..Options::default()
            };
            render_speech("Watch the heat.", &opts);
        }
    }
}

#[test]
fn the_excitation_is_as_loud_as_a_frame_says() {
    let mut frame = UnitFrame::SILENT;
    frame.gain = 0.1;
    for (voicing, hz) in [(0.0, 0.0), (1.0, 105.0)] {
        frame.voicing = voicing;
        frame.reach = voicing;
        let mut tube = Tube::new(12, 11_025.0, 0.0, DEFAULT_SEED);
        let mut out = vec![0.0f32; 11_025];
        for chunk in out.chunks_mut(64) {
            tube.run(&frame, &frame, (hz, hz), chunk);
        }
        let level = rms(&out, 2000, out.len());
        assert!(
            (level / 0.1 - 1.0).abs() < 0.1,
            "voicing {voicing}: {level}"
        );
    }
}

#[test]
fn a_render_lasts_as_long_as_its_plan() {
    let speech = say(LINE, Voice::woman());
    assert_eq!(
        speech.duration,
        speech_duration(LINE, &with(Voice::woman()))
    );
    let tail = speech.samples.len() as f32 / SR as f32 - speech.duration;
    assert!((0.07..0.09).contains(&tail), "tail {tail}");
}

#[test]
fn the_same_line_is_the_same_samples() {
    let (a, b) = (say(LINE, Voice::woman()), say(LINE, Voice::woman()));
    assert_eq!(a.samples, b.samples);
    let mut opts = with(Voice::woman());
    opts.seed = 7;
    assert_ne!(a.samples, render_speech(LINE, &opts).samples);
}

#[test]
fn it_makes_a_sound_and_never_clips() {
    for name in VOICE_NAMES {
        let speech = say(LINE, Voice::named(name));
        let level = rms(&speech.samples, 0, speech.samples.len());
        let top = speech.samples.iter().fold(0.0f32, |p, s| p.max(s.abs()));
        assert!(level > 0.01, "{name}: rms {level}");
        assert!(top < 0.99, "{name}: peak {top}");
    }
}

// the lag at which a stretch of samples best repeats itself, as a pitch in Hz, looked for within a third of an octave of `near`: wider, and a strong first formant passes for a pitch.
fn period(x: &[f32], near: f64) -> f64 {
    let lags = (SR as f64 / (near * 1.25)) as usize..=(SR as f64 / (near * 0.8)) as usize;
    let alike = |lag: usize| -> f64 {
        (0..x.len() - lag)
            .map(|i| x[i] as f64 * x[i + lag] as f64)
            .sum::<f64>()
            / (x.len() - lag) as f64
    };
    let best = lags.max_by(|&a, &b| alike(a).total_cmp(&alike(b))).unwrap();
    SR as f64 / best as f64
}

// the tune is the plan's, not the recording's: the same units an octave apart. the vowel listened to is early in a long phrase, where a voice with no range holds its pitch level; at the end of one the pitch is on its way down and there is no one pitch to hear.
#[test]
fn a_vowel_is_spoken_at_the_pitch_the_plan_asks_for() {
    for f0 in [140.0, 200.0, 260.0] {
        let speech = say("me and you are all here today", steady(f0));
        let vowel = speech.plan.phones.iter().find(|p| p.name == "IY").unwrap();
        let (from, to) = window(vowel);
        let heard = period(&speech.samples[from..to], f0 as f64);
        let wanted = pitch_at(&speech.plan.pitch, (vowel.start + vowel.end) / 2.0) as f64;
        assert!(
            (heard / wanted - 1.0).abs() < 0.04,
            "asked {wanted}, heard {heard}"
        );
    }
}

// silence in the plan is silence in the buffer, and a pause does not hum.
#[test]
fn a_pause_is_quiet() {
    let speech = say("Stop. Go.", Voice::woman());
    let pause = speech
        .plan
        .phones
        .iter()
        .find(|p| p.name == SILENCE && p.end - p.start > 200.0)
        .unwrap();
    let (from, to) = window(pause);
    let whole = rms(&speech.samples, 0, speech.samples.len());
    assert!(rms(&speech.samples, from, to) < whole * 0.02);
}

// a sibilant is noise and a vowel is not: the units keep the difference the recording had.
#[test]
fn a_fricative_hisses_and_a_vowel_does_not() {
    let speech = say("see", steady(200.0));
    let crossings = |name: &str| {
        let span = speech.plan.phones.iter().find(|p| p.name == name).unwrap();
        let (from, to) = window(span);
        let flips = speech.samples[from..to]
            .windows(2)
            .filter(|w| (w[0] < 0.0) != (w[1] < 0.0))
            .count();
        flips as f64 / (to - from) as f64 * SR as f64
    };
    assert!(
        crossings("S") > 3.0 * crossings("IY"),
        "{} {}",
        crossings("S"),
        crossings("IY")
    );
}

// a device with no room for a whole line takes it a block at a time, and must get the very samples a whole render is made of.
#[test]
fn a_line_streamed_is_the_line_rendered() {
    let voice = units();
    let opts = with(Voice::woman());
    let speech = render_speech(LINE, &opts);
    let mut stream = UnitStream::new(&speech.plan, &opts.voice, &voice, opts.seed);
    assert_eq!(stream.sample_rate(), voice.sample_rate() as f32);
    let mut streamed = Vec::new();
    let mut block = [0.0f32; UNIT_BLOCK];
    let promised = stream.remaining();
    while stream.next_block(&mut block) {
        streamed.extend_from_slice(&block);
    }
    assert_eq!(streamed.len(), promised * UNIT_BLOCK);
    assert!(
        !stream.next_block(&mut block),
        "a finished stream stays finished"
    );

    // the whole render, asked for at the stream's own rate, is those samples and nothing else.
    let native = Options {
        sample_rate: voice.sample_rate(),
        ..opts
    };
    let whole = render_speech(LINE, &native).samples;
    assert_eq!(whole[..], streamed[..whole.len()]);
}

// a small voice that carries leftovers, made here rather than shipped: every pair of a few phonemes, each a voiced stretch with a pulse every hundred samples.
fn rich_voice_held(bits: usize, step: usize) -> Vec<u8> {
    let names: Vec<&str> = PHONEMES.iter().map(|p| p.name).collect();
    let id = |name: &str| names.iter().position(|&n| n == name).unwrap() as u8;
    let (hop, frames) = (256usize, 6usize);
    let frame = |voiced: bool| UnitFrame {
        gain: 0.05,
        voicing: voiced as u8 as f32,
        reach: 0.5 * voiced as u8 as f32,
        ..UnitFrame::SILENT
    };
    let leftover = |voiced: bool| Leftover {
        samples: (0..frames * hop)
            .map(|i| {
                if voiced && i % 100 == 50 {
                    8.0
                } else {
                    0.25 * ((i * 7 % 13) as f32 / 6.0 - 1.0)
                }
            })
            .collect(),
        marks: if voiced {
            (0..frames * hop / 100)
                .map(|i| (i * 100 + 50) as u32)
                .collect()
        } else {
            Vec::new()
        },
    };
    let said = ["_", "M", "IY", "S"];
    let mut units = Vec::new();
    for a in said {
        for b in said {
            if a == "_" && b == "_" {
                continue;
            }
            let voiced = a != "S" && b != "S" && a != "_" && b != "_";
            units.push(Unit {
                pair: (id(a), id(b)),
                join: 3,
                frames: vec![frame(voiced); frames],
                leftover: leftover(voiced),
            });
        }
    }
    UnitVoice::pack(&UnitParts {
        rate: 22_050,
        order: 12,
        hop,
        emphasis: 0.9,
        tract: 1.17,
        names: &names,
        halves: &vec![Halves::default(); names.len()],
        units: &units,
        leftover_bits: bits,
        leftover_step: step,
    })
}

fn rich_voice() -> Vec<u8> {
    rich_voice_held(8, 1)
}

#[test]
fn a_voice_can_carry_what_its_recordings_left_behind() {
    let bytes = rich_voice();
    let voice = UnitVoice::parse(&bytes).expect("a rich voice reads");
    assert!(voice.has_leftover());
    assert!(
        !units().has_leftover(),
        "the shipped voice is the light one"
    );
    for cut in (0..bytes.len()).step_by(1009) {
        assert!(UnitVoice::parse(&bytes[..cut]).is_err(), "cut at {cut}");
    }

    // a leftover sample comes back from its byte close to what went in, the loud ones included; and nothing lies outside the stream.
    let (m, iy) = (voice.id("M").unwrap(), voice.id("IY").unwrap());
    let cut = voice.pair(m, iy).0;
    let start = cut.at as i64 * voice.hop() as i64;
    assert!(
        (voice.leftover(start + 50) - 8.0).abs() < 0.3,
        "{}",
        voice.leftover(start + 50)
    );
    assert!(voice.leftover(start + 51).abs() < 0.3);
    assert_eq!(voice.leftover(-1), 0.0);
    assert_eq!(voice.leftover(i64::MAX / 2), 0.0);

    // the pulse nearest a place, and how far its neighbours are.
    let (mark, before, after) = voice.pulse_near(start as u32 + 260).unwrap();
    assert_eq!((mark as i64 - start, before, after), (250, 100, 100));
}

// kept as every other sample in four bits, a leftover is a quarter the size: the samples kept stand for their neighbours, and the loud ones still come back loud.
#[test]
fn a_leftover_can_be_held_in_a_quarter_of_the_room() {
    let (whole, thin) = (rich_voice(), rich_voice_held(4, 2));
    let voice = UnitVoice::parse(&thin).expect("a thinned voice reads");
    assert!(voice.has_leftover());
    let light = 8 * 6 * 15; // roughly what the fifteen units weigh without leftovers, in bytes
    assert!(
        (thin.len() - light) * 3 < whole.len() - light,
        "{} against {}",
        thin.len(),
        whole.len()
    );
    for cut in (0..thin.len()).step_by(503) {
        assert!(UnitVoice::parse(&thin[..cut]).is_err(), "cut at {cut}");
    }
    let (m, iy) = (voice.id("M").unwrap(), voice.id("IY").unwrap());
    let start = voice.pair(m, iy).0.at as i64 * voice.hop() as i64;
    assert!(
        (voice.leftover(start + 50) - 16.0).abs() < 0.5,
        "{}",
        voice.leftover(start + 50)
    );
    assert_eq!(voice.leftover(start + 51), 0.0);
    assert!(voice.leftover(start + 52).abs() < 1.0);
    assert_eq!(voice.leftover(i64::MAX / 2), 0.0);

    let opts = Options {
        units: Some(voice),
        sample_rate: 22_050,
        ..Options::voice(steady(200.0))
    };
    let speech = render_speech("me see", &opts);
    assert!(rms(&speech.samples, 0, speech.samples.len()) > 0.01);
}

#[test]
fn a_voice_with_leftovers_speaks_and_streams_the_same() {
    let bytes = rich_voice();
    let voice = UnitVoice::parse(&bytes).unwrap();
    let opts = Options {
        units: Some(voice),
        sample_rate: 22_050,
        ..Options::voice(steady(200.0))
    };
    let speech = render_speech("me see", &opts);
    assert!(rms(&speech.samples, 0, speech.samples.len()) > 0.001);
    assert!(speech.samples.iter().all(|s| s.is_finite()));
    assert_eq!(speech.samples, render_speech("me see", &opts).samples);

    let mut stream = UnitStream::new(&speech.plan, &opts.voice, &voice, opts.seed);
    let mut streamed = Vec::new();
    let mut block = [0.0f32; UNIT_BLOCK];
    while stream.next_block(&mut block) {
        streamed.extend_from_slice(&block);
    }
    assert_eq!(speech.samples[..], streamed[..speech.samples.len()]);

    // the voiced part is spoken at the plan's pitch with the recording's own cycles: one every 110 samples at 200 Hz, though they were recorded every 100.
    let vowel = speech.plan.phones.iter().find(|p| p.name == "IY").unwrap();
    let at = |ms: f32| (ms / 1000.0 * 22_050.0) as usize;
    let (from, to) = (at(vowel.start + 20.0), at(vowel.end - 20.0));
    let alike = |lag: usize| -> f64 {
        (from..to - lag)
            .map(|i| speech.samples[i] as f64 * speech.samples[i + lag] as f64)
            .sum()
    };
    let best = (80..140)
        .max_by(|&a, &b| alike(a).total_cmp(&alike(b)))
        .unwrap();
    assert!((106..=114).contains(&best), "a cycle every {best} samples");
}

// each rich voice is its plain voice with the leftovers added: the same units, and something to drive them with.
#[test]
fn the_rich_voices_carry_leftovers_and_speak() {
    let english: &[u8] = include_bytes!("../voices/en-female-rich.vbu");
    let italian: &[u8] = include_bytes!("../voices/it-female-rich.vbu");
    for (bytes, lang, text) in [
        (english, Lang::En, "Systems nominal."),
        (italian, Lang::It, "La città è bella."),
    ] {
        let voice = UnitVoice::parse(bytes).expect("a rich voice reads");
        assert!(voice.has_leftover());
        let opts = Options {
            units: Some(voice),
            lang,
            ..Options::voice(Voice::woman())
        };
        let speech = render_speech(text, &opts);
        assert!(rms(&speech.samples, 0, speech.samples.len()) > 0.01);
    }
    assert!(!units().has_leftover());
    assert!(english.len() <= 1024 * 1024, "{} bytes", english.len());
    assert!(italian.len() <= 1024 * 1024, "{} bytes", italian.len());
}

// the english man is as small as the woman, carries leftovers in his rich twin only, and speaks at his own low pitch.
#[test]
fn the_english_man_speaks_at_his_own_pitch() {
    let plain: &[u8] = include_bytes!("../voices/en-male.vbu");
    let rich: &[u8] = include_bytes!("../voices/en-male-rich.vbu");
    assert!(plain.len() <= 256 * 1024, "{} bytes", plain.len());
    assert!(rich.len() <= 1024 * 1024, "{} bytes", rich.len());
    for (bytes, leftover) in [(plain, false), (rich, true)] {
        let units = UnitVoice::parse(bytes).expect("the english man reads");
        assert_eq!(units.has_leftover(), leftover);
        let v = Voice {
            tract: Voice::man().tract,
            ..steady(85.0)
        };
        let opts = Options {
            units: Some(units),
            ..Options::voice(v)
        };
        let speech = render_speech("me and you are all here today", &opts);
        let vowel = speech.plan.phones.iter().find(|p| p.name == "IY").unwrap();
        let (from, to) = window(vowel);
        let heard = period(&speech.samples[from..to], 85.0);
        let wanted = pitch_at(&speech.plan.pitch, (vowel.start + vowel.end) / 2.0) as f64;
        assert!(
            (heard / wanted - 1.0).abs() < 0.04,
            "asked {wanted}, heard {heard}"
        );
        assert!(speech.samples.iter().all(|x| x.abs() < 1.0));
    }
}

#[test]
fn the_italian_man_speaks_at_his_own_pitch_and_holds_his_doubles() {
    let plain: &[u8] = include_bytes!("../voices/it-male.vbu");
    let rich: &[u8] = include_bytes!("../voices/it-male-rich.vbu");
    assert!(plain.len() <= 256 * 1024, "{} bytes", plain.len());
    assert!(rich.len() <= 1024 * 1024, "{} bytes", rich.len());
    for (bytes, leftover) in [(plain, false), (rich, true)] {
        let units = UnitVoice::parse(bytes).expect("the italian man reads");
        assert_eq!(units.has_leftover(), leftover);
        let v = Voice {
            tract: Voice::man().tract,
            ..steady(104.0)
        };
        let opts = Options {
            units: Some(units),
            lang: Lang::It,
            ..Options::voice(v)
        };
        let speech = render_speech("la mia vita, la sera", &opts);
        let vowel = speech.plan.phones.iter().find(|p| p.name == "IY").unwrap();
        let (from, to) = window(vowel);
        let heard = period(&speech.samples[from..to], 104.0);
        let wanted = pitch_at(&speech.plan.pitch, (vowel.start + vowel.end) / 2.0) as f64;
        assert!(
            (heard / wanted - 1.0).abs() < 0.04,
            "asked {wanted}, heard {heard}"
        );
        assert!(speech.samples.iter().all(|x| x.abs() < 1.0));
        // what the ear missed in the first italian voices: `sette` came out `sete`. the difference it hears is the mouth shut, silent, for longer.
        let shut = |text: &str| {
            let s = render_speech(text, &opts).samples;
            let step = SR as usize / 200;
            let loudest = (0..s.len() / step)
                .map(|k| rms(&s, k * step, (k + 1) * step))
                .fold(0.0, f64::max);
            let (mut run, mut best) = (0, 0);
            let voiced: Vec<usize> = (0..s.len() / step)
                .filter(|&k| rms(&s, k * step, (k + 1) * step) > loudest * 0.1)
                .collect();
            for k in voiced[0]..*voiced.last().unwrap() {
                run = if rms(&s, k * step, (k + 1) * step) < loudest * 0.03 {
                    run + 1
                } else {
                    0
                };
                best = best.max(run);
            }
            best * 5
        };
        for (single, double) in [("sete", "sette"), ("note", "notte")] {
            let (a, b) = (shut(single), shut(double));
            assert!(
                b >= a * 3 && b >= 40,
                "{single} shut {a} ms, {double} {b} ms"
            );
        }
    }
}

// a voice cut before italian had its own sounds still says them, each with the one nearest it.
#[test]
fn a_voice_without_the_italian_sounds_still_says_them() {
    let opts = Options {
        units: Some(units()),
        lang: Lang::It,
        ..Options::voice(Voice::woman())
    };
    let speech = render_speech("Sette notti, gnocchi e pizza.", &opts);
    assert!(rms(&speech.samples, 0, speech.samples.len()) > 0.01);
    assert!(speech
        .samples
        .iter()
        .all(|x| x.is_finite() && x.abs() < 1.0));
}

// the italian voice keeps each stressed vowel apart from the same vowel unstressed, and the plan asks for the right one.
#[test]
fn the_italian_voice_speaks_and_tells_a_stressed_vowel_from_a_plain_one() {
    let bytes: &[u8] = include_bytes!("../voices/it-female.vbu");
    let voice = UnitVoice::parse(bytes).expect("the italian voice reads");
    assert!(bytes.len() <= 256 * 1024, "{} bytes", bytes.len());

    let (plain, marked) = (voice.id("AA").unwrap(), voice.id("AA1").unwrap());
    assert_eq!(voice.ids("AA", false), Some((plain, plain)));
    assert_eq!(voice.ids("AA", true), Some((marked, plain)));
    // a consonant has no stressed self, and the english voice has none for anything.
    let t = voice.id("T").unwrap();
    assert_eq!(voice.ids("T", true), Some((t, t)));
    assert_eq!(units().ids("AA", true).map(|(a, b)| a == b), Some(true));
    // a pair missing under the stressed name is found under the plain one rather than given up on.
    let m = voice.ids("M", false).unwrap();
    assert!(voice.way(m, (marked, plain)).1.len > 0);

    // the dictionary says which E and O open: the rules alone say every one closed.
    let words: &[u8] = include_bytes!("../voices/it.vbd");
    let opts = Options {
        units: Some(voice),
        lang: Lang::It,
        dictionary: Some(Dictionary::parse(words).unwrap()),
        ..Options::voice(Voice::woman())
    };
    let speech = render_speech("La città è bella, oggi.", &opts);
    assert!(rms(&speech.samples, 0, speech.samples.len()) > 0.01);
    let stressed: Vec<&str> = speech
        .plan
        .phones
        .iter()
        .filter(|p| p.stressed)
        .map(|p| p.name)
        .collect();
    assert_eq!(stressed, ["AA", "EH", "AO"], "cittA, bElla, Oggi");
}
