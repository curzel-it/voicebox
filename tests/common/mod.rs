// shared measuring tools, so every check that looks at audio looks at it the same way.
#![allow(dead_code)]

use std::f64::consts::PI;

// goertzel: the magnitude at one frequency, without an FFT and without a dependency.
pub fn magnitude_at(buf: &[f32], from: usize, to: usize, freq: f64, sample_rate: f64) -> f64 {
    let n = (to - from) as f64;
    let c = 2.0 * (2.0 * PI * freq / sample_rate).cos();
    let (mut s1, mut s2) = (0.0f64, 0.0f64);
    for &x in &buf[from..to] {
        let s0 = x as f64 + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / n
}

// the strongest thing NEAR a frequency, not the value at it: a formant only has harmonics to sit on every f0 Hz, so measuring exactly at it measures where the harmonics landed.
pub fn peak_near(
    buf: &[f32],
    from: usize,
    to: usize,
    freq: f64,
    sample_rate: f64,
    spread: f64,
) -> f64 {
    let mut best = 0.0f64;
    let (lo, hi) = (freq * (1.0 - spread), freq * (1.0 + spread));
    let step = (freq * 0.006).max(8.0);
    let mut f = lo;
    while f <= hi {
        best = best.max(magnitude_at(buf, from, to, f, sample_rate));
        f += step;
    }
    best
}

// is there a resonance here, or only the spectral slope every voice has? peak against peak, so the answer does not depend on how loud the sample is.
pub fn prominence(buf: &[f32], from: usize, to: usize, freq: f64, sample_rate: f64) -> f64 {
    let at = peak_near(buf, from, to, freq, sample_rate, 0.075);
    let (mut side, mut n) = (0.0f64, 0);
    for delta in [-600.0, -500.0, 500.0, 600.0] {
        let f = freq + delta;
        if !(200.0..=5200.0).contains(&f) {
            continue;
        }
        side += peak_near(buf, from, to, f, sample_rate, 0.04);
        n += 1;
    }
    if n == 0 {
        0.0
    } else {
        at / (side / n as f64 + 1e-12)
    }
}

// how like a buzzer is it: correlate against itself one period later, 1.0 being every cycle identical.
pub fn periodicity(buf: &[f32], lag: usize) -> f64 {
    let from = (buf.len() as f64 * 0.4) as usize;
    let to = (buf.len() as f64 * 0.8) as usize - lag;
    let (mut num, mut a, mut b) = (0.0f64, 0.0f64, 0.0f64);
    for i in from..to {
        let (x, y) = (buf[i] as f64, buf[i + lag] as f64);
        num += x * y;
        a += x * x;
        b += y * y;
    }
    num / (a * b + 1e-18).sqrt()
}

// what pitch it actually came out at, off the samples rather than off the plan. the shortest lag within a whisker of the best is taken, because the strongest correlation is often at twice the period.
pub fn fundamental(buf: &[f32], from: usize, to: usize, sample_rate: f64, lo: f64, hi: f64) -> f64 {
    let min_lag = (sample_rate / hi).floor() as usize;
    let max_lag = (sample_rate / lo).ceil() as usize;
    let mut scores = Vec::new();
    let mut best = 0.0f64;
    for lag in min_lag..=max_lag {
        let (mut num, mut a, mut b) = (0.0f64, 0.0f64, 0.0f64);
        let mut i = from;
        while i + lag < to {
            let (x, y) = (buf[i] as f64, buf[i + lag] as f64);
            num += x * y;
            a += x * x;
            b += y * y;
            i += 1;
        }
        let r = num / (a * b + 1e-18).sqrt();
        scores.push(r);
        best = best.max(r);
    }
    scores
        .iter()
        .position(|&r| r >= best * 0.92)
        .map_or(0.0, |i| sample_rate / (min_lag + i) as f64)
}

pub fn rms(buf: &[f32], from: usize, to: usize) -> f64 {
    let sum: f64 = buf[from..to].iter().map(|&x| (x as f64).powi(2)).sum();
    (sum / (to - from).max(1) as f64).sqrt()
}

pub fn rms_all(buf: &[f32]) -> f64 {
    rms(buf, 0, buf.len())
}

pub fn peak(buf: &[f32]) -> f64 {
    buf.iter().fold(0.0f64, |p, &x| p.max((x as f64).abs()))
}

pub fn db(x: f64) -> f64 {
    20.0 * x.max(1e-12).log10()
}
