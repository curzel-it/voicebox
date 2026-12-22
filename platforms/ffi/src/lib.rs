// VoiceBox behind a C ABI. The library itself names no `unsafe`; every raw pointer lives here.
//
// A host makes a handle, tells it who speaks and with which recordings, and asks it to speak:
//
//   vb_host *h = vb_new();
//   vb_voice(h, "woman", 5);
//   vb_units(h, bytes, len);          // optional: a unit voice, copied in
//   vb_dictionary(h, bytes, len);     // optional: a pronouncing dictionary, copied in
//   size_t n = vb_speak(h, "Hello.", 6);
//   const float *samples = vb_samples(h);   // n samples at vb_sample_rate_of(h), until the next vb_speak
//   vb_free(h);
//
// Text is UTF-8 as (pointer, length); anything that is not UTF-8 is read as if it were, never refused.
// A length of 0 is always allowed, and the pointer is then never read.
// Setters answer 1 when they took the value and 0 when they did not; nothing here panics on what a host passes.

use std::collections::HashMap;

use voicebox::{
    render_speech, speech_duration, text_to_segments_with, Dictionary, Lang, Options, Segment,
    UnitVoice, Voice,
};

pub struct Host {
    voice: Voice,
    lang: Lang,
    seed: u32,
    sample_rate: u32,
    units: Vec<u8>,
    dictionary: Vec<u8>,
    samples: Vec<f32>,
    rate: u32,
    out: Vec<u8>,
}

fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if len == 0 || ptr.is_null() {
        return &[];
    }
    // SAFETY: the host promises `len` readable bytes at `ptr` for the length of the call.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

fn text(ptr: *const u8, len: usize) -> String {
    String::from_utf8_lossy(bytes(ptr, len)).into_owned()
}

fn host<'a>(h: *mut Host) -> Option<&'a mut Host> {
    // SAFETY: a non-null handle came from vb_new and has not been given to vb_free.
    unsafe { h.as_mut() }
}

impl Host {
    // the options a render is asked with: the recordings are read in place, every time, since they are bytes the handle owns.
    fn speak<R>(&self, f: impl FnOnce(&Options) -> R) -> R {
        let opts = Options {
            voice: self.voice.clone(),
            lang: self.lang,
            units: (!self.units.is_empty())
                .then(|| UnitVoice::parse(&self.units).ok())
                .flatten(),
            dictionary: (!self.dictionary.is_empty())
                .then(|| Dictionary::parse(&self.dictionary).ok())
                .flatten(),
            seed: self.seed,
            sample_rate: self.sample_rate,
            ..Options::default()
        };
        f(&opts)
    }
}

#[no_mangle]
pub extern "C" fn vb_new() -> *mut Host {
    let defaults = Options::default();
    Box::into_raw(Box::new(Host {
        voice: Voice::woman(),
        lang: Lang::En,
        seed: defaults.seed,
        sample_rate: defaults.sample_rate,
        units: Vec::new(),
        dictionary: Vec::new(),
        samples: Vec::new(),
        rate: defaults.sample_rate,
        out: Vec::new(),
    }))
}

/// # Safety
/// `h` came from `vb_new` and is not used again.
#[no_mangle]
pub unsafe extern "C" fn vb_free(h: *mut Host) {
    if !h.is_null() {
        drop(Box::from_raw(h));
    }
}

// man, woman or ai, every knob back to that voice's own. 0 for any other name.
#[no_mangle]
pub extern "C" fn vb_voice(h: *mut Host, name: *const u8, len: usize) -> u32 {
    let Some(h) = host(h) else { return 0 };
    let name = text(name, len);
    if !voicebox::VOICE_NAMES.contains(&name.as_str()) {
        return 0;
    }
    h.voice = Voice::named(&name);
    1
}

// one knob by its field name, as the command line has it: f0, rate, tract, range, jitter, ...
#[no_mangle]
pub extern "C" fn vb_knob(h: *mut Host, key: *const u8, len: usize, value: f32) -> u32 {
    let Some(h) = host(h) else { return 0 };
    h.voice.set(&text(key, len), &value.to_string()) as u32
}

// "en" or "it". 0 for anything else, and the language stays as it was.
#[no_mangle]
pub extern "C" fn vb_lang(h: *mut Host, code: *const u8, len: usize) -> u32 {
    let Some(h) = host(h) else { return 0 };
    let code = text(code, len).to_ascii_lowercase();
    if code != "en" && code != "it" {
        return 0;
    }
    h.lang = Lang::parse(&code);
    1
}

#[no_mangle]
pub extern "C" fn vb_seed(h: *mut Host, seed: u32) -> u32 {
    host(h).map_or(0, |h| {
        h.seed = seed;
        1
    })
}

#[no_mangle]
pub extern "C" fn vb_sample_rate(h: *mut Host, rate: u32) -> u32 {
    host(h).map_or(0, |h| {
        h.sample_rate = rate;
        1
    })
}

// a unit voice to speak with, copied in. a length of 0 goes back to the formant tract; bytes that are not a unit voice are refused and change nothing.
#[no_mangle]
pub extern "C" fn vb_units(h: *mut Host, ptr: *const u8, len: usize) -> u32 {
    let Some(h) = host(h) else { return 0 };
    let b = bytes(ptr, len);
    if !b.is_empty() && UnitVoice::parse(b).is_err() {
        return 0;
    }
    h.units = b.to_vec();
    1
}

// a pronouncing dictionary, copied in, under the same terms as vb_units.
#[no_mangle]
pub extern "C" fn vb_dictionary(h: *mut Host, ptr: *const u8, len: usize) -> u32 {
    let Some(h) = host(h) else { return 0 };
    let b = bytes(ptr, len);
    if !b.is_empty() && Dictionary::parse(b).is_err() {
        return 0;
    }
    h.dictionary = b.to_vec();
    1
}

// says the text into the handle's buffer; how many samples it came to.
#[no_mangle]
pub extern "C" fn vb_speak(h: *mut Host, ptr: *const u8, len: usize) -> usize {
    let Some(h) = host(h) else { return 0 };
    let line = text(ptr, len);
    let speech = h.speak(|o| render_speech(&line, o));
    h.rate = speech.sample_rate;
    h.samples = speech.samples;
    h.samples.len()
}

// the last vb_speak's samples, mono f32, valid until the next vb_speak or vb_free.
#[no_mangle]
pub extern "C" fn vb_samples(h: *mut Host) -> *const f32 {
    host(h).map_or(std::ptr::null(), |h| h.samples.as_ptr())
}

// the rate the last vb_speak's samples are at, in Hz.
#[no_mangle]
pub extern "C" fn vb_sample_rate_of(h: *mut Host) -> u32 {
    host(h).map_or(0, |h| h.rate)
}

// how long saying it would take, in seconds, without a sample made.
#[no_mangle]
pub extern "C" fn vb_duration(h: *mut Host, ptr: *const u8, len: usize) -> f32 {
    let Some(h) = host(h) else { return 0.0 };
    let line = text(ptr, len);
    h.speak(|o| speech_duration(&line, o))
}

// the phonemes the text is said with, as the command line prints them: names space separated, "/" for a pause. UTF-8 at the pointer, vb_out_len bytes of it, valid until the next text this handle hands back.
#[no_mangle]
pub extern "C" fn vb_phonemes(h: *mut Host, ptr: *const u8, len: usize) -> *const u8 {
    let Some(h) = host(h) else {
        return std::ptr::null();
    };
    let line = text(ptr, len);
    let segments =
        h.speak(|o| text_to_segments_with(&line, o.lang, &HashMap::new(), o.dictionary.as_ref()));
    let names: Vec<&str> = segments
        .iter()
        .filter_map(|s| match s {
            Segment::Pause { .. } => Some("/"),
            Segment::Phone { .. } => Some(s.name()),
            Segment::Boundary => None,
        })
        .collect();
    h.out = names.join(" ").into_bytes();
    h.out.as_ptr()
}

#[no_mangle]
pub extern "C" fn vb_out_len(h: *mut Host) -> usize {
    host(h).map_or(0, |h| h.out.len())
}

// room for a host to write bytes into, for hosts that cannot hand over a pointer of their own (wasm). give it back with vb_free_bytes.
#[no_mangle]
pub extern "C" fn vb_alloc(len: usize) -> *mut u8 {
    let mut v = vec![0u8; len.max(1)];
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr` and `len` are exactly what one `vb_alloc` call took and gave.
#[no_mangle]
pub unsafe extern "C" fn vb_free_bytes(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        let n = len.max(1);
        drop(Vec::from_raw_parts(ptr, n, n));
    }
}
