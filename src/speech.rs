// the whole pipeline, text to samples, and a pure function of its arguments: the same text, voice and seed give the same samples.

use std::collections::HashMap;

use crate::dictionary::Dictionary;
use crate::prosody::{plan_timed, plan_utterance, Plan};
use crate::segment::Segment;
use crate::synth::{render_utterance, DEFAULT_SEED};
use crate::text::{text_to_segments_with, Lang};
use crate::unit_synth::{render_unit_plan, unit_lengths};
use crate::unit_voice::UnitVoice;
use crate::voices::Voice;

pub const DEFAULT_SAMPLE_RATE: u32 = 44_100;

#[derive(Clone, Debug)]
pub struct Options<'a> {
    pub voice: Voice,
    pub lang: Lang,
    // a host's own pronunciations, keyed by word (any case), in ARPABET: "K ER1 N AH0 L"
    pub lexicon: HashMap<String, String>,
    // english words the letter rules get wrong, asked after the lexicon; the bytes are the host's to keep.
    pub dictionary: Option<Dictionary<'a>>,
    // recorded units to speak with instead of the formant tract; `voice` still sets the pitch, the pace and the size of the mouth.
    pub units: Option<UnitVoice<'a>>,
    pub sample_rate: u32,
    pub seed: u32,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            voice: Voice::man(),
            lang: Lang::En,
            lexicon: HashMap::new(),
            dictionary: None,
            units: None,
            sample_rate: DEFAULT_SAMPLE_RATE,
            seed: DEFAULT_SEED,
        }
    }
}

impl Options<'_> {
    pub fn voice(voice: Voice) -> Self {
        Options {
            voice,
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug)]
pub struct Speech {
    pub samples: Vec<f32>,
    pub sample_rate: u32,
    // seconds the words last; the buffer runs a little longer, so the last resonance can ring out.
    pub duration: f32,
    pub segments: Vec<Segment>,
    // plan.atoms is the timed segment list a mouth animation reads for visemes.
    pub plan: Plan,
}

// everything above the samples, which is also everything that decides how long a line is: a render and a bare duration ask one question of one plan. a unit voice times the plan by how long its recordings ran rather than by the phoneme table.
fn plan_for(text: &str, opts: &Options) -> (Plan, Vec<Segment>) {
    let segments = text_to_segments_with(text, opts.lang, &opts.lexicon, opts.dictionary.as_ref());
    let plan = match &opts.units {
        Some(units) => {
            let lengths = unit_lengths(&segments, &opts.voice, units);
            plan_timed(&segments, &opts.voice, Some(&lengths))
        }
        None => plan_utterance(&segments, &opts.voice),
    };
    (plan, segments)
}

// how long saying it takes, in seconds, without synthesizing a sample.
pub fn speech_duration(text: &str, opts: &Options) -> f32 {
    plan_for(text, opts).0.duration / 1000.0
}

// text to samples.
pub fn render_speech(text: &str, opts: &Options) -> Speech {
    let (plan, segments) = plan_for(text, opts);
    let rate = if opts.sample_rate > 0 {
        opts.sample_rate
    } else {
        DEFAULT_SAMPLE_RATE
    };
    let samples = match &opts.units {
        Some(units) => render_unit_plan(&plan, &opts.voice, units, rate, opts.seed),
        None => render_utterance(&plan, &opts.voice, rate, opts.seed),
    };
    Speech {
        samples,
        sample_rate: rate,
        duration: plan.duration / 1000.0,
        segments,
        plan,
    }
}
