// the reference take through the C ABI: the same bits a Swift, Kotlin or JavaScript host must get.
use std::fs;
use std::path::Path;

use voicebox::{render_speech, Dictionary, Options, UnitVoice, Voice};
use voicebox_ffi::*;

pub const LINE: &str = "Hull integrity at thirty percent.";
// the reference take, as every platform's test pins it: how many samples, their energy, and eight of them.
// not their bits: sin, exp and pow come from each platform's own maths library, and wasm differs from
// native by at most 6e-7, 122 dB under the signal. these tolerances are far above that and far below hearing.
pub const COUNT: usize = 116_862;
pub const ENERGY: f64 = 204.812_345_511_964;
pub const PROBES: [f32; 8] = [
    0.134_640_02,
    0.055_837_315,
    0.031_053_096,
    0.028_678_063,
    0.002_537_477_3,
    -0.086_859_53,
    0.001_846_642_1,
    0.0,
];

fn energy(samples: &[f32]) -> f64 {
    samples.iter().map(|&s| s as f64 * s as f64).sum()
}

fn probes(samples: &[f32]) -> [f32; 8] {
    std::array::from_fn(|i| samples[(i + 1) * samples.len() / 9])
}

fn voice(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../voices")
            .join(name),
    )
    .unwrap()
}

fn through_the_door(units: &[u8], dictionary: &[u8], line: &str) -> (Vec<f32>, u32) {
    let h = vb_new();
    assert_eq!(vb_voice(h, b"woman".as_ptr(), 5), 1);
    assert_eq!(vb_units(h, units.as_ptr(), units.len()), 1);
    assert_eq!(vb_dictionary(h, dictionary.as_ptr(), dictionary.len()), 1);
    let n = vb_speak(h, line.as_ptr(), line.len());
    let out = unsafe { std::slice::from_raw_parts(vb_samples(h), n) }.to_vec();
    let rate = vb_sample_rate_of(h);
    unsafe { vb_free(h) };
    (out, rate)
}

#[test]
fn the_door_says_what_the_library_says() {
    let (units, dictionary) = (voice("en-female.vbu"), voice("en.vbd"));
    let (samples, rate) = through_the_door(&units, &dictionary, LINE);
    let direct = render_speech(
        LINE,
        &Options {
            units: Some(UnitVoice::parse(&units).unwrap()),
            dictionary: Some(Dictionary::parse(&dictionary).unwrap()),
            ..Options::voice(Voice::woman())
        },
    );
    assert_eq!(rate, direct.sample_rate);
    assert_eq!(samples, direct.samples);
    println!(
        "COUNT {} ENERGY {:?} PROBES {:?} at {rate} Hz",
        samples.len(),
        energy(&samples),
        probes(&samples)
    );
    assert_eq!(
        samples.len(),
        COUNT,
        "the reference take is a different length"
    );
    assert!(
        (energy(&samples) / ENERGY - 1.0).abs() < 1e-5,
        "the reference take is a different loudness"
    );
    for (got, want) in probes(&samples).iter().zip(PROBES) {
        assert!(
            (got - want).abs() < 1e-4,
            "the reference take moved: {got} for {want}"
        );
    }
}

#[test]
fn nothing_a_host_passes_is_fatal() {
    let h = vb_new();
    let quiet = vb_speak(h, std::ptr::null(), 0);
    let tail = unsafe { std::slice::from_raw_parts(vb_samples(h), quiet) };
    assert!(
        tail.iter().all(|s| s.abs() < 1e-3),
        "nothing to say is silence"
    );
    assert_eq!(vb_voice(h, b"robot".as_ptr(), 5), 0);
    assert_eq!(vb_lang(h, b"fr".as_ptr(), 2), 0);
    assert_eq!(vb_knob(h, b"nope".as_ptr(), 4, 1.0), 0);
    assert_eq!(vb_knob(h, b"f0".as_ptr(), 2, 180.0), 1);
    assert_eq!(vb_units(h, b"not a voice".as_ptr(), 11), 0);
    assert_eq!(vb_dictionary(h, b"not a dictionary".as_ptr(), 16), 0);
    let bad = [b'h', b'i', 0xff, b'.'];
    assert!(
        vb_speak(h, bad.as_ptr(), bad.len()) > 0,
        "bytes that are not UTF-8 are still read"
    );
    let p = vb_phonemes(h, b"hi.".as_ptr(), 3);
    let said =
        std::str::from_utf8(unsafe { std::slice::from_raw_parts(p, vb_out_len(h)) }).unwrap();
    assert!(said.starts_with("HH ") && said.ends_with(" /"), "{said}");
    assert!(vb_duration(h, b"hello there".as_ptr(), 11) > 0.3);
    unsafe { vb_free(h) };
    unsafe { vb_free(std::ptr::null_mut()) };
    let p = vb_alloc(16);
    unsafe { vb_free_bytes(p, 16) };
}
