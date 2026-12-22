// what the unit tools share: reading a recording and measuring a tract from it. double precision is fine here - this runs on a desk, never on the device.

use std::f64::consts::PI;
use voicebox::{UnitFrame, MAX_ORDER};

pub const RATE: u32 = 22_050;
pub const HOP: usize = 256;
pub const ORDER: usize = 20;
// a whole number of 255ths, because a voice file stores it in a byte.
pub const EMPHASIS: f64 = 230.0 / 255.0;

// samples either side of a frame's centre that the analysis looks at.
const HALF_WINDOW: usize = 320;

// 16-bit mono PCM, which is what LJSpeech is.
pub fn read_wav(path: &str) -> (Vec<f64>, u32) {
    let bytes = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let rate = u32::from_le_bytes(bytes[24..28].try_into().unwrap());
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32::from_le_bytes(bytes[at + 4..at + 8].try_into().unwrap()) as usize;
        if &bytes[at..at + 4] == b"data" {
            let end = (at + 8 + size).min(bytes.len());
            let samples = bytes[at + 8..end]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&b| i16::from_le_bytes(b) as f64 / 32768.0)
                .collect();
            return (samples, rate);
        }
        at += 8 + size + (size & 1);
    }
    panic!("{path}: no data chunk");
}

// one frame per HOP samples, frame i centred on sample i*HOP: the grid the alignment was made on.
pub fn analyse(x: &[f64], frames: usize) -> Vec<UnitFrame> {
    let emphasised: Vec<f64> = (0..x.len())
        .map(|i| x[i] - if i > 0 { EMPHASIS * x[i - 1] } else { 0.0 })
        .collect();
    let window: Vec<f64> = (0..2 * HALF_WINDOW)
        .map(|n| 0.54 - 0.46 * (2.0 * PI * n as f64 / (2 * HALF_WINDOW - 1) as f64).cos())
        .collect();
    let window_power: f64 = window.iter().map(|w| w * w).sum();

    (0..frames)
        .map(|f| {
            let centre = (f * HOP) as isize;
            let seen: Vec<f64> = (0..2 * HALF_WINDOW)
                .map(|n| {
                    let at = centre + n as isize - HALF_WINDOW as isize;
                    if at >= 0 && (at as usize) < emphasised.len() {
                        emphasised[at as usize] * window[n]
                    } else {
                        0.0
                    }
                })
                .collect();
            let mut r = [0.0f64; ORDER + 1];
            for (lag, slot) in r.iter_mut().enumerate() {
                *slot = (lag..seen.len()).map(|n| seen[n] * seen[n - lag]).sum();
            }
            let mut frame = UnitFrame::SILENT;
            if r[0] < 1e-9 {
                return frame;
            }
            let power = r[0] / window_power;
            // a touch of white noise and a lag window keep a sharp formant from pinning a coefficient at one.
            r[0] *= 1.0001;
            for (lag, slot) in r.iter_mut().enumerate() {
                let w = 2.0 * PI * 40.0 / RATE as f64 * lag as f64;
                *slot *= (-0.5 * w * w).exp();
            }
            let (k, _) = levinson(&r);
            for (slot, k) in frame.k.iter_mut().zip(k) {
                *slot = k as f32;
            }
            // white noise through this lattice comes out louder by one over the product below, so this is the excitation that gives the frame back its own power whatever the coefficients were fitted to.
            let leftover: f64 = k[..ORDER].iter().map(|k| 1.0 - k * k).product();
            frame.gain = (power * leftover).sqrt() as f32;
            frame
        })
        .collect()
}

// how far up each voiced frame is still harmonics rather than breath, as a fraction of the band, zero where unvoiced. a harmonic counts while it stands clear of the valleys either side of it; the reach is where two in a row stop doing so. `pitch` is Hz per frame.
pub fn voiced_reach(x: &[f64], pitch: &[f32]) -> Vec<f32> {
    const N: usize = 2048;
    // a peak this many times its valleys in power is a harmonic; less is noise that happens to be there.
    const CLEAR: f64 = 4.0;
    let nyquist = RATE as f64 / 2.0;
    let raw: Vec<f32> = pitch
        .iter()
        .enumerate()
        .map(|(f, &hz)| {
            if hz <= 0.0 {
                return 0.0;
            }
            let (hz, centre) = (hz as f64, (f * HOP) as isize);
            // four periods under a hann window put the valley between two harmonics on the window's first null.
            let half = ((2.0 * RATE as f64 / hz) as isize).min((N / 2) as isize - 1);
            let mut re = vec![0.0f64; N];
            let mut im = vec![0.0f64; N];
            for n in -half..half {
                let at = centre + n;
                if at >= 0 && (at as usize) < x.len() {
                    let w = 0.5 + 0.5 * (PI * n as f64 / half as f64).cos();
                    re[(n + half) as usize] = x[at as usize] * w;
                }
            }
            fft(&mut re, &mut im);
            let power = |at: f64| -> f64 {
                let b = ((at / RATE as f64 * N as f64).round() as usize).min(N / 2);
                re[b] * re[b] + im[b] * im[b]
            };
            let clear = |h: f64| -> bool {
                let peak = [-0.1, 0.0, 0.1]
                    .iter()
                    .map(|d| power((h + d) * hz))
                    .fold(0.0, f64::max);
                peak > CLEAR * 0.5 * (power((h - 0.5) * hz) + power((h + 0.5) * hz))
            };
            let mut top = 1.0;
            let mut h = 1.0;
            while (h + 1.5) * hz < nyquist {
                if clear(h) {
                    top = h;
                } else if !clear(h + 1.0) {
                    break;
                }
                h += 1.0;
            }
            (((top + 0.5) * hz).max(800.0) / nyquist).min(1.0) as f32
        })
        .collect();
    // one frame's reading is noisy; the middle of five voiced neighbours is not.
    (0..raw.len())
        .map(|f| {
            if raw[f] == 0.0 {
                return 0.0;
            }
            let mut near: Vec<f32> = (f.saturating_sub(2)..(f + 3).min(raw.len()))
                .map(|i| raw[i])
                .filter(|&r| r > 0.0)
                .collect();
            near.sort_unstable_by(f32::total_cmp);
            near[near.len() / 2]
        })
        .collect()
}

// what is left of a recording once each frame's tract and loudness are taken out of it, sample by sample: the lattice in unit_synth.rs run backwards, gliding between frames exactly as it does, so that driving it with this gives the recording back.
pub fn residual(x: &[f64], frames: &[UnitFrame]) -> Vec<f32> {
    let mut out = vec![0.0f32; (frames.len().saturating_sub(1)) * HOP];
    let mut back = [0.0f64; MAX_ORDER + 1];
    for (f, block) in out.chunks_mut(HOP).enumerate() {
        let (a, b) = (&frames[f], &frames[f + 1]);
        for (n, slot) in block.iter_mut().enumerate() {
            let u = n as f64 / HOP as f64;
            let at = f * HOP + n;
            let heard = match (x.get(at), at.checked_sub(1).and_then(|p| x.get(p))) {
                (Some(now), before) => now - EMPHASIS * before.copied().unwrap_or(0.0),
                _ => 0.0,
            };
            let mut forward = heard;
            let was = back;
            for i in 0..ORDER {
                let k = a.k[i] as f64 + (b.k[i] as f64 - a.k[i] as f64) * u;
                back[i + 1] = was[i] + k * forward;
                forward += k * was[i];
            }
            back[0] = heard;
            let gain = a.gain as f64 + (b.gain as f64 - a.gain as f64) * u;
            *slot = if gain > 1e-6 {
                (forward / gain) as f32
            } else {
                0.0
            };
        }
    }
    out
}

// where each glottal pulse of a voiced stretch falls in a residual: its strongest sample, then a period at a time each way, each landing on the strongest sample near where the period says it should be. `pitch` is Hz per frame.
pub fn pitch_marks(residual: &[f32], pitch: &[f32]) -> Vec<usize> {
    let period_at = |sample: usize| -> Option<f64> {
        let hz = *pitch.get((sample + HOP / 2) / HOP)?;
        (hz > 0.0).then(|| RATE as f64 / hz as f64)
    };
    let strongest = |from: usize, to: usize| -> Option<usize> {
        (from..to.min(residual.len()))
            .max_by(|&a, &b| residual[a].abs().total_cmp(&residual[b].abs()))
    };
    let mut marks = Vec::new();
    let mut f = 0;
    while f < pitch.len() {
        if pitch[f] <= 0.0 {
            f += 1;
            continue;
        }
        let first = f;
        while f < pitch.len() && pitch[f] > 0.0 {
            f += 1;
        }
        let (from, to) = (first * HOP, (f * HOP).min(residual.len()));
        if to <= from {
            continue;
        }
        // start from the strongest pulse in the first few frames of the stretch and walk forward.
        let Some(mut at) = strongest(from, (from + 3 * HOP).min(to)) else {
            continue;
        };
        let start = at;
        let mut run = vec![at];
        while let Some(period) = period_at(at) {
            let (low, high) = (
                at + (0.8 * period) as usize,
                at + (1.2 * period) as usize + 1,
            );
            if high >= to {
                break;
            }
            at = strongest(low, high).unwrap_or(at + period as usize);
            run.push(at);
        }
        at = start;
        while let Some(period) = period_at(at) {
            let Some(high) = at.checked_sub((0.8 * period) as usize) else {
                break;
            };
            let low = at.saturating_sub((1.2 * period) as usize);
            if low < from || high <= low {
                break;
            }
            at = strongest(low, high + 1).unwrap_or(low);
            run.push(at);
        }
        run.sort_unstable();
        marks.extend(run);
    }
    marks
}

// an excitation made of the residual's own pitch cycles, laid down at the pitch asked for: at each pulse the cycle nearest in time is taken whole, under a window two periods wide, and overlapped with its neighbours. unvoiced stretches are plain noise at unit level. `pitch` is what was recorded and `wanted` what is to be sung, both Hz per frame.
pub fn cycles(
    residual: &[f32],
    marks: &[usize],
    wanted: &[f32],
    seed: u32,
    on_the_marks: bool,
) -> Vec<f32> {
    let mut out = vec![0.0f32; residual.len()];
    let mut state = seed.max(1);
    let mut noise = || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state as f64 / 4_294_967_296.0 * 2.0 - 1.0) as f32 * 1.732
    };
    let hz_at = |sample: f64| -> f32 {
        let at = sample / HOP as f64;
        let (a, b) = (at as usize, at as usize + 1);
        let (from, to) = (
            wanted.get(a).copied().unwrap_or(0.0),
            wanted.get(b).copied().unwrap_or(0.0),
        );
        if from <= 0.0 || to <= 0.0 {
            return from.min(to).max(0.0).min(from.max(to));
        }
        from + (to - from) * (at - a as f64) as f32
    };
    for (n, slot) in out.iter_mut().enumerate() {
        if hz_at(n as f64) <= 0.0 {
            *slot = noise();
        }
    }
    let mut t = 0.0f64;
    while (t as usize) < out.len() {
        let hz = hz_at(t);
        if hz <= 0.0 {
            t += 32.0;
            continue;
        }
        let period = RATE as f64 / hz as f64;
        let near = marks.partition_point(|&m| (m as f64) < t);
        let mark = [near.checked_sub(1), Some(near)]
            .into_iter()
            .flatten()
            .filter_map(|i| marks.get(i).copied())
            .min_by(|&a, &b| (a as f64 - t).abs().total_cmp(&(b as f64 - t).abs()));
        if let Some(mark) = mark.filter(|&m| (m as f64 - t).abs() < 3.0 * period) {
            // each side of the window reaches as far as the cycle's own neighbour on that side, or as far as the next pulse being laid down if that is nearer: neighbours then overlap into exactly one.
            let i = marks.partition_point(|&m| m < mark);
            let gap = |other: Option<&usize>| -> f64 {
                other
                    .map(|&o| (o as f64 - mark as f64).abs())
                    .filter(|&g| g < 1.6 * period)
                    .unwrap_or(period)
                    .min(period * if on_the_marks { 2.0 } else { 1.0 })
            };
            let (left, right) = (
                gap(i.checked_sub(1).and_then(|p| marks.get(p))),
                gap(marks.get(i + 1)),
            );
            for d in -(left as isize)..=right as isize {
                let (from, to) = (mark as isize + d, t as isize + d);
                if from < 0 || to < 0 || from as usize >= residual.len() || to as usize >= out.len()
                {
                    continue;
                }
                let reach = if d < 0 { left } else { right };
                let window = 0.5 + 0.5 * (PI * d as f64 / reach).cos();
                out[to as usize] += residual[from as usize] * window as f32;
            }
        }
        // a check on the machinery: with every pulse put back exactly where it was, the cycles must add up to the residual they were cut from.
        t = match marks.get(near + usize::from(marks.get(near) == Some(&(t as usize)))) {
            Some(&next) if on_the_marks && (next as f64 - t) < 1.6 * period => next as f64,
            _ => t + period,
        };
    }
    out
}

// reflection coefficients in the sign the lattice in unit_synth.rs wants, and the energy the predictor leaves behind.
fn levinson(r: &[f64; ORDER + 1]) -> ([f64; MAX_ORDER], f64) {
    let mut a = [0.0f64; ORDER + 1];
    let mut k = [0.0f64; MAX_ORDER];
    let mut error = r[0];
    a[0] = 1.0;
    for i in 1..=ORDER {
        let mut acc = r[i];
        for j in 1..i {
            acc += a[j] * r[i - j];
        }
        let reflection = -acc / error;
        let previous = a;
        for j in 1..i {
            a[j] = previous[j] + reflection * previous[i - j];
        }
        a[i] = reflection;
        k[i - 1] = reflection;
        error *= 1.0 - reflection * reflection;
    }
    (k, error)
}

pub struct Clip {
    pub id: String,
    pub phones: Vec<(String, u8, bool, usize)>, // name, stress class, starts a word, frames
    pub f0: Vec<f32>,                           // Hz per frame, 0 unvoiced
}

// one clip per line: id | name:stress:word:frames ... | f0 per frame.
pub fn read_alignment(path: &str) -> Vec<Clip> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    text.lines()
        .map(|line| {
            let mut parts = line.split('|');
            let id = parts.next().unwrap().to_string();
            let phones = parts
                .next()
                .unwrap()
                .split(' ')
                .map(|token| {
                    let mut f = token.rsplitn(4, ':');
                    let frames = f.next().unwrap().parse().unwrap();
                    let word = f.next().unwrap() == "1";
                    let stress = f.next().unwrap().parse().unwrap();
                    (f.next().unwrap().to_string(), stress, word, frames)
                })
                .collect();
            let f0 = parts
                .next()
                .unwrap()
                .split(' ')
                .map(|v| v.parse().unwrap())
                .collect();
            Clip { id, phones, f0 }
        })
        .collect()
}

// log power in bands a third of an octave wide, for telling how far a copy is from its original.
pub fn band_levels(x: &[f32], centre: usize) -> Vec<f64> {
    const N: usize = 1024;
    let mut re = vec![0.0f64; N];
    let mut im = vec![0.0f64; N];
    for (n, slot) in re.iter_mut().enumerate() {
        let at = centre as isize + n as isize - (N / 2) as isize;
        if at >= 0 && (at as usize) < x.len() {
            let w = 0.5 - 0.5 * (2.0 * PI * n as f64 / N as f64).cos();
            *slot = x[at as usize] as f64 * w;
        }
    }
    fft(&mut re, &mut im);
    let hz_per_bin = RATE as f64 / N as f64;
    let mut bands = Vec::new();
    let mut low = 100.0f64;
    while low * 1.26 < RATE as f64 / 2.0 {
        let high = low * 1.26;
        let (from, to) = (
            (low / hz_per_bin) as usize,
            (high / hz_per_bin).ceil() as usize,
        );
        let power: f64 = (from..to.max(from + 1))
            .map(|b| re[b] * re[b] + im[b] * im[b])
            .sum::<f64>()
            / (to.max(from + 1) - from) as f64;
        bands.push(10.0 * (power + 1e-12).log10());
        low = high;
    }
    bands
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let angle = -2.0 * PI / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, s) = ((angle * k as f64).cos(), (angle * k as f64).sin());
                let (a, b) = (start + k, start + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

// a signal with everything above a quarter of the sample rate taken out, so that every other sample of it says all there is.
pub fn lower_half(x: &[f32]) -> Vec<f32> {
    const TAPS: i64 = 63;
    let h: Vec<f64> = (0..TAPS)
        .map(|i| {
            let t = (i - TAPS / 2) as f64;
            let sinc = if t == 0.0 {
                0.5
            } else {
                (std::f64::consts::PI * t * 0.5).sin() / (std::f64::consts::PI * t)
            };
            sinc * (0.54 + 0.46 * (std::f64::consts::PI * t / (TAPS / 2) as f64).cos())
        })
        .collect();
    (0..x.len() as i64)
        .map(|n| {
            (0..TAPS)
                .filter_map(|i| {
                    let at = usize::try_from(n + TAPS / 2 - i).ok()?;
                    Some(h[i as usize] * *x.get(at)? as f64)
                })
                .sum::<f64>() as f32
        })
        .collect()
}
