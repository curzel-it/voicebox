// a voice is a row of numbers describing a body; nothing downstream branches on who is speaking.

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub label: String,
    pub f0: f32,
    pub tract: f32,    // scales every formant - vocal tract length, not pitch
    pub range: f32,    // how far the pitch travels over a sentence
    pub jitter: f32,   // cycle-to-cycle pitch wobble; without it a voice is dead
    pub shimmer: f32,  // cycle-to-cycle amplitude wobble
    pub breath: f32,   // aspiration mixed under the voicing
    pub oq: f32,       // glottal open quotient: low is pressed and buzzy, high is soft and breathy
    pub bw_scale: f32, // formant bandwidths: narrow rings, wide is damped
    pub rate: f32,
    pub word_gap: f32, // ms of silence between words; a gap too short to hear as a pause is heard as a click
    pub tilt: f32,     // how fast the spectrum rolls off up top
    pub burst: f32, // ships at 0 on every voice: every release this synth has made was heard as a click
    pub quantize: f32, // snap pitch to a grid of this many semitones
}

pub const VOICE_NAMES: [&str; 3] = ["man", "woman", "ai"];

impl Voice {
    // the reference: the Peterson-Barney formants in phonemes.rs are his, so tract is 1.
    pub fn man() -> Self {
        Voice {
            label: "MAN".into(),
            f0: 108.0,
            tract: 1.0,
            range: 1.0,
            jitter: 0.018,
            shimmer: 0.05,
            breath: 0.03,
            oq: 0.55,
            bw_scale: 1.0,
            rate: 0.82,
            word_gap: 0.0,
            tilt: 0.35,
            burst: 0.0,
            quantize: 0.0,
        }
    }

    // shorter tract, and a wider open quotient, which is the most reliable difference after the formant scale.
    pub fn woman() -> Self {
        Voice {
            label: "WOMAN".into(),
            f0: 196.0,
            tract: 1.17,
            range: 1.2,
            jitter: 0.015,
            shimmer: 0.04,
            breath: 0.075,
            oq: 0.66,
            bw_scale: 1.08,
            rate: 0.84,
            tilt: 0.45,
            ..Self::man()
        }
    }

    // the machine: everything a throat does badly done perfectly, which is the tell.
    pub fn ai() -> Self {
        Voice {
            label: "AI".into(),
            f0: 132.0,
            tract: 1.05,
            range: 0.35,
            jitter: 0.0,
            shimmer: 0.0,
            breath: 0.0,
            oq: 0.48,
            bw_scale: 0.58,
            rate: 0.79,
            word_gap: 60.0,
            tilt: 0.1,
            quantize: 2.0,
            ..Self::man()
        }
    }

    // an unknown name is the reference voice, so a typo still speaks.
    pub fn named(name: &str) -> Self {
        match name {
            "woman" => Self::woman(),
            "ai" => Self::ai(),
            _ => Self::man(),
        }
    }

    // one knob by its field name, for command lines and config files. false if there is no such knob or the value does not parse.
    pub fn set(&mut self, key: &str, value: &str) -> bool {
        let Ok(x) = value.parse::<f32>() else {
            return false;
        };
        let slot = match key {
            "f0" => &mut self.f0,
            "tract" => &mut self.tract,
            "range" => &mut self.range,
            "jitter" => &mut self.jitter,
            "shimmer" => &mut self.shimmer,
            "breath" => &mut self.breath,
            "oq" => &mut self.oq,
            "bw_scale" => &mut self.bw_scale,
            "rate" => &mut self.rate,
            "word_gap" => &mut self.word_gap,
            "tilt" => &mut self.tilt,
            "burst" => &mut self.burst,
            "quantize" => &mut self.quantize,
            _ => return false,
        };
        *slot = x;
        true
    }
}

impl Default for Voice {
    fn default() -> Self {
        Self::man()
    }
}
