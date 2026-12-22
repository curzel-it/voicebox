// a voice made of measured speech: diphones stored as linear-prediction frames, read in place from the bytes a host hands over. nothing here makes a sound; unit_synth.rs does.

use crate::phonemes::kin;

// the most reflection coefficients a frame can carry; a voice file says how many it uses.
pub const MAX_ORDER: usize = 24;

// gain byte to decibels: 0 is silence, 255 is full scale.
const GAIN_STEP_DB: f32 = 0.375;
const GAIN_FLOOR_DB: f32 = -95.625;

// a coefficient byte spans this much log-area ratio either side of zero.
const LAR_SPAN: f32 = 8.0;

// one instant of a vocal tract: reflection coefficients, the level of what excites them, and how much of that is voice rather than noise.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitFrame {
    pub k: [f32; MAX_ORDER],
    pub gain: f32,    // linear, the excitation's rms
    pub voicing: f32, // 0 noise .. 1 voice
    pub reach: f32, // how far up a voiced frame is still voice rather than breath, 0..1 of the band; a voice file keeps it in the voicing byte
}

impl UnitFrame {
    pub const SILENT: UnitFrame = UnitFrame {
        k: [0.0; MAX_ORDER],
        gain: 0.0,
        voicing: 0.0,
        reach: 0.0,
    };

    // bytes per frame in a voice file of this order: gain, voicing, then one byte per coefficient.
    pub const fn size(order: usize) -> usize {
        2 + order
    }

    pub fn decode(bytes: &[u8], order: usize) -> UnitFrame {
        let mut frame = UnitFrame::SILENT;
        if bytes[0] > 0 {
            let db = GAIN_FLOOR_DB + bytes[0] as f32 * GAIN_STEP_DB;
            frame.gain = (db / 20.0 * core::f32::consts::LN_10).exp();
        }
        // zero is unvoiced; anything else is voiced, and says how far up.
        frame.voicing = if bytes[1] > 0 { 1.0 } else { 0.0 };
        frame.reach = bytes[1] as f32 / 255.0;
        for (k, &b) in frame.k.iter_mut().zip(&bytes[2..2 + order]) {
            let lar = (b as i8) as f32 / 127.0 * LAR_SPAN;
            *k = (lar * 0.5).tanh();
        }
        frame
    }

    pub fn encode(&self, order: usize, out: &mut Vec<u8>) {
        let gain = if self.gain <= 0.0 {
            0.0
        } else {
            let db = 20.0 * self.gain.log10();
            ((db - GAIN_FLOOR_DB) / GAIN_STEP_DB)
                .round()
                .clamp(1.0, 255.0)
        };
        out.push(gain as u8);
        out.push(if self.voicing > 0.0 {
            (self.reach * 255.0).round().clamp(1.0, 255.0) as u8
        } else {
            0
        });
        for &k in &self.k[..order] {
            let k = k.clamp(-0.9996, 0.9996);
            let lar = ((1.0 + k) / (1.0 - k)).ln();
            let q = (lar / LAR_SPAN * 127.0).round().clamp(-127.0, 127.0);
            out.push(q as i8 as u8);
        }
    }
}

const MAGIC: &[u8; 4] = b"VBU3";
const HEADER: usize = 28;

// what one step of a stored leftover level is worth, in units of a frame's excitation level: a level is a 16-bit count of these.
const LEFTOVER_STEP: f32 = 1.0 / 1024.0;
// how many times the builder goes over the leftover samples to settle the levels they are rounded to.
const SETTLING: usize = 30;
const NAME: usize = 4;
const HALF: usize = 6;
const ENTRY: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitError {
    NotAVoice,
    Truncated,
    Malformed,
}

// a run of frames in the voice's frame table.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub at: u32,
    pub len: u32,
}

// one diphone as the builder hands it over: `join` frames belong to the first phoneme, the rest to the second.
#[derive(Clone, Debug)]
pub struct Unit {
    pub pair: (u8, u8),
    pub join: u8,
    pub frames: Vec<UnitFrame>,
    pub leftover: Leftover,
}

// what the tract and the loudness of a run of frames leave behind of the recording: one hop of samples per frame, at unit level, and where in them each glottal pulse falls. empty in a voice that speaks with made-up pulses.
#[derive(Clone, Debug, Default)]
pub struct Leftover {
    pub samples: Vec<f32>,
    pub marks: Vec<u32>,
}

// what a phoneme falls back on when the corpus never said it beside its neighbour: a way out of it and a way into it.
#[derive(Clone, Debug, Default)]
pub struct Halves {
    pub exit: Vec<UnitFrame>,
    pub entry: Vec<UnitFrame>,
    pub exit_leftover: Leftover,
    pub entry_leftover: Leftover,
}

// everything a voice file is made from. `names` are at most four ASCII letters; `halves` has one entry per name.
#[derive(Clone, Copy, Debug)]
pub struct UnitParts<'a> {
    pub rate: u32,
    pub order: usize,
    pub hop: usize,
    pub emphasis: f32,
    pub tract: f32,
    pub names: &'a [&'a str],
    pub halves: &'a [Halves],
    pub units: &'a [Unit],
    // how a leftover is held: this many bits a sample (1 to 8), and only every `leftover_step`th sample (1 or 2).
    pub leftover_bits: usize,
    pub leftover_step: usize,
}

// header, phoneme names, a fallback pair of half-units per phoneme, the diphone index sorted by pair, then every frame - and, in a voice that carries them, the levels a leftover sample can take, a hop of leftover samples for every frame as a few bits each naming a level, and the place of every glottal pulse. all of it is read where it lies.
#[derive(Clone, Copy, Debug)]
pub struct UnitVoice<'a> {
    rate: u32,
    order: usize,
    hop: usize,
    emphasis: f32,
    tract: f32,
    names: &'a [u8],
    halves: &'a [u8],
    index: &'a [u8],
    frames: &'a [u8],
    levels: &'a [u8],
    leftover: &'a [u8],
    bits: u32,
    thin: u32, // a leftover sample is held for every 2^thin of the stream; the rest are silent
    marks: &'a [u8],
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

impl<'a> UnitVoice<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<UnitVoice<'a>, UnitError> {
        if bytes.len() < 4 || &bytes[..4] != MAGIC {
            return Err(UnitError::NotAVoice);
        }
        if bytes.len() < HEADER {
            return Err(UnitError::Truncated);
        }
        let rate = u16::from_le_bytes([bytes[4], bytes[5]]) as u32;
        let order = bytes[6] as usize;
        let hop = u16::from_le_bytes([bytes[16], bytes[17]]) as usize;
        let names = bytes[7] as usize;
        let tract = u16::from_le_bytes([bytes[10], bytes[11]]) as f32 / 1000.0;
        let units = word(bytes, 12) as usize;
        if rate == 0 || hop == 0 || order == 0 || order > MAX_ORDER || names == 0 || tract <= 0.0 {
            return Err(UnitError::Malformed);
        }
        let halves_at = HEADER + names * NAME;
        let index_at = halves_at + names * 2 * HALF;
        let frames_at = index_at
            .checked_add(units.checked_mul(ENTRY).ok_or(UnitError::Malformed)?)
            .ok_or(UnitError::Malformed)?;
        let count = word(bytes, 20) as usize;
        let rich = bytes[9] & 1 != 0;
        let marks = if rich { word(bytes, 24) as usize } else { 0 };
        let size = |n: usize, each: usize| n.checked_mul(each).ok_or(UnitError::Malformed);
        let leftover_at = frames_at
            .checked_add(size(count, UnitFrame::size(order))?)
            .ok_or(UnitError::Malformed)?;
        let (bits, step) = (bytes[18] as usize, bytes[19] as usize);
        if rich
            && (!(1..=8).contains(&bits) || !(1..=2).contains(&step) || !hop.is_multiple_of(step))
        {
            return Err(UnitError::Malformed);
        }
        let levels = if rich { 2usize << bits } else { 0 };
        let packed = if rich {
            size(size(count, hop)? / step, bits)?.div_ceil(8)
        } else {
            0
        };
        let samples_at = leftover_at
            .checked_add(levels)
            .ok_or(UnitError::Malformed)?;
        let marks_at = samples_at.checked_add(packed).ok_or(UnitError::Malformed)?;
        let end = marks_at
            .checked_add(size(marks, 4)?)
            .ok_or(UnitError::Malformed)?;
        if bytes.len() < end {
            return Err(UnitError::Truncated);
        }
        let voice = UnitVoice {
            rate,
            order,
            hop,
            emphasis: bytes[8] as f32 / 255.0,
            tract,
            names: &bytes[HEADER..halves_at],
            halves: &bytes[halves_at..index_at],
            index: &bytes[index_at..frames_at],
            frames: &bytes[frames_at..leftover_at],
            levels: &bytes[leftover_at..samples_at],
            leftover: &bytes[samples_at..marks_at],
            bits: bits as u32,
            thin: step as u32 / 2,
            marks: &bytes[marks_at..end],
        };
        let held = (voice.frames.len() / UnitFrame::size(order)) as u64;
        let fits = |s: Span| s.at as u64 + s.len as u64 <= held;
        for half in 0..names * 2 {
            if !fits(voice.half(half)) {
                return Err(UnitError::Truncated);
            }
        }
        let mut before = None;
        for i in 0..units {
            let e = &voice.index[i * ENTRY..(i + 1) * ENTRY];
            let span = Span {
                at: word(e, 4),
                len: e[3] as u32,
            };
            if !fits(span) {
                return Err(UnitError::Truncated);
            }
            let pair = (e[0], e[1]);
            if e[2] > e[3] || before.is_some_and(|b| b >= pair) {
                return Err(UnitError::Malformed);
            }
            before = Some(pair);
        }
        if voice.id("_").is_none() {
            return Err(UnitError::Malformed);
        }
        Ok(voice)
    }

    pub fn sample_rate(&self) -> u32 {
        self.rate
    }

    pub fn order(&self) -> usize {
        self.order
    }

    // samples between one frame and the next, as recorded.
    pub fn hop(&self) -> usize {
        self.hop
    }

    pub fn emphasis(&self) -> f32 {
        self.emphasis
    }

    // the tract scale of whoever was recorded, on the scale a voice row's own `tract` is on.
    pub fn tract(&self) -> f32 {
        self.tract
    }

    // whether this voice carries what its recordings left behind, to be spoken with instead of made-up pulses.
    pub fn has_leftover(&self) -> bool {
        !self.leftover.is_empty()
    }

    // one leftover sample, at unit level: sample `at` of the stream that runs a hop to a frame, in frame order. nothing outside it.
    pub fn leftover(&self, at: i64) -> f32 {
        let Ok(at) = usize::try_from(at) else {
            return 0.0;
        };
        if at & ((1 << self.thin) - 1) != 0 {
            return 0.0;
        }
        let bit = (at >> self.thin).saturating_mul(self.bits as usize);
        let Some(&low) = self.leftover.get(bit / 8) else {
            return 0.0;
        };
        if bit + self.bits as usize > self.leftover.len() * 8 {
            return 0.0;
        }
        let high = self.leftover.get(bit / 8 + 1).copied().unwrap_or(0);
        let code = (u16::from_le_bytes([low, high]) >> (bit % 8)) as usize & ((1 << self.bits) - 1);
        i16::from_le_bytes([self.levels[code * 2], self.levels[code * 2 + 1]]) as f32
            * LEFTOVER_STEP
    }

    fn mark(&self, i: usize) -> Option<u32> {
        (i * 4 + 4 <= self.marks.len()).then(|| word(self.marks, i * 4))
    }

    // the glottal pulse nearest a place in the leftover stream, with how far the pulses either side of it are (zero where there is none).
    pub fn pulse_near(&self, at: u32) -> Option<(u32, u32, u32)> {
        let (mut low, mut high) = (0, self.marks.len() / 4);
        while low < high {
            let mid = (low + high) / 2;
            if self.mark(mid)? < at {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let i = match (
            low.checked_sub(1).and_then(|i| self.mark(i)),
            self.mark(low),
        ) {
            (Some(before), Some(after)) if at - before <= after - at => low - 1,
            (_, Some(_)) => low,
            (Some(_), None) => low - 1,
            (None, None) => return None,
        };
        let here = self.mark(i)?;
        let before = i
            .checked_sub(1)
            .and_then(|j| self.mark(j))
            .map_or(0, |m| here - m);
        let after = self.mark(i + 1).map_or(0, |m| m - here);
        Some((here, before, after))
    }

    pub fn phonemes(&self) -> usize {
        self.names.len() / NAME
    }

    pub fn units(&self) -> usize {
        self.index.len() / ENTRY
    }

    pub fn name(&self, id: u8) -> &'a str {
        let raw = &self.names[id as usize * NAME..(id as usize + 1) * NAME];
        let len = raw.iter().position(|&b| b == 0).unwrap_or(NAME);
        core::str::from_utf8(&raw[..len]).unwrap_or("")
    }

    pub fn id(&self, name: &str) -> Option<u8> {
        (0..self.phonemes() as u8).find(|&id| self.name(id) == name)
    }

    // the name this voice says a phoneme with: its own, or the nearest it has (TTS, then TS, then T). three steps reach every kin, and E and EH point at each other.
    pub fn filed<'n>(&self, name: &'n str) -> Option<(&'n str, u8)> {
        let mut name = name;
        for _ in 0..3 {
            if let Some(id) = self.id(name) {
                return Some((name, id));
            }
            name = kin(name)?;
        }
        None
    }

    // a phoneme as this voice files it: the name itself, and for a stressed sound the same name with a 1 after it if the voice keeps the stressed ones apart. both come back, the particular one first, so a pair missing under one can be looked for under the other.
    pub fn ids(&self, name: &str, stressed: bool) -> Option<(u8, u8)> {
        let (name, plain) = self.filed(name)?;
        let marked = (0..self.phonemes() as u8).find(|&id| {
            let filed = self.name(id).as_bytes();
            stressed
                && filed.len() == name.len() + 1
                && filed.ends_with(b"1")
                && filed.starts_with(name.as_bytes())
        });
        Some((marked.unwrap_or(plain), plain))
    }

    // the way out of one phoneme and into the next, each given as `ids` gives it: the recording of exactly that pair if there is one, else of the pair with either or both taken plain, else the fallback halves.
    pub fn way(&self, a: (u8, u8), b: (u8, u8)) -> (Span, Span) {
        for (x, y) in [(a.0, b.0), (a.1, b.0), (a.0, b.1), (a.1, b.1)] {
            if self.has(x, y) {
                return self.pair(x, y);
            }
        }
        // the nearest sound that was recorded there, marked or plain, before anything made up from halves.
        let near = |(_, id): (u8, u8)| kin(self.name(id)).and_then(|n| self.ids(n, true));
        let (c, d) = (near(a).unwrap_or(a), near(b).unwrap_or(b));
        for (p, q) in [(a, d), (c, b), (c, d)] {
            for (x, y) in [(p.0, q.0), (p.1, q.0), (p.0, q.1), (p.1, q.1)] {
                if self.has(x, y) {
                    return self.pair(x, y);
                }
            }
        }
        self.pair(a.0, b.0)
    }

    fn half(&self, slot: usize) -> Span {
        let raw = &self.halves[slot * HALF..(slot + 1) * HALF];
        Span {
            at: word(raw, 0),
            len: raw[4] as u32,
        }
    }

    fn find(&self, a: u8, b: u8) -> Option<&'a [u8]> {
        let (mut low, mut high) = (0, self.units());
        while low < high {
            let mid = (low + high) / 2;
            let e = &self.index[mid * ENTRY..(mid + 1) * ENTRY];
            match (e[0], e[1]).cmp(&(a, b)) {
                core::cmp::Ordering::Less => low = mid + 1,
                core::cmp::Ordering::Greater => high = mid,
                core::cmp::Ordering::Equal => return Some(e),
            }
        }
        None
    }

    // whether the corpus said these two side by side, or the pair is made up from two halves.
    pub fn has(&self, a: u8, b: u8) -> bool {
        self.find(a, b).is_some()
    }

    // the way out of `a` and the way into `b`: one recorded diphone cut at its join, or each phoneme's fallback half.
    pub fn pair(&self, a: u8, b: u8) -> (Span, Span) {
        match self.find(a, b) {
            Some(e) => {
                let (at, join, len) = (word(e, 4), e[2] as u32, e[3] as u32);
                (
                    Span { at, len: join },
                    Span {
                        at: at + join,
                        len: len - join,
                    },
                )
            }
            None => (self.half(a as usize * 2), self.half(b as usize * 2 + 1)),
        }
    }

    pub fn frame(&self, index: u32) -> UnitFrame {
        let size = UnitFrame::size(self.order);
        match self
            .frames
            .get(index as usize * size..(index as usize + 1) * size)
        {
            Some(bytes) => UnitFrame::decode(bytes, self.order),
            None => UnitFrame::SILENT,
        }
    }

    // the builder's side of the format.
    pub fn pack(parts: &UnitParts) -> Vec<u8> {
        let UnitParts {
            rate,
            order,
            hop,
            emphasis,
            tract,
            names,
            halves,
            units,
            leftover_bits: bits,
            leftover_step: step,
        } = *parts;
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&(rate as u16).to_le_bytes());
        out.push(order as u8);
        out.push(names.len() as u8);
        out.push((emphasis * 255.0).round() as u8);
        let rich = units.iter().any(|u| !u.leftover.samples.is_empty());
        out.push(rich as u8);
        out.extend_from_slice(&((tract * 1000.0).round() as u16).to_le_bytes());
        out.extend_from_slice(&(units.len() as u32).to_le_bytes());
        out.extend_from_slice(&(hop as u16).to_le_bytes());
        out.extend_from_slice(&if rich {
            [bits as u8, step as u8]
        } else {
            [0; 2]
        });
        out.extend_from_slice(&[0; 8]); // how many frames and how many marks, written last
        for name in names {
            let mut raw = [0u8; NAME];
            raw[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&raw);
        }
        let mut sorted: Vec<&Unit> = units.iter().collect();
        sorted.sort_by_key(|u| u.pair);
        let mut frames = Vec::new();
        let mut leftover: Vec<f32> = Vec::new();
        let mut marks: Vec<u32> = Vec::new();
        let mut at = 0u32;
        let mut place = |set: &[UnitFrame], left: &Leftover, frames: &mut Vec<u8>| {
            let start = at;
            for frame in set {
                frame.encode(order, frames);
            }
            if rich {
                let base = start as usize * hop;
                // a sample kept for every `step` stands for all of them, so it is held that much larger.
                leftover.extend(
                    (0..set.len() * hop)
                        .step_by(step)
                        .map(|i| left.samples.get(i).copied().unwrap_or(0.0) * step as f32),
                );
                marks.extend(
                    left.marks
                        .iter()
                        .filter(|&&m| (m as usize) < set.len() * hop)
                        .map(|&m| (base + m as usize) as u32),
                );
            }
            at += set.len() as u32;
            start
        };
        for half in halves {
            for (set, left) in [
                (&half.exit, &half.exit_leftover),
                (&half.entry, &half.entry_leftover),
            ] {
                let start = place(set, left, &mut frames);
                out.extend_from_slice(&start.to_le_bytes());
                out.extend_from_slice(&[set.len() as u8, 0]);
            }
        }
        for unit in sorted {
            let start = place(&unit.frames, &unit.leftover, &mut frames);
            out.extend_from_slice(&[unit.pair.0, unit.pair.1, unit.join, unit.frames.len() as u8]);
            out.extend_from_slice(&start.to_le_bytes());
        }
        out[20..24].copy_from_slice(&at.to_le_bytes());
        out[24..28].copy_from_slice(&(marks.len() as u32).to_le_bytes());
        out.extend_from_slice(&frames);
        if rich {
            let levels = settle(&leftover, 1 << bits);
            for level in &levels {
                out.extend_from_slice(&level.to_le_bytes());
            }
            let mut packed = vec![0u8; (leftover.len() * bits).div_ceil(8)];
            for (i, &x) in leftover.iter().enumerate() {
                let code = (nearest(&levels, x) as u16) << (i * bits % 8);
                packed[i * bits / 8] |= code as u8;
                if code > 255 {
                    packed[i * bits / 8 + 1] |= (code >> 8) as u8;
                }
            }
            out.extend_from_slice(&packed);
        }
        for mark in marks {
            out.extend_from_slice(&mark.to_le_bytes());
        }
        out
    }
}

// which of the rising levels a sample is rounded to.
fn nearest(levels: &[i16], x: f32) -> usize {
    let worth = |i: usize| levels[i] as f32 * LEFTOVER_STEP;
    let above = levels.partition_point(|&l| (l as f32 * LEFTOVER_STEP) < x);
    match above {
        0 => 0,
        n if n == levels.len() => n - 1,
        n if x - worth(n - 1) <= worth(n) - x => n - 1,
        n => n,
    }
}

// the `count` levels that leftover samples are best rounded to: each ends at the mean of the samples nearest it, starting from an even share of them apiece.
fn settle(samples: &[f32], count: usize) -> Vec<i16> {
    let mut sorted = samples.to_vec();
    sorted.sort_unstable_by(f32::total_cmp);
    if sorted.is_empty() {
        return vec![0; count];
    }
    let mut levels: Vec<f32> = (0..count)
        .map(|i| sorted[(2 * i + 1) * sorted.len() / (2 * count)])
        .collect();
    for _ in 0..SETTLING {
        let mut from = 0;
        for i in 0..count {
            let to = match levels.get(i + 1) {
                Some(next) => {
                    let edge = (levels[i] + next) / 2.0;
                    from + sorted[from..].partition_point(|&x| x < edge)
                }
                None => sorted.len(),
            };
            if to > from {
                levels[i] = sorted[from..to].iter().sum::<f32>() / (to - from) as f32;
            }
            from = to;
        }
    }
    let mut out: Vec<i16> = levels
        .iter()
        .map(|l| (l / LEFTOVER_STEP).round().clamp(-32767.0, 32767.0) as i16)
        .collect();
    out.sort_unstable();
    out
}
