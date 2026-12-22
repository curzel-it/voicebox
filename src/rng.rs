// xorshift32 with an arithmetic middle shift, seeded so a render is reproducible on any machine.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(if seed == 0 { 0x9e37_79b9 } else { seed })
    }

    pub fn next(&mut self) -> f32 {
        let s1 = self.0 ^ (self.0 << 13);
        let s2 = (s1 as i32) ^ ((s1 as i32) >> 17);
        self.0 = (s2 ^ (s2 << 5)) as u32;
        (self.0 as f64 / 4_294_967_296.0) as f32
    }

    pub fn bipolar(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}
