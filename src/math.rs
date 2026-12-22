// half-way goes up, not away from zero: the quantized pitch grid depends on which way -2.5 lands.
pub fn round_half_up(x: f32) -> f32 {
    (x + 0.5).floor()
}

pub fn semitones(n: f32) -> f32 {
    (n / 12.0).exp2()
}
