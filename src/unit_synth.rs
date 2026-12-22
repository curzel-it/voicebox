// frames in, samples out: a pulse train and noise through an all-pole lattice. the frames say what the tract is doing; the pitch is handed in beside them, because the tune belongs to the plan and not to the recording.

use crate::phonemes::{phoneme, Kind};
use crate::prosody::{pitch_at, PitchPoint, Plan, MIN_AUDIBLE_GAP, SILENCE};
use crate::rng::Rng;
use crate::segment::Segment;
use crate::synth::heard_pitch;
use crate::unit_voice::{Span, UnitFrame, UnitVoice, MAX_ORDER};
use crate::voices::Voice;

// uniform noise in -1..1 has a third of the power of a unit signal.
const NOISE_UNIT: f32 = 1.732_050_8;

// the noise that stands in for a pulse's top end is loudest just after the pulse and dies away before the next: its level between pulses, the extra at a pulse, and the time that extra takes to fall to a third.
const PUFF_FLOOR: f32 = 0.45;
const PUFF_PEAK: f32 = 1.3;
const PUFF_MS: f32 = 1.77;

// how quickly the post-filter's level follows the signal, per sample.
const LEVEL_TRACK: f32 = 0.002;

// second-order allpass sections that smear a pulse over a few milliseconds without touching its spectrum: (centre Hz, pole radius).
const DISPERSION: [(f32, f32); 3] = [(420.0, 0.86), (1250.0, 0.82), (2700.0, 0.78)];

#[derive(Clone, Copy, Default)]
struct Allpass {
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl Allpass {
    fn new(hz: f32, radius: f32, sample_rate: f32) -> Allpass {
        let w = core::f32::consts::TAU * hz / sample_rate;
        Allpass {
            a1: -2.0 * radius * w.cos(),
            a2: radius * radius,
            ..Allpass::default()
        }
    }

    fn step(&mut self, x: f32) -> f32 {
        let y = self.a2 * x + self.a1 * self.x1 + self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1;
        self.x1 = x;
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

// the excitation and the filter, with everything that has to survive from one stretch of samples to the next.
pub struct Tube {
    order: usize,
    sample_rate: f32,
    emphasis: f32,
    back: [f32; MAX_ORDER + 1],
    until_pulse: f32, // samples
    carry: f32,
    smear: [Allpass; 3],
    smeared: bool,
    cap: f32, // Hz above which a voiced sound is never pulses; zero is no cap
    low: [f32; 2],
    under: [f32; 2],
    puff: f32,
    puff_decay: f32,
    sharpen: (f32, f32, f32), // post-filter: how far the valleys are pushed down, how far the peaks are kept, and the tilt put back
    heard: [f32; MAX_ORDER],  // what went into the post-filter, newest first
    sharp: [f32; MAX_ORDER],  // what came out of it, newest first
    level: (f32, f32),        // smoothed power into and out of it
    bright: f32,
    breath: f32,
    jitter: f32,
    shimmer: f32,
    last: f32,
    rng: Rng,
}

impl Tube {
    // `emphasis` is the pre-emphasis the frames were analysed under; it is undone on the way out.
    pub fn new(order: usize, sample_rate: f32, emphasis: f32, seed: u32) -> Tube {
        let sr = sample_rate;
        Tube {
            order: order.min(MAX_ORDER),
            sample_rate: sr,
            emphasis,
            back: [0.0; MAX_ORDER + 1],
            until_pulse: 0.0,
            carry: 0.0,
            smear: [
                Allpass::new(DISPERSION[0].0, DISPERSION[0].1, sr),
                Allpass::new(DISPERSION[1].0, DISPERSION[1].1, sr),
                Allpass::new(DISPERSION[2].0, DISPERSION[2].1, sr),
            ],
            smeared: true,
            cap: 0.0,
            low: [0.0; 2],
            under: [0.0; 2],
            puff: 0.0,
            puff_decay: (-1000.0 / (PUFF_MS * sr)).exp(),
            sharpen: (0.0, 0.0, 0.0),
            heard: [0.0; MAX_ORDER],
            sharp: [0.0; MAX_ORDER],
            level: (0.0, 0.0),
            bright: 0.0,
            breath: 0.0,
            jitter: 0.0,
            shimmer: 0.0,
            last: 0.0,
            rng: Rng::new(seed),
        }
    }

    // noise let through under a voiced frame, 0..1 of the voice's own level.
    pub fn set_breath(&mut self, breath: f32) {
        self.breath = breath;
    }

    // how far one glottal cycle's length and loudness stray from the last, as a fraction.
    pub fn set_roughness(&mut self, jitter: f32, shimmer: f32) {
        self.jitter = jitter;
        self.shimmer = shimmer;
    }

    // a bare pulse is the classic buzz; this is here so the difference can be heard.
    pub fn set_smeared(&mut self, smeared: bool) {
        self.smeared = smeared;
    }

    // a voiced frame is pulses as far up as its `reach` says and noise above, puffed out at each pulse: that is where a real voice stops being periodic and a pulse train starts to buzz. this caps how far up pulses may go whatever a frame says; zero is no cap.
    pub fn set_mixed(&mut self, hz: f32) {
        self.cap = hz;
    }

    // the crossover's one-pole coefficient for a frame that is voiced up to `reach` of the band, or none if it is voice all the way.
    fn crossover(&self, reach: f32) -> Option<f32> {
        let nyquist = self.sample_rate / 2.0;
        let mut hz = reach * nyquist;
        if self.cap > 0.0 {
            hz = hz.min(self.cap);
        }
        (hz < 0.98 * nyquist)
            .then(|| (1.0 - (-core::f32::consts::TAU * hz / self.sample_rate).exp()).max(0.02))
    }

    // a post-filter of the kind a telephone codec ends with: the tract's own shape, mildly, once more - which leaves the formant peaks where they are and pushes down what lies between them, where a coarse excitation leaves its fuzz. `valleys` under `peaks`, both 0..1; equal, or zero, is off.
    pub fn set_sharpened(&mut self, valleys: f32, peaks: f32, tilt: f32) {
        self.sharpen = (valleys, peaks, tilt);
    }

    // fills `out` gliding from frame `a` to frame `b` and from `hz.0` to `hz.1`; a pitch of zero is no voice at all.
    pub fn run(&mut self, a: &UnitFrame, b: &UnitFrame, hz: (f32, f32), out: &mut [f32]) {
        self.pass(a, b, hz, None, out);
    }

    // the same glide with the excitation handed in, a sample for a sample at unit level: the tube supplies only the loudness and the tract.
    pub fn run_driven(
        &mut self,
        a: &UnitFrame,
        b: &UnitFrame,
        excitation: &[f32],
        out: &mut [f32],
    ) {
        self.pass(a, b, (0.0, 0.0), Some(excitation), out);
    }

    fn pass(
        &mut self,
        a: &UnitFrame,
        b: &UnitFrame,
        hz: (f32, f32),
        given: Option<&[f32]>,
        out: &mut [f32],
    ) {
        let n = out.len();
        if n == 0 {
            return;
        }
        let inv = 1.0 / n as f32;
        let order = self.order;
        let mut k = a.k;
        let mut dk = [0.0; MAX_ORDER];
        for (step, (from, to)) in dk.iter_mut().zip(a.k.iter().zip(&b.k)).take(order) {
            *step = (to - from) * inv;
        }
        let (mut gain, dgain) = (a.gain, (b.gain - a.gain) * inv);
        let va = if hz.0 > 0.0 { a.voicing } else { 0.0 };
        let vb = if hz.1 > 0.0 { b.voicing } else { 0.0 };
        let (mut voicing, dvoicing) = (va, (vb - va) * inv);
        let ends = (
            self.crossover(if hz.0 > 0.0 { a.reach } else { 0.0 }),
            self.crossover(if hz.1 > 0.0 { b.reach } else { 0.0 }),
        );
        let mixing = ends.0.is_some() || ends.1.is_some();
        let (mut split, dsplit) = {
            let (from, to) = (ends.0.unwrap_or(1.0), ends.1.unwrap_or(1.0));
            (from, (to - from) * inv)
        };
        let from = if hz.0 > 0.0 { hz.0 } else { hz.1 };
        let to = if hz.1 > 0.0 { hz.1 } else { hz.0 };
        let (mut pitch, dpitch) = (from, (to - from) * inv);

        // the post-filter wants the tract as a plain predictor, worked out once for the stretch from the coefficients half way along it.
        let (valleys, peaks, tilt) = self.sharpen;
        let sharpened = peaks > valleys;
        let mut zeros = [0.0; MAX_ORDER];
        let mut poles = [0.0; MAX_ORDER];
        if sharpened {
            let mut predictor = [0.0; MAX_ORDER];
            for i in 0..order {
                let reflection = 0.5 * (a.k[i] + b.k[i]);
                let before = predictor;
                for j in 0..i {
                    predictor[j] = before[j] + reflection * before[i - 1 - j];
                }
                predictor[i] = reflection;
            }
            let (mut zero, mut pole) = (1.0, 1.0);
            for i in 0..order {
                zero *= valleys;
                pole *= peaks;
                zeros[i] = predictor[i] * zero;
                poles[i] = predictor[i] * pole;
            }
        }

        for (at, sample) in out.iter_mut().enumerate() {
            let mut pulse = self.carry;
            self.carry = 0.0;
            if pitch > 0.0 {
                self.until_pulse -= 1.0;
                if self.until_pulse <= 0.0 {
                    let period =
                        self.sample_rate / pitch * (1.0 + self.jitter * self.rng.bipolar());
                    // a pulse between two samples is shared by both, or the period snaps to whole samples and the voice turns rough.
                    let late = -self.until_pulse;
                    let amp = period.sqrt() * (1.0 + self.shimmer * self.rng.bipolar());
                    pulse += amp * late;
                    self.carry = amp * (1.0 - late);
                    self.until_pulse += period;
                    self.puff = 1.0;
                }
            } else {
                self.until_pulse = 0.0;
            }
            if self.smeared {
                for section in self.smear.iter_mut() {
                    pulse = section.step(pulse);
                }
            }
            let hiss = (1.0 - voicing * voicing).max(0.0).sqrt() + self.breath * voicing;
            let noise = self.rng.bipolar() * NOISE_UNIT;
            if mixing {
                let puffed = noise * (PUFF_FLOOR + PUFF_PEAK * self.puff);
                self.puff *= self.puff_decay;
                self.low[0] += split * (pulse - self.low[0]);
                self.low[1] += split * (self.low[0] - self.low[1]);
                self.under[0] += split * (puffed - self.under[0]);
                self.under[1] += split * (self.under[0] - self.under[1]);
                pulse = self.low[1] + (puffed - self.under[1]);
                split += dsplit;
            }
            let mut f = gain
                * match given {
                    Some(excitation) => excitation.get(at).copied().unwrap_or(0.0),
                    None => voicing * pulse + hiss * noise,
                };

            for i in (0..order).rev() {
                f -= k[i] * self.back[i];
                self.back[i + 1] = self.back[i] + k[i] * f;
            }
            self.back[0] = f;
            if sharpened {
                let mut y = f;
                for i in 0..order {
                    y += zeros[i] * self.heard[i] - poles[i] * self.sharp[i];
                }
                self.heard.copy_within(0..order - 1, 1);
                self.heard[0] = f;
                self.sharp.copy_within(0..order - 1, 1);
                self.sharp[0] = y;
                // sharpening the peaks dulls the whole; a little brightness goes back, and the level is held to what came in.
                let lit = y - tilt * self.bright;
                self.bright = y;
                self.level.0 += LEVEL_TRACK * (f * f - self.level.0);
                self.level.1 += LEVEL_TRACK * (lit * lit - self.level.1);
                f = lit * (self.level.0 / (self.level.1 + 1e-12)).sqrt().min(4.0);
            }
            self.last = f + self.emphasis * self.last;
            *sample = self.last;

            for (k, step) in k.iter_mut().zip(&dk).take(order) {
                *k += step;
            }
            gain += dgain;
            voicing += dvoicing;
            pitch += dpitch;
        }
    }
}

// the post-filter a unit voice is heard through: how far the valleys between formants are pushed down, and how far the peaks are kept. heard beside the plain voice, this was the better one.
const SHARPENED: (f32, f32) = (0.5, 0.8);

// samples the tube makes between one look at the plan and the next.
const BLOCK: usize = 32;

// the buffer runs this long past the words, so the last resonance can ring out.
const TAIL_MS: f32 = 80.0;

// a knot that is no recorded frame at all: silence.
const NO_FRAME: u32 = u32::MAX;

// a recorded frame and the moment the plan wants it heard.
#[derive(Clone, Copy)]
struct Knot {
    t: f32, // ms
    frame: u32,
}

// how long each phoneme ran in the recordings it will be spoken from, in ms and one per segment (zero for what is not a phoneme): the way into it from whatever comes before plus the way out of it to whatever comes after.
pub fn unit_lengths(segments: &[Segment], v: &Voice, units: &UnitVoice) -> Vec<f32> {
    let quiet = units.id(SILENCE).unwrap_or(0);
    let silence = (quiet, quiet);
    let frame_ms = units.hop() as f32 / units.sample_rate() as f32 * 1000.0;
    // what is heard at each segment: a phoneme, a silence, or nothing at all for a word boundary too short to hear.
    let heard: Vec<Option<(u8, u8)>> = segments
        .iter()
        .map(|s| match s {
            Segment::Phone { name, stress, .. } => {
                Some(units.ids(name, *stress != 0).unwrap_or(silence))
            }
            Segment::Pause { .. } => Some(silence),
            Segment::Boundary if v.word_gap >= MIN_AUDIBLE_GAP => Some(silence),
            Segment::Boundary => None,
        })
        .collect();
    (0..segments.len())
        .map(|i| {
            let Some(here) = heard[i].filter(|_| matches!(segments[i], Segment::Phone { .. }))
            else {
                return 0.0;
            };
            let before = heard[..i].iter().rev().flatten().next().copied();
            let after = heard[i + 1..].iter().flatten().next().copied();
            let entry = units.way(before.unwrap_or(silence), here).1;
            let exit = units.way(here, after.unwrap_or(silence)).0;
            (entry.len + exit.len) as f32 * frame_ms
        })
        .collect()
}

fn frame_at(span: Span, entry: Span, j: u32) -> u32 {
    if j < entry.len {
        entry.at + j
    } else {
        span.at + (j - entry.len)
    }
}

// lays every phoneme's recorded frames along the plan's timeline. a sound is stretched evenly to its planned length, except a stop, whose release keeps its own speed while the closure before it waits.
fn knots(plan: &Plan, units: &UnitVoice) -> Vec<Knot> {
    let quiet = units.id(SILENCE).unwrap_or(0);
    let silence = (quiet, quiet);
    let id = |i: usize| -> (u8, u8) {
        plan.phones
            .get(i)
            .and_then(|p| units.ids(p.name, p.stressed))
            .unwrap_or(silence)
    };
    let frame_ms = units.hop() as f32 / units.sample_rate() as f32 * 1000.0;
    let mut out = Vec::new();

    for (i, phone) in plan.phones.iter().enumerate() {
        let before = if i == 0 { silence } else { id(i - 1) };
        let (here, after) = (id(i), id(i + 1));
        let entry = units.way(before, here).1;
        // nothing follows the last silence, so nothing is on its way.
        let exit = if here == silence && i + 1 == plan.phones.len() {
            Span::default()
        } else {
            units.way(here, after).0
        };
        let count = entry.len + exit.len;
        if count == 0 {
            continue;
        }
        let (start, length) = (phone.start, phone.end - phone.start);
        let natural = count as f32 * frame_ms;

        if phone.name == SILENCE && length > natural {
            for j in 0..entry.len {
                out.push(Knot {
                    t: start + (j as f32 + 0.5) * frame_ms,
                    frame: entry.at + j,
                });
            }
            out.push(Knot {
                t: start + entry.len as f32 * frame_ms,
                frame: NO_FRAME,
            });
            out.push(Knot {
                t: phone.end - exit.len as f32 * frame_ms,
                frame: NO_FRAME,
            });
            for j in 0..exit.len {
                out.push(Knot {
                    t: phone.end - (exit.len - j) as f32 * frame_ms + 0.5 * frame_ms,
                    frame: exit.at + j,
                });
            }
            continue;
        }

        let held = length > natural && phoneme(phone.name).is_some_and(|p| p.kind == Kind::Plosive);
        // a stop with time to spare spends it in its closure: everything up to its quietest frame keeps its recorded speed from the start, everything after it keeps its speed to the end, and the quiet lasts as long as it must.
        let quietest = if held {
            (0..count)
                .min_by(|&a, &b| {
                    let level = |j| units.frame(frame_at(exit, entry, j)).gain;
                    level(a).total_cmp(&level(b))
                })
                .unwrap_or(0)
        } else {
            0
        };
        for j in 0..count {
            let frame = frame_at(exit, entry, j);
            let early = start + (j as f32 + 0.5) * frame_ms;
            let late = phone.end - (count - j) as f32 * frame_ms + 0.5 * frame_ms;
            if !held {
                let t = start + (j as f32 + 0.5) / count as f32 * length;
                out.push(Knot { t, frame });
            } else if j < quietest {
                out.push(Knot { t: early, frame });
            } else if j > quietest {
                out.push(Knot { t: late, frame });
            } else {
                out.push(Knot { t: early, frame });
                out.push(Knot { t: late, frame });
            }
        }
    }
    out
}

fn blend(a: &UnitFrame, b: &UnitFrame, u: f32) -> UnitFrame {
    let mut out = *a;
    for (k, to) in out.k.iter_mut().zip(&b.k) {
        *k += (to - *k) * u;
    }
    out.gain += (b.gain - a.gain) * u;
    out.voicing += (b.voicing - a.voicing) * u;
    out.reach += (b.reach - a.reach) * u;
    out
}

// four-point cubic through the samples either side of a fractional position.
fn cubic(x: &[f32], at: f32) -> f32 {
    let i = at as usize;
    let u = at - i as f32;
    let get = |j: isize| {
        x.get((i as isize + j).max(0) as usize)
            .copied()
            .unwrap_or(0.0)
    };
    let (p0, p1, p2, p3) = (get(-1), get(0), get(1), get(2));
    let a = -0.5 * p0 + 1.5 * p1 - 1.5 * p2 + 0.5 * p3;
    let b = p0 - 2.5 * p1 + 2.0 * p2 - 0.5 * p3;
    let c = -0.5 * p0 + 0.5 * p2;
    ((a * u + b) * u + c) * u + p1
}

// samples in one block of a stream.
pub const UNIT_BLOCK: usize = BLOCK;

// in a voice that carries its recordings' leftovers, a glottal cycle is laid down around its pulse, reaching back as well as forward, so the excitation has to be made this far ahead of the samples being handed over. blocks; nine of them is a little over the longest cycle's reach.
const LEAD: usize = 9;

// excitation not yet handed over: a power of two comfortably over the lead.
const AHEAD: usize = 1024;

// a line being spoken a block at a time: what a device with no room for the whole line holds while it talks. the knots are laid out once; after that each block costs a few frame decodes and some hundreds of multiplies, and nothing is allocated.
pub struct UnitStream<'a> {
    units: UnitVoice<'a>,
    voice: Voice,
    knots: Vec<Knot>,
    pitch: Vec<PitchPoint>,
    tube: Tube,
    rate: f32,
    cursor: usize,
    left: UnitFrame,
    right: UnitFrame,
    from: UnitFrame,
    from_hz: f32,
    made: usize, // blocks whose frames and pitch have been worked out
    done: usize, // blocks handed over
    blocks: usize,
    // only a voice with leftovers uses what follows.
    ahead: [f32; AHEAD],
    glides: [(UnitFrame, UnitFrame); 16],
    until_pulse: f32, // samples
    raw_knot: usize,
    raw_at: i64,
    raw_left: usize,
    hiss: Rng,
}

// what one block of the plan comes to: the frames it glides between, the pitch at each end, and the stretch of the timeline between two knots that its end falls in.
struct Glide {
    from: UnitFrame,
    to: UnitFrame,
    hz: (f32, f32),
    begin: f32,
    end: f32,
    until: f32, // ms, where the block ends
}

impl<'a> UnitStream<'a> {
    pub fn new(plan: &Plan, v: &Voice, units: &UnitVoice<'a>, seed: u32) -> UnitStream<'a> {
        let warp = (v.tract / units.tract()).clamp(0.6, 1.6);
        let rate = units.sample_rate() as f32 * warp;
        let mut tube = Tube::new(units.order(), rate, units.emphasis(), seed);
        tube.set_sharpened(SHARPENED.0, SHARPENED.1, 0.0);
        tube.set_breath(v.breath);
        tube.set_roughness(v.jitter, v.shimmer);
        let knots = knots(plan, units);
        let total = ((plan.duration + TAIL_MS) / 1000.0 * rate) as usize;
        let mut stream = UnitStream {
            units: *units,
            voice: v.clone(),
            right: UnitFrame::SILENT,
            knots,
            pitch: plan.pitch.clone(),
            tube,
            rate,
            cursor: 0,
            left: UnitFrame::SILENT,
            from: UnitFrame::SILENT,
            from_hz: 0.0,
            made: 0,
            done: 0,
            blocks: total.div_ceil(BLOCK),
            ahead: [0.0; AHEAD],
            glides: [(UnitFrame::SILENT, UnitFrame::SILENT); 16],
            until_pulse: 0.0,
            raw_knot: usize::MAX,
            raw_at: 0,
            raw_left: 0,
            hiss: Rng::new(seed ^ 0x5bd1_e995),
        };
        stream.right = stream.decode(0);
        stream.from_hz = stream.sung(0.0);
        stream
    }

    // samples a second coming out: the voice's own rate, moved by how far the speaker's tract is from the recorded one. a host resamples, or plays at this rate.
    pub fn sample_rate(&self) -> f32 {
        self.rate
    }

    // blocks still to come.
    pub fn remaining(&self) -> usize {
        self.blocks - self.done
    }

    fn decode(&self, knot: usize) -> UnitFrame {
        match self.knots.get(knot) {
            Some(k) if k.frame != NO_FRAME => self.units.frame(k.frame),
            _ => UnitFrame::SILENT,
        }
    }

    fn sung(&self, t: f32) -> f32 {
        let hz = pitch_at(&self.pitch, t);
        if self.voice.quantize > 0.0 {
            heard_pitch(hz, &self.voice)
        } else {
            hz
        }
    }

    // works out the next block of the plan.
    fn glide(&mut self) -> Glide {
        let block_ms = BLOCK as f32 / self.rate * 1000.0;
        let t = (self.made + 1) as f32 * block_ms;
        while self.cursor < self.knots.len() && self.knots[self.cursor].t <= t {
            self.cursor += 1;
            self.left = self.right;
            self.right = self.decode(self.cursor);
        }
        let begin = if self.cursor == 0 {
            t - block_ms
        } else {
            self.knots[self.cursor - 1].t
        };
        let end = self.knots.get(self.cursor).map_or(t + block_ms, |k| k.t);
        let u = ((t - begin) / (end - begin).max(1e-3)).clamp(0.0, 1.0);
        let to = blend(&self.left, &self.right, u);
        let to_hz = self.sung(t);
        let glide = Glide {
            from: self.from,
            to,
            hz: (self.from_hz, to_hz),
            begin,
            end,
            until: t,
        };
        self.from = to;
        self.from_hz = to_hz;
        self.made += 1;
        glide
    }

    // the excitation for one block of a voice with leftovers, written ahead of where the tube has got to. a voiced stretch is the recording's own glottal cycles, each laid whole around a pulse at the plan's pitch and overlapping its neighbours; an unvoiced one is the recording's own leftover played straight, for as long as the frame has any, and noise after that.
    fn excite(&mut self, glide: &Glide) {
        let block = self.made - 1;
        let knot = self.cursor.checked_sub(1).and_then(|i| self.knots.get(i));
        let Some(frame) = knot.map(|k| k.frame).filter(|&f| f != NO_FRAME) else {
            self.until_pulse = 0.0;
            return;
        };
        let hop = self.units.hop();
        let sample_ms = 1000.0 / self.rate;
        let handed = (self.done * BLOCK) as i64;
        for n in 0..BLOCK {
            let at = (block * BLOCK + n) as i64;
            if self.left.voicing > 0.0 {
                self.raw_left = 0;
                self.until_pulse -= 1.0;
                if self.until_pulse > 0.0 {
                    continue;
                }
                let hz = glide.hz.0 + (glide.hz.1 - glide.hz.0) * n as f32 / BLOCK as f32;
                let period = self.rate / hz.max(40.0);
                self.until_pulse += period;
                // how far the recording had got at this moment: the knot's own frame, and on toward the next as the plan moves between them.
                let t = glide.until - (BLOCK - n) as f32 * sample_ms;
                let u = ((t - glide.begin) / (glide.end - glide.begin).max(1e-3)).clamp(0.0, 1.0);
                let place = frame as f32 * hop as f32 + u * hop as f32;
                let near = self
                    .units
                    .pulse_near(place as u32)
                    .filter(|&(mark, ..)| (mark as f32 - place).abs() < 2.0 * hop as f32);
                let Some((mark, before, after)) = near else {
                    // the recording has no cycle to give here; a bare pulse of the same strength stands in.
                    self.ahead[at as usize % AHEAD] += period.sqrt();
                    continue;
                };
                // each side of the cycle reaches as far as its own neighbour on that side or the next pulse being laid, whichever is nearer.
                let side = |gap: u32| -> i64 {
                    let own = if gap > 0 && (gap as f32) < 1.6 * period {
                        gap as f32
                    } else {
                        period
                    };
                    own.min(period).min((LEAD * BLOCK - BLOCK) as f32) as i64
                };
                let (back, forth) = (side(before), side(after));
                for d in -back..=forth {
                    if at + d < handed {
                        continue;
                    }
                    let reach = if d < 0 { back } else { forth }.max(1) as f32;
                    let window = 0.5 + 0.5 * (core::f32::consts::PI * d as f32 / reach).cos();
                    self.ahead[(at + d) as usize % AHEAD] +=
                        window * self.units.leftover(mark as i64 + d);
                }
            } else {
                self.until_pulse = 0.0;
                if self.raw_knot != self.cursor {
                    self.raw_knot = self.cursor;
                    self.raw_at = frame as i64 * hop as i64;
                    self.raw_left = hop;
                }
                self.ahead[at as usize % AHEAD] += if self.raw_left > 0 {
                    self.raw_left -= 1;
                    self.raw_at += 1;
                    self.units.leftover(self.raw_at - 1)
                } else {
                    self.hiss.bipolar() * NOISE_UNIT
                };
            }
        }
    }

    // fills one block and says whether it did; false once the line is over.
    pub fn next_block(&mut self, block: &mut [f32; UNIT_BLOCK]) -> bool {
        if self.done >= self.blocks {
            return false;
        }
        if !self.units.has_leftover() {
            let glide = self.glide();
            self.tube.run(&glide.from, &glide.to, glide.hz, block);
            self.done += 1;
            return true;
        }
        while self.made < self.done + LEAD {
            let glide = self.glide();
            self.glides[(self.made - 1) % 16] = (glide.from, glide.to);
            self.excite(&glide);
        }
        let mut driven = [0.0; UNIT_BLOCK];
        for (n, slot) in driven.iter_mut().enumerate() {
            let at = (self.done * BLOCK + n) % AHEAD;
            *slot = self.ahead[at];
            self.ahead[at] = 0.0;
        }
        let (from, to) = self.glides[self.done % 16];
        self.tube.run_driven(&from, &to, &driven, block);
        self.done += 1;
        true
    }
}

// a plan spoken with recorded units, all of it at once and at whatever rate was asked. the plan says when and at what pitch, the units say what the tract was doing; a voice's `tract` plays the units faster or slower, which is what moves a formant.
pub fn render_unit_plan(
    plan: &Plan,
    v: &Voice,
    units: &UnitVoice,
    sample_rate: u32,
    seed: u32,
) -> Vec<f32> {
    let mut stream = UnitStream::new(plan, v, units, seed);
    let rate = stream.sample_rate();
    let mut raw = vec![0.0; stream.remaining() * BLOCK];
    for block in raw.as_chunks_mut::<BLOCK>().0 {
        stream.next_block(block);
    }

    let step = rate / sample_rate as f32;
    let wanted = ((plan.duration + TAIL_MS) / 1000.0 * sample_rate as f32) as usize;
    (0..wanted)
        .map(|n| cubic(&raw, n as f32 * step).clamp(-1.0, 1.0))
        .collect()
}
