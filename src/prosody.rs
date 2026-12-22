// timing and tune, and nothing that makes noise. segments (text.rs) become atoms: short stretches of one steady thing laid end to end on a millisecond timeline. a vowel is one atom, a P is three. synth.rs sweeps the formant targets between atom centres, and that sweep is coarticulation.

use crate::math::semitones;
use crate::phonemes::{phoneme, Formants, Kind, Phoneme};
use crate::segment::Segment;
use crate::stress::{NUCLEAR, STRESSED};
use crate::voices::Voice;

// How much of a burst goes into the tract rather than out of the mouth. See synth.rs.
pub const BURST_BACK: f32 = 0.9;

// ms; below roughly this a gap is shorter than a couple of glottal periods and the ear reports a transient rather than a pause.
pub const MIN_AUDIBLE_GAP: f32 = 45.0;

// english marks stress with duration at least as much as with pitch.
fn stress_stretch(stress: u8) -> f32 {
    match stress {
        STRESSED => 1.18,
        NUCLEAR => 1.34,
        _ => 1.0,
    }
}

// the line a phrase's pitch drifts along, as (how far through the phrase, semitones about the voice's own pitch): it starts high, comes down quickly, and then keeps sinking slowly. measured from a reader, not chosen; an even slide down is what it used to be, and it read as a list.
const DRIFT: [(f32, f32); 5] = [
    (0.0, 1.75),
    (0.17, 1.75),
    (0.35, -0.3),
    (0.5, -0.75),
    (1.0, -1.2),
];

// ms an accent takes to climb onto its syllable, and to come back down off it.
const ACCENT_ON: f32 = 110.0;
const ACCENT_OFF: f32 = 140.0;

// semitones an accent lifts off the line, times the voice's range: measured on the teacher's reading, where a phrase's first accent is its highest and the nucleus comes second.
const FIRST_LIFT: f32 = 3.6;
const LIFT: f32 = 2.35;
const NUCLEUS_LIFT: f32 = 2.7;

// ms a statement takes to fall from its nucleus to where the punctuation sends it.
const FALL_MS: f32 = 200.0;

fn drift(u: f32) -> f32 {
    let u = u.clamp(0.0, 1.0);
    let i = DRIFT.iter().rposition(|&(at, _)| at <= u).unwrap_or(0);
    let (a, b) = (DRIFT[i], DRIFT[(i + 1).min(DRIFT.len() - 1)]);
    if b.0 <= a.0 {
        return a.1;
    }
    a.1 + (b.1 - a.1) * (u - a.0) / (b.0 - a.0)
}

// where a sound sits in its phrase, for the one thing that depends on it: a phrase slows down as it ends.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Inside,
    LastVowel,
    AfterLastVowel,
}

fn places(segments: &[Segment]) -> Vec<Place> {
    let mut out = vec![Place::Inside; segments.len()];
    let mut from = 0;
    for end in 0..=segments.len() {
        if end < segments.len() && !matches!(segments[end], Segment::Pause { .. }) {
            continue;
        }
        let vowel = |i: &usize| {
            sounding(&segments[*i]).is_some_and(|p| matches!(p.kind, Kind::Vowel | Kind::Diphthong))
        };
        if let Some(last) = (from..end).rev().find(vowel) {
            out[last] = Place::LastVowel;
            out[last + 1..end].fill(Place::AfterLastVowel);
        }
        from = end + 1;
    }
    out
}

// how long a sound runs as a multiple of the unit that says it, by what it is and where: measured over the reading the unit voice was cut from, not chosen. a stressed vowel is hardly longer than its unit, an unstressed one shorter, and the last syllable before a pause is where the time goes. the consonants after the last vowel measured 2.1, but that had the edge of the pause inside it; this is the half that is sound.
fn recorded_stretch(vowel: bool, stress: u8, place: Place) -> f32 {
    match (place, vowel, stress) {
        (Place::LastVowel, ..) => 1.42,
        (Place::AfterLastVowel, ..) => 1.5,
        (_, false, _) => 0.94,
        (_, true, NUCLEAR) => 0.91,
        (_, true, STRESSED) => 0.97,
        (_, true, _) => 0.84,
    }
}

// where the pitch arrives at a pause, as a multiple of the local baseline.
fn cadence(c: &str) -> f32 {
    match c {
        "." => 0.80,
        "!" => 0.66,
        "?" => 1.46,
        "," => 1.09,
        _ => 0.92,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomKind {
    Silence,
    Voice,
    Nasal,
    Aspirate,
    Fric,
    Burst,
}

// one steady thing on the timeline. ff/bf of zero mean "none", and synth.rs falls back to its own defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Atom {
    pub kind: AtomKind,
    pub f: Option<Formants>,
    pub av: f32,
    pub ah: f32,
    pub af: f32,
    pub ff: f32,
    pub bf: f32,
    pub back: Option<f32>,
    pub nz: f32,
    pub np: f32,
    pub start: f32,
    pub end: f32,
}

impl Atom {
    fn new(kind: AtomKind, f: Option<Formants>, av: f32, ah: f32, af: f32) -> Self {
        Atom {
            kind,
            f,
            av,
            ah,
            af,
            ff: 0.0,
            bf: 0.0,
            back: None,
            nz: 0.0,
            np: 0.0,
            start: 0.0,
            end: 0.0,
        }
    }

    fn silence() -> Self {
        Self::new(AtomKind::Silence, None, 0.0, 0.0, 0.0)
    }
}

// one per vowel, spanning both halves of a diphthong: what a host hangs a mouth or a highlighted word off.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Syllable {
    pub start: f32,
    pub end: f32,
    pub stress: u8,
    pub phrase: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchPoint {
    pub t: f32,
    pub hz: f32,
}

// one per phoneme and one per silence ("_"), end to end with no gaps: what a unit voice looks its sounds up by.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhoneSpan {
    pub name: &'static str,
    pub start: f32,
    pub end: f32,
    // whether the word's stress falls here: a unit voice may keep a stressed vowel apart from the same vowel unstressed.
    pub stressed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub atoms: Vec<Atom>,
    pub phones: Vec<PhoneSpan>,
    pub syllables: Vec<Syllable>,
    pub pitch: Vec<PitchPoint>,
    pub duration: f32, // ms
}

// the name a silence goes by on the phoneme timeline.
pub const SILENCE: &str = "_";

struct Accent {
    t: f32,
    stress: u8,
    emphatic: bool,
}

struct Break {
    t: f32,
    end: f32, // where the pause is over and the next phrase starts
    cadence: &'static str,
}

fn scale(f: Option<Formants>, tract: f32) -> Option<Formants> {
    f.map(|f| [f[0] * tract, f[1] * tract, f[2] * tract])
}

fn sounding(s: &Segment) -> Option<&'static Phoneme> {
    match s {
        Segment::Phone { name, .. } => phoneme(name),
        _ => None,
    }
}

// what mouth shape is coming, so a release or an [h] is shaped by the vowel it runs into. the scan crosses a word boundary, because speech does.
fn upcoming_target(segments: &[Segment], from: usize, tract: f32) -> Option<Formants> {
    for s in segments.iter().skip(from).take(5) {
        match s {
            Segment::Boundary => continue,
            Segment::Pause { .. } => break,
            _ => {}
        }
        if let Some(p) = sounding(s) {
            if p.f.is_some() && matches!(p.kind, Kind::Vowel | Kind::Diphthong | Kind::Glide) {
                return scale(p.f, tract);
            }
        }
    }
    // a schwa, for when there is no vowel nearby to borrow a mouth shape from.
    scale(phoneme("AX").and_then(|p| p.f), tract)
}

// english releases a voiceless stop only when a vowel follows. before a consonant or a pause the mouth shuts and stays shut.
fn released_into(segments: &[Segment], from: usize) -> bool {
    for s in segments.iter().skip(from) {
        match s {
            Segment::Boundary => continue,
            Segment::Pause { .. } => return false,
            _ => {}
        }
        if let Some(p) = sounding(s) {
            // a glide counts: the release runs into it and devoices it, which is the w in `twin`.
            return matches!(p.kind, Kind::Vowel | Kind::Diphthong | Kind::Glide);
        }
    }
    false
}

// a stop after [s] is not aspirated either - `stop` against `top`.
fn after_sibilant(segments: &[Segment], before: Option<usize>) -> bool {
    let Some(before) = before else { return false };
    for s in segments[..=before].iter().rev() {
        match s {
            Segment::Boundary => continue,
            Segment::Pause { .. } => return false,
            _ => {}
        }
        if let Some(p) = sounding(s) {
            return p.kind == Kind::Fricative && !p.voiced && !p.aspirate;
        }
    }
    false
}

struct Timeline {
    atoms: Vec<Atom>,
    phones: Vec<PhoneSpan>,
    t: f32,
}

impl Timeline {
    fn push(&mut self, atom: Atom, dur: f32) {
        if dur <= 0.0 {
            return;
        }
        self.atoms.push(Atom {
            start: self.t,
            end: self.t + dur,
            ..atom
        });
        self.t += dur;
    }

    // everything pushed since `from` was one sound; neighbouring silences are one silence.
    fn close(&mut self, name: &'static str, from: f32, stressed: bool) {
        if self.t <= from {
            return;
        }
        match self.phones.last_mut() {
            Some(last) if last.name == SILENCE && name == SILENCE => last.end = self.t,
            _ => self.phones.push(PhoneSpan {
                name,
                start: from,
                end: self.t,
                stressed,
            }),
        }
    }
}

pub fn plan_utterance(segments: &[Segment], v: &Voice) -> Plan {
    plan_timed(segments, v, None)
}

// the same plan with each phoneme's unhurried, unstressed length handed in (ms, one per segment) instead of read off the phoneme table: a unit voice knows how long its own recordings ran.
pub fn plan_timed(segments: &[Segment], v: &Voice, lengths: Option<&[f32]>) -> Plan {
    let mut line = Timeline {
        atoms: Vec::new(),
        phones: Vec::new(),
        t: 0.0,
    };
    let mut accents = Vec::new();
    let mut breaks = Vec::new();
    let mut syllables = Vec::new();
    let mut phrase = 0;
    let rate = 1.0 / if v.rate != 0.0 { v.rate } else { 1.0 };
    let tract = v.tract;
    let places = places(segments);

    for (i, seg) in segments.iter().enumerate() {
        let (name, stress, long, emphatic) = match *seg {
            Segment::Boundary => {
                // a short gap is not a pause, it is a click. connected speech has no silence at a word boundary anyway.
                if v.word_gap >= MIN_AUDIBLE_GAP {
                    let from = line.t;
                    line.push(Atom::silence(), v.word_gap);
                    line.close(SILENCE, from, false);
                }
                continue;
            }
            Segment::Pause { dur, cadence } => {
                let from = line.t;
                line.push(Atom::silence(), dur * rate);
                line.close(SILENCE, from, false);
                breaks.push(Break {
                    t: from,
                    end: line.t,
                    cadence,
                });
                phrase += 1;
                continue;
            }
            Segment::Phone {
                name,
                stress,
                long,
                emphatic,
            } => (name, stress, long, emphatic),
        };

        let Some(p) = phoneme(name) else { continue };
        let measured = lengths.and_then(|l| l.get(i)).copied().filter(|&l| l > 0.0);
        let vowel = matches!(p.kind, Kind::Vowel | Kind::Diphthong);
        let stretch = if measured.is_some() {
            recorded_stretch(vowel, stress, places[i])
        } else {
            stress_stretch(stress)
        } * if emphatic { 1.12 } else { 1.0 }
            * if long { 1.55 } else { 1.0 };
        let dur = measured.unwrap_or(p.dur) * rate * stretch;
        let target = scale(p.f, tract);
        let t = line.t;

        if stress != 0 {
            accents.push(Accent {
                t: t + dur * 0.4,
                stress,
                emphatic,
            });
        }

        match p.kind {
            Kind::Vowel => {
                syllables.push(Syllable {
                    start: t,
                    end: t + dur,
                    stress,
                    phrase,
                });
                line.push(Atom::new(AtomKind::Voice, target, 1.0, v.breath, 0.0), dur);
            }
            Kind::Diphthong => {
                // two anchors; the synthesizer draws the glide between them, and that glide is the diphthong.
                syllables.push(Syllable {
                    start: t,
                    end: t + dur,
                    stress,
                    phrase,
                });
                line.push(
                    Atom::new(AtomKind::Voice, target, 1.0, v.breath, 0.0),
                    dur * 0.42,
                );
                line.push(
                    Atom::new(AtomKind::Voice, scale(p.to, tract), 1.0, v.breath, 0.0),
                    dur * 0.58,
                );
            }
            Kind::Glide => line.push(Atom::new(AtomKind::Voice, target, 0.88, v.breath, 0.0), dur),
            Kind::Nasal => line.push(
                Atom {
                    nz: p.nz * tract,
                    np: p.np * tract,
                    ..Atom::new(AtomKind::Nasal, target, 0.72, 0.0, 0.0)
                },
                dur,
            ),
            Kind::Fricative if p.aspirate => {
                // [h]: the following vowel, whispered. Nothing else.
                let f = upcoming_target(segments, i + 1, tract);
                line.push(Atom::new(AtomKind::Aspirate, f, 0.0, 0.42, 0.0), dur);
            }
            Kind::Fricative => line.push(
                Atom {
                    ff: p.ff,
                    bf: p.bf,
                    ..Atom::new(
                        AtomKind::Fric,
                        target,
                        if p.voiced { 0.3 } else { 0.0 },
                        0.0,
                        p.amp,
                    )
                },
                dur,
            ),
            Kind::Plosive => {
                let released = released_into(segments, i + 1);
                let aspirated =
                    !p.voiced && released && !after_sibilant(segments, i.checked_sub(1));
                // a measured length is the whole stop, release and all; the table's is the closure alone.
                let closure = if measured.is_none() {
                    dur
                } else {
                    let release = if p.after.is_some() {
                        85.0 * rate
                    } else if aspirated || (p.voiced && released) {
                        p.vot * rate
                    } else {
                        0.0
                    };
                    (dur - release - if released { 4.0 } else { 3.0 }).max(dur * 0.3)
                };

                // 1. the mouth shuts. silent if voiceless, a low voice bar if not.
                line.push(
                    Atom::new(
                        AtomKind::Silence,
                        target,
                        if p.voiced { 0.12 } else { 0.0 },
                        0.0,
                        0.0,
                    ),
                    closure,
                );

                // 2. it opens. a release is a ping, not a hiss, sent almost entirely into the tract. never to zero, or a stop at the end of a line sounds cut off.
                let af = p.bamp * v.burst * if released { 1.0 } else { 0.33 };
                line.push(
                    Atom {
                        ff: p.burst * tract,
                        bf: p.bb,
                        back: Some(BURST_BACK),
                        ..Atom::new(AtomKind::Burst, target, 0.0, 0.0, af)
                    },
                    if released { 4.0 } else { 3.0 },
                );

                // 3. frication for an affricate, aspiration for a voiceless stop released into a vowel and not behind an [s].
                if let Some(a) = p.after.and_then(phoneme) {
                    line.push(
                        Atom {
                            ff: a.ff,
                            bf: a.bf,
                            ..Atom::new(AtomKind::Fric, target, 0.0, 0.0, a.amp)
                        },
                        85.0 * rate,
                    );
                } else if aspirated {
                    let f = upcoming_target(segments, i + 1, tract);
                    line.push(
                        Atom::new(AtomKind::Aspirate, f, 0.0, 0.4, 0.0),
                        p.vot * rate,
                    );
                } else if p.voiced && released {
                    // a voiced stop gets a bridge: the folds are already going while the mouth is still opening.
                    let f = upcoming_target(segments, i + 1, tract);
                    line.push(
                        Atom::new(AtomKind::Voice, f, 0.45, v.breath, 0.0),
                        p.vot * rate,
                    );
                }
            }
            Kind::Silence => line.push(Atom::silence(), dur),
        }
        line.close(
            if p.kind == Kind::Silence {
                SILENCE
            } else {
                p.name
            },
            t,
            stress != 0,
        );
    }

    let duration = line.t;
    Plan {
        pitch: pitch_curve(duration, &accents, &breaks, v),
        atoms: line.atoms,
        phones: line.phones,
        syllables,
        duration,
    }
}

struct Phrase {
    from: f32,
    to: f32,
    cadence: &'static str,
}

// the tune: a baseline drifting down across each phrase, a bump on every stressed syllable, and whatever the punctuation does at the end. the drift is the one people never think of and always hear.
fn pitch_curve(total: f32, accents: &[Accent], breaks: &[Break], v: &Voice) -> Vec<PitchPoint> {
    let base = v.f0;
    let range = v.range;

    // a phrase runs from where the pause before it ended to where the next one begins: the silence is nobody's.
    let mut phrases: Vec<Phrase> = Vec::new();
    let mut from = 0.0;
    for b in breaks {
        if b.t > from {
            phrases.push(Phrase {
                from,
                to: b.t,
                cadence: b.cadence,
            });
        }
        from = b.end;
    }
    if total > from {
        phrases.push(Phrase {
            from,
            to: total,
            cadence: "",
        });
    }

    let baseline_at = |time: f32| -> f32 {
        let Some(ph) = phrases
            .iter()
            .find(|p| time >= p.from && time <= p.to)
            .or(phrases.last())
        else {
            return base;
        };
        if ph.to == ph.from {
            return base;
        }
        base * semitones(drift((time - ph.from) / (ph.to - ph.from)) * range)
    };

    let mut points = Vec::new();
    for ph in &phrases {
        let span = ph.to - ph.from;

        // the end of the phrase belongs to the punctuation. a fall drops straight off the nucleus, as soon as its accent is over; without one it starts half a second out. anything else turns late and arrives just before the pause.
        let goal = base * cadence(ph.cadence);
        let here: Vec<&Accent> = accents
            .iter()
            .filter(|a| a.t >= ph.from && a.t <= ph.to)
            .collect();
        let nucleus = here.iter().rev().find(|a| a.stress == NUCLEAR);
        let (turn, arrive) = if matches!(ph.cadence, "." | "!") {
            let turn = nucleus.map_or(ph.to - (span * 0.5).min(500.0), |a| {
                (a.t + ACCENT_OFF).min(ph.to - 20.0)
            });
            (turn, (turn + FALL_MS).min(ph.to - 10.0).max(turn + 1.0))
        } else {
            (
                ph.to - (span * 0.3).min(300.0),
                ph.to - (span * 0.1).min(100.0),
            )
        };
        // the line everything in the phrase rides on: the drift as far as the turn, then on its way to wherever the punctuation sends it. an accent inside the cadence is lifted off this line and not off the drift, or a last stressed word would climb back out of a fall.
        let from_turn = baseline_at(turn);
        let line = |t: f32| -> f32 {
            if t <= turn {
                baseline_at(t)
            } else if t >= arrive {
                goal
            } else {
                from_turn + (goal - from_turn) * (t - turn) / (arrive - turn)
            }
        };

        for &(u, _) in &DRIFT[..DRIFT.len() - 1] {
            let t = ph.from + u * span;
            if t < turn {
                points.push(PitchPoint { t, hz: line(t) });
            }
        }
        for t in [turn, arrive, ph.to] {
            points.push(PitchPoint { t, hz: line(t) });
        }

        for (i, a) in here.iter().enumerate() {
            let lift = if a.stress == NUCLEAR {
                NUCLEUS_LIFT
            } else if i == 0 {
                FIRST_LIFT
            } else {
                LIFT
            } * if a.emphatic { 1.4 } else { 1.0 }
                * range;
            // up onto the syllable and back off it; without the trailing point the whole line ramps upward.
            let (before, after) = (ph.from.max(a.t - ACCENT_ON), ph.to.min(a.t + ACCENT_OFF));
            points.push(PitchPoint {
                t: before,
                hz: line(before) * semitones(-0.4 * range),
            });
            points.push(PitchPoint {
                t: a.t,
                hz: line(a.t) * semitones(lift),
            });
            points.push(PitchPoint {
                t: after,
                hz: line(after),
            });
        }
    }

    points.sort_by(|a, b| a.t.total_cmp(&b.t));
    if points.is_empty() {
        points.push(PitchPoint { t: 0.0, hz: base });
    }
    points
}

// Read the curve at a time. Linear between control points, flat outside them.
pub fn pitch_at(points: &[PitchPoint], time: f32) -> f32 {
    let Some(first) = points.first() else {
        return 100.0;
    };
    if time <= first.t {
        return first.hz;
    }
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if time <= b.t {
            let span = b.t - a.t;
            if span <= 0.0 {
                return b.hz;
            }
            let u = (time - a.t) / span;
            return a.hz + (b.hz - a.hz) * u;
        }
    }
    points[points.len() - 1].hz
}
