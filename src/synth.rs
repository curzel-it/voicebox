// a Klatt cascade formant synthesizer: atoms in, samples out, no audio API and no idea what a word is.
//
//   source → nasal pole → nasal zero → R1 → R2 → R3 → R4 → R5 → tilt → out
//                                                                  ↑
//                                                  frication ──────┘ (parallel, added at the end)
//
// the source is a glottal pulse differentiated, because a mouth radiates the derivative of the flow leaving it.

use std::f32::consts::PI;

use crate::math::round_half_up;
use crate::phonemes::{Formants, B4, B5, F4, F5};
use crate::prosody::{pitch_at, AtomKind, Plan};
use crate::rng::Rng;
use crate::voices::Voice;

pub const DEFAULT_SEED: u32 = 0x5eed_1234;

// samples between coefficient recomputes - 0.7ms of lag at 44.1k, nothing next to a 9ms burst.
const COEF_INTERVAL: i32 = 32;

// pole and zero park on top of each other whenever nothing is nasal, so the cascade carries them with no branch and no click when one turns on.
const NASAL_PARK: f32 = 300.0;
const NASAL_BW: f32 = 120.0;

// the fraction of the noise driving the tract rather than the cavity in front of the constriction. a split has to add up to one, not be a second gain beside the first.
const FRIC_BACK: f32 = 0.22;

// the voice bar: the hum escaping a shut mouth. BAR_BW has to ring longer than a pitch period or the pulses stay separate blips and it rattles.
const BAR_HZ: f32 = 200.0;
const BAR_BW: f32 = 28.0;
const BAR_GAIN: f32 = 0.5;

// how loud the noise branch runs before the per-phoneme amp scales it.
const FRIC_GAIN: f32 = 8.0;

// a two-pole resonator, the Klatt form. unity gain at DC, which is what lets five of them stack.
#[derive(Default)]
struct Resonator {
    a: f32,
    b: f32,
    c: f32,
    y1: f32,
    y2: f32,
}

impl Resonator {
    fn set(&mut self, freq: f32, bw: f32, sr: f32) {
        let c = -(-2.0 * PI * bw / sr).exp();
        let b = 2.0 * (-PI * bw / sr).exp() * (2.0 * PI * freq / sr).cos();
        self.a = 1.0 - b - c;
        self.b = b;
        self.c = c;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.y1 + self.c * self.y2;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

// an antiresonator: the same numbers upside down, a notch instead of a peak. the nose swallowing a band out of the middle is what makes a nasal.
#[derive(Default)]
struct Antiresonator {
    a: f32,
    b: f32,
    c: f32,
    x1: f32,
    x2: f32,
}

impl Antiresonator {
    fn set(&mut self, freq: f32, bw: f32, sr: f32) {
        let c = -(-2.0 * PI * bw / sr).exp();
        let b = 2.0 * (-PI * bw / sr).exp() * (2.0 * PI * freq / sr).cos();
        let a = 1.0 - b - c;
        self.a = 1.0 / a;
        self.b = -b / a;
        self.c = -c / a;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.a * x + self.b * self.x1 + self.c * self.x2;
        self.x2 = self.x1;
        self.x1 = x;
        y
    }
}

// a true bandpass, with zeros at DC and at Nyquist - NOT the resonator above, which passes the whole low end of anything fed to it. (RBJ bandpass, unity gain at the peak.)
#[derive(Default)]
struct Bandpass {
    b0: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Bandpass {
    fn set(&mut self, freq: f32, bw: f32, sr: f32) {
        let w0 = 2.0 * PI * freq / sr;
        let alpha = w0.sin() * bw / (2.0 * freq);
        let a0 = 1.0 + alpha;
        self.b0 = alpha / a0;
        self.b2 = -alpha / a0;
        self.a1 = -2.0 * w0.cos() / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

// bandwidths follow their formant. fixed bandwidths are the most obvious tell of a cheap formant synth.
fn bandwidths(f: &Formants, scale: f32) -> Formants {
    [
        (f[0] * 0.075).max(40.0) * scale,
        (f[1] * 0.055).max(65.0) * scale,
        (f[2] * 0.05).max(100.0) * scale,
    ]
}

struct Anchor {
    t: f32,
    f: Formants,
}

// targets sit at atom centres and the tract sweeps in a straight line between them; that sweep is coarticulation.
struct Tract {
    anchors: Vec<Anchor>,
    cursor: usize,
}

impl Tract {
    fn new(plan: &Plan) -> Self {
        let anchors = plan
            .atoms
            .iter()
            .filter_map(|a| {
                a.f.map(|f| Anchor {
                    t: (a.start + a.end) / 2.0,
                    f,
                })
            })
            .collect();
        Tract { anchors, cursor: 0 }
    }

    fn at(&mut self, time: f32) -> Option<Formants> {
        if self.anchors.is_empty() {
            return None;
        }
        while self.cursor < self.anchors.len() - 1 && time > self.anchors[self.cursor + 1].t {
            self.cursor += 1;
        }
        let a = &self.anchors[self.cursor];
        let Some(b) = self.anchors.get(self.cursor + 1) else {
            return Some(a.f);
        };
        if time <= a.t {
            return Some(a.f);
        }
        let span = b.t - a.t;
        if span <= 0.0 {
            return Some(b.f);
        }
        let u = (time - a.t) / span;
        Some([
            a.f[0] + (b.f[0] - a.f[0]) * u,
            a.f[1] + (b.f[1] - a.f[1]) * u,
            a.f[2] + (b.f[2] - a.f[2]) * u,
        ])
    }
}

// one-pole smoothing for the amplitudes: every atom edge is a step, and a step in amplitude is a click.
struct Smoother {
    k: f32,
    v: f32,
}

impl Smoother {
    fn new(tau_ms: f32, sr: f32) -> Self {
        Smoother {
            k: 1.0 - (-1000.0 / (tau_ms * sr)).exp(),
            v: 0.0,
        }
    }

    fn step(&mut self, target: f32) -> f32 {
        self.v += (target - self.v) * self.k;
        self.v
    }

    // sharp in, gentle out. a rectangular gate splatters energy across the spectrum at both edges.
    fn step_asym(&mut self, target: f32, k_down: f32) -> f32 {
        self.v += (target - self.v) * if target > self.v { self.k } else { k_down };
        self.v
    }
}

// a voice that quantizes speaks on a grid of whole steps rather than the contour prosody drew.
pub(crate) fn heard_pitch(hz: f32, v: &Voice) -> f32 {
    let q = v.quantize;
    if q <= 0.0 || q.is_nan() {
        return hz;
    }
    v.f0 * (round_half_up((hz / v.f0).log2() * 12.0 / q) * q / 12.0).exp2()
}

pub fn render_utterance(plan: &Plan, v: &Voice, sample_rate: u32, seed: u32) -> Vec<f32> {
    let sr = sample_rate as f32;
    let atoms = &plan.atoms;

    // a tail, so the last resonance rings out instead of being guillotined.
    let total = (((plan.duration + 80.0) / 1000.0 * sr).ceil() as usize).max(1);
    let mut out = vec![0.0f32; total];
    let Some(last) = atoms.last() else { return out };
    let last_end = last.end;

    let mut rng = Rng::new(seed);
    let mut tract = Tract::new(plan);

    let mut rnp = Resonator::default();
    let mut rnz = Antiresonator::default();
    let mut r1 = Resonator::default();
    let mut r2 = Resonator::default();
    let mut r3 = Resonator::default();
    let mut r4 = Resonator::default();
    let mut r5 = Resonator::default();
    let mut rfric = Bandpass::default();
    let mut rbar = Bandpass::default();

    let f4 = F4 * v.tract;
    let f5 = F5 * v.tract;

    // amplitudes get 4ms; the frication band gets 1.2ms because a plosive burst is only nine.
    let mut s_av = Smoother::new(4.0, sr);
    let mut s_ah = Smoother::new(5.0, sr);
    let mut s_af = Smoother::new(1.2, sr);
    let af_release = 1.0 - (-1000.0 / (7.0 * sr)).exp(); // 1.2ms in, 7ms out
    let mut s_bar = Smoother::new(4.0, sr);
    let mut s_ff = Smoother::new(1.2, sr);
    let mut s_back = Smoother::new(1.2, sr);

    let mut atom_index = 0;
    let mut phase = 1.0f32; // starts past 1 so the first period opens immediately
    let mut period_f0 = v.f0;
    let mut period_amp = 1.0f32;
    let mut prev_flow = 0.0f32;
    let mut tilt_state = 0.0f32;
    let mut dc_x = 0.0f32;
    let mut dc_y = 0.0f32;

    // the spectral tilt: a one-pole standing in for how fast the source rolls off.
    let tilt_hz = 9000.0 - v.tilt * 6200.0;
    let tilt_k = 1.0 - (-2.0 * PI * tilt_hz / sr).exp();

    // Rosenberg model B: a slow open, a fast close, a flat shut portion. oq separates pressed from breathy.
    let t1 = v.oq * 0.6;
    let t2 = v.oq * 0.4;

    let mut coef_countdown = 0;
    let mut cur_f: Formants = tract
        .anchors
        .first()
        .map_or([500.0, 1500.0, 2500.0], |a| a.f);

    for (i, sample) in out.iter_mut().enumerate() {
        let t_ms = i as f32 / sr * 1000.0;

        while atom_index < atoms.len() - 1 && t_ms >= atoms[atom_index].end {
            atom_index += 1;
        }
        let atom = &atoms[atom_index];
        let past = t_ms >= last_end;

        // ---- targets for this sample -----------------------------------------
        // a voiced closure is not a quiet vowel - the mouth is shut, so the buzz gets its own path around the cascade.
        let is_bar = atom.kind == AtomKind::Silence && atom.av > 0.0;
        let gate = |x: f32| if past { 0.0 } else { x };
        let av = s_av.step(gate(if is_bar { 0.0 } else { atom.av }));
        let bar = s_bar.step(gate(if is_bar { atom.av } else { 0.0 }));
        let ah = s_ah.step(gate(atom.ah));
        let af = s_af.step_asym(gate(atom.af), af_release);
        let ff = s_ff.step(if atom.ff != 0.0 { atom.ff } else { 1800.0 });
        let back = s_back.step(gate(atom.back.unwrap_or(FRIC_BACK)));

        if coef_countdown <= 0 {
            coef_countdown = COEF_INTERVAL;
            if let Some(f) = tract.at(t_ms) {
                cur_f = f;
            }
            let bw = bandwidths(&cur_f, v.bw_scale);
            r1.set(cur_f[0], bw[0], sr);
            r2.set(cur_f[1], bw[1], sr);
            r3.set(cur_f[2], bw[2], sr);
            r4.set(f4, B4 * v.bw_scale, sr);
            r5.set(f5, B5 * v.bw_scale, sr);
            rbar.set(BAR_HZ, BAR_BW, sr);

            // park the pole and the zero on top of each other unless this atom is a nasal.
            let nasal = atom.kind == AtomKind::Nasal;
            rnp.set(if nasal { atom.np } else { NASAL_PARK }, NASAL_BW, sr);
            rnz.set(if nasal { atom.nz } else { NASAL_PARK }, NASAL_BW * 1.6, sr);

            let bf = if atom.bf != 0.0 { atom.bf } else { 1200.0 };
            rfric.set(ff.max(200.0), bf.max(120.0), sr);
        } else {
            coef_countdown -= 1;
        }

        // ---- the glottis ------------------------------------------------------
        let contour = pitch_at(&plan.pitch, t_ms);
        let f0 = if v.quantize > 0.0 {
            heard_pitch(contour, v)
        } else {
            contour
        };

        // the phase is advanced by the jittered pitch, not the contour pitch: a glottal cycle has one length, decided when it starts.
        phase += period_f0 / sr;
        if phase >= 1.0 {
            phase -= phase.floor();
            // jitter and shimmer are per-cycle rather than continuous; a smooth wobble is vibrato, not a person.
            period_f0 = f0 * (1.0 + v.jitter * rng.bipolar());
            period_amp = 1.0 + v.shimmer * rng.bipolar();
        }

        let flow = if phase < t1 {
            0.5 * (1.0 - (PI * phase / t1).cos())
        } else if phase < t1 + t2 {
            (PI * (phase - t1) / (2.0 * t2)).cos()
        } else {
            0.0
        };

        // radiation from the lips differentiates the flow, normalised by the period so raising the pitch does not raise the volume.
        let derivative = (flow - prev_flow) * (sr / period_f0.max(50.0));
        prev_flow = flow;

        let noise = rng.bipolar();

        // ---- through the tract ------------------------------------------------
        // band-limited by the constriction before any of it goes anywhere, so what drives the tract is the shaped burst and not raw hiss.
        let fric = rfric.run(noise) * af;

        let mut x =
            derivative * av * period_amp * 0.16 + noise * ah * 0.5 + fric * FRIC_GAIN * back;
        x = rnp.run(x);
        x = rnz.run(x);
        x = r1.run(x);
        x = r2.run(x);
        x = r3.run(x);
        x = r4.run(x);
        x = r5.run(x);

        // both branches run every sample, always, and the amplitude gates the OUTPUT rather than the filter: a resonator that stops being run goes stale, and it steps when it resumes.

        // frication is made at the constriction, in front of most of the tract, so it skips the cascade and joins at the end.
        x += fric * FRIC_GAIN * (1.0 - back);

        // the voice bar, around everything.
        x += rbar.run(derivative * 0.16) * bar * BAR_GAIN;

        tilt_state += (x - tilt_state) * tilt_k;
        let y = tilt_state;

        // block the DC the differentiator and the resonators leave behind, or it eats headroom and thumps on every phrase.
        let hp = y - dc_x + 0.995 * dc_y;
        dc_x = y;
        dc_y = hp;

        *sample = hp;
    }

    normalize(&mut out);
    out
}

// scales only when the peak is actually over: fixed gain would clip a shouted line, and per-line normalisation would make a quiet one loud.
fn normalize(buf: &mut [f32]) {
    let peak = buf.iter().fold(0.0f32, |p, x| p.max(x.abs()));
    if peak > 0.92 {
        let g = 0.92 / peak;
        buf.iter_mut().for_each(|x| *x *= g);
    }
}
