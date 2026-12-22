// a unit voice from recordings: every clip measured into frames, its sound boundaries re-drawn until they stop moving, cut from the middle of each phoneme to the middle of the next, and for each pair of phonemes the one cut whose two ends look most like every other cut's ends. where the boundaries fall matters more than anything else here: a voice cut on a loose alignment is noise.
//
//   cargo run --release --example unit_build -- <corpus dir> <alignment.txt> <out.vbu>
//       [--rounds 15] [--min 2] [--tract 1.17] [--hold 131] [--flat-reach] [--rich] [--leftover-bits 4] [--leftover-whole] [--stressed-apart]
//       [--ladder <dir> <clip id,clip id>]   one sentence four ways, to listen to
//       [--probe <dir> <count>]              held-out sentences seven ways, for a recognizer and a codec meter to score
//       [--cuts <file>]                      the cut each pair was given: pair, clip, frames, cost, how many it was chosen from, and the runners-up as clip@frame
//       [--force <file>]                     "A-B clip@frame" a line: that pair is given that cut, whatever it costs
//       [--avoid <file>]                     "A-B clip" a line: that clip's cut of that pair is never chosen, so the next best is
//
// the corpus is LJSpeech's layout, <dir>/wavs/<id>.wav at 22.05 kHz, and the alignment is one clip a line: id | name:stress:word:frames ... | pitch in Hz per frame.

#[allow(dead_code)]
#[path = "support/analysis.rs"]
mod analysis;

use std::collections::{HashMap, HashSet};

use analysis::{
    analyse, lower_half, pitch_marks, read_alignment, read_wav, residual, voiced_reach, Clip,
    EMPHASIS, HOP, ORDER, RATE,
};
use voicebox::{
    encode_wav, phoneme, pitch_at, plan_timed, render_unit_plan, Halves, Kind, Leftover, PhoneSpan,
    PitchPoint, Plan, Segment, Tube, Unit, UnitFrame, UnitParts, UnitVoice, Voice, DEFAULT_SEED,
    NUCLEAR, PHONEMES, SILENCE, STRESSED,
};

// a pause gives a neighbouring sound at most this many of its frames; the rest of it is nothing.
const SILENCE_FRAMES: usize = 3;

// the most a cut's level is moved to meet its neighbours, in nepers (about 10 dB).
const LEVELLING: f64 = 1.15;

// how many frames along each half of a cut it is compared by.
const COURSE: usize = 4;

// one clip's leftover samples and where its glottal pulses fall in them.
type ClipLeftover = (Vec<f32>, Vec<usize>);

// a glottal pulse this close to the end of a cut is left out of it: half its cycle would be somebody else's.
const EDGE: usize = 40;

// longer than this and the aligner was lost, or somebody held a note.
const LONGEST: usize = 60;

// what a frame is compared by: log-area ratios, and its level in nepers at a tenth of the weight.
type Shape = [f64; ORDER + 1];

struct Sound {
    id: u8,
    start: usize,
    frames: usize,
    stressed: bool,
    word: bool,
}

struct Measured {
    frames: Vec<UnitFrame>,
    pitch: Vec<f32>, // Hz per frame, zero unvoiced
    sounds: Vec<Sound>,
}

fn shape(frame: &UnitFrame) -> Shape {
    let mut out = [0.0; ORDER + 1];
    for (slot, &k) in out.iter_mut().zip(&frame.k[..ORDER]) {
        let k = (k as f64).clamp(-0.9996, 0.9996);
        *slot = ((1.0 + k) / (1.0 - k)).ln();
    }
    out[ORDER] = 3.0 * (frame.gain as f64 + 1e-5).ln();
    out
}

fn distance(a: &Shape, b: &Shape) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f64>()
        .sqrt()
}

// the corpus writes a schwa as an unstressed AH and a pause five ways; the synthesizer has one of each.
// a name as the synthesizer knows it: a voice may file a stressed vowel under its name with a 1 after it.
fn plain(name: &str) -> &str {
    name.strip_suffix('1').unwrap_or(name)
}

// set to keep each stressed vowel apart from the same vowel unstressed, as a phoneme of its own.
static APART: std::sync::OnceLock<()> = std::sync::OnceLock::new();

fn name_of(token: &str, stress: u8) -> &'static str {
    if token == "AH" && stress == 1 {
        return "AX";
    }
    PHONEMES
        .iter()
        .map(|p| p.name)
        .find(|&n| n == token)
        .unwrap_or(SILENCE)
}

fn measure(dir: &str, clip: &Clip, ids: &HashMap<&str, u8>) -> Measured {
    let (full, rate) = read_wav(&format!("{dir}/wavs/{}.wav", clip.id));
    assert_eq!(rate, RATE);
    let mut frames = analyse(&full, clip.f0.len());
    // every frame is filed as voiced or not, which is all the aligner and the choice of units look at; how far up the voice goes rides along for the tube.
    let reach = voiced_reach(&full, &clip.f0);
    for ((frame, &hz), reach) in frames.iter_mut().zip(&clip.f0).zip(reach) {
        frame.voicing = if hz > 0.0 { 1.0 } else { 0.0 };
        frame.reach = if FLAT_REACH.get().is_some() {
            frame.voicing
        } else {
            reach
        };
    }
    let mut sounds: Vec<Sound> = Vec::new();
    let mut at = 0;
    for (token, stress, word, count) in &clip.phones {
        let name = name_of(token, *stress);
        let marked = format!("{name}1");
        let id = match ids.get(marked.as_str()) {
            Some(&id) if *stress == 2 => id,
            _ => ids[name],
        };
        match sounds.last_mut() {
            Some(last) if last.id == id && id == ids[SILENCE] => last.frames += count,
            _ => sounds.push(Sound {
                id,
                start: at,
                frames: *count,
                stressed: *stress == 2,
                word: *word,
            }),
        }
        at += count;
    }
    Measured {
        frames,
        pitch: clip.f0.clone(),
        sounds,
    }
}

// what a frame is told apart by when a boundary is being moved: its shape, whether it is voiced - the loudest clue there is - and how fast its shape is changing, which is what a boundary is.
const CLUES: usize = 2 * (ORDER + 1) + 1;
type Clue = [f64; CLUES];

fn clues(frames: &[UnitFrame]) -> Vec<Clue> {
    let shapes: Vec<Shape> = frames.iter().map(shape).collect();
    (0..frames.len())
        .map(|t| {
            let mut out = [0.0; CLUES];
            out[..ORDER + 1].copy_from_slice(&shapes[t]);
            out[ORDER + 1] = frames[t].voicing as f64 * VOICED;
            let (before, after) = (
                &shapes[t.saturating_sub(1)],
                &shapes[(t + 1).min(frames.len() - 1)],
            );
            for i in 0..ORDER + 1 {
                out[ORDER + 2 + i] = (after[i] - before[i]) * DRIFT;
            }
            out
        })
        .collect()
}

// how much the change from the frame before to the frame after counts beside the shape itself.
const DRIFT: f64 = 1.0;

// how much being voiced or not counts beside the shape. it is the loudest clue there is, and at twice this weight it drowned the others: boundaries snapped to where voicing starts and stops, which is not always where a sound does.
const VOICED: f64 = 3.0;

// a sound has a beginning, a middle and an end that do not look alike - a stop is a closure, a burst and a breath - so each gets a bell curve of its own.
const PARTS: usize = 3;

// how far a boundary may end up from where the aligner first put it, in frames either way.
const REACH: isize = 12;

#[derive(Clone)]
struct Tally {
    sum: Clue,
    square: Clue,
    count: f64,
}

type Model = (Clue, Clue, f64); // mean, variance, the sum of the log variances

fn fit(tallies: &[Tally]) -> Vec<Model> {
    tallies
        .iter()
        .map(|t| {
            let c = t.count.max(1.0);
            let mut mean = [0.0; CLUES];
            let mut variance = [1.0; CLUES];
            for i in 0..CLUES {
                mean[i] = t.sum[i] / c;
                variance[i] = (t.square[i] / c - mean[i] * mean[i]).max(0.05);
            }
            let spread = variance.iter().map(|v| v.ln()).sum();
            (mean, variance, spread)
        })
        .collect()
}

fn likelihood(c: &Clue, model: &Model) -> f64 {
    let fit: f64 = (0..CLUES)
        .map(|i| (c[i] - model.0[i]).powi(2) / model.1[i])
        .sum();
    -0.5 * (fit + model.2)
}

// which part of its sound each frame belongs to, as it stands: thirds, until an alignment says otherwise.
fn thirds(m: &Measured) -> Vec<usize> {
    let mut out = Vec::with_capacity(m.frames.len());
    for (j, s) in m.sounds.iter().enumerate() {
        for i in 0..s.frames {
            out.push(j * PARTS + i * PARTS / s.frames);
        }
    }
    out
}

fn tally(measured: &[Measured], paths: &[Vec<usize>], n: usize) -> Vec<Tally> {
    let empty = Tally {
        sum: [0.0; CLUES],
        square: [0.0; CLUES],
        count: 0.0,
    };
    let mut out = vec![empty; n * PARTS];
    for (m, path) in measured.iter().zip(paths) {
        for (clue, &state) in clues(&m.frames).into_iter().zip(path) {
            let slot = &mut out[m.sounds[state / PARTS].id as usize * PARTS + state % PARTS];
            for (i, x) in clue.into_iter().enumerate() {
                slot.sum[i] += x;
                slot.square[i] += x * x;
            }
            slot.count += 1.0;
        }
    }
    out
}

// the best way to lay a clip's sounds, part by part and in order, over its frames. each part lasts at least a frame, a middle may be skipped, and no sound strays more than REACH from where `anchor` has it.
fn align(m: &Measured, anchor: &[(usize, usize)], models: &[Model]) -> Option<Vec<usize>> {
    let (frames, states) = (m.frames.len(), m.sounds.len() * PARTS);
    if frames < states {
        return None;
    }
    let clues = clues(&m.frames);
    let within = |t: usize, state: usize| {
        let (start, end) = anchor[state / PARTS];
        t as isize >= start as isize - REACH && (t as isize) < end as isize + REACH
    };
    let model = |state: usize| &models[m.sounds[state / PARTS].id as usize * PARTS + state % PARTS];
    let mut score = vec![f64::NEG_INFINITY; states];
    let mut came = vec![0u8; frames * states];
    score[0] = likelihood(&clues[0], model(0));
    for t in 1..frames {
        let low = states.saturating_sub((frames - t) * 2);
        for state in (low..states.min(t * 2 + 1)).rev() {
            if !within(t, state) {
                score[state] = f64::NEG_INFINITY;
                continue;
            }
            let mut best = (score[state], 0u8);
            if state >= 1 && score[state - 1] > best.0 {
                best = (score[state - 1], 1);
            }
            if state >= 2 && state % PARTS == 2 && score[state - 2] > best.0 {
                best = (score[state - 2], 2);
            }
            score[state] = best.0 + likelihood(&clues[t], model(state));
            came[t * states + state] = best.1;
        }
        for slot in score.iter_mut().take(low) {
            *slot = f64::NEG_INFINITY;
        }
    }
    if score[states - 1] == f64::NEG_INFINITY {
        return None;
    }
    let mut path = vec![0; frames];
    let mut state = states - 1;
    for t in (0..frames).rev() {
        path[t] = state;
        state -= came[t * states + state] as usize;
    }
    Some(path)
}

// re-draws every boundary in the corpus: fit the curves to the alignment, align to the curves, and again.
fn realign(measured: &mut [Measured], n: usize, rounds: usize) {
    let anchors: Vec<Vec<(usize, usize)>> = measured
        .iter()
        .map(|m| {
            m.sounds
                .iter()
                .map(|s| (s.start, s.start + s.frames))
                .collect()
        })
        .collect();
    let mut paths: Vec<Vec<usize>> = measured.iter().map(thirds).collect();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = measured.len().div_ceil(threads);
    for round in 1..=rounds {
        let models = fit(&tally(measured, &paths, n));
        let fresh: Vec<Option<Vec<usize>>> = std::thread::scope(|scope| {
            let workers: Vec<_> = measured
                .chunks(share)
                .zip(anchors.chunks(share))
                .map(|(part, anchors)| {
                    let models = &models;
                    scope.spawn(move || {
                        part.iter()
                            .zip(anchors)
                            .map(|(m, a)| align(m, a, models))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            workers
                .into_iter()
                .flat_map(|w| w.join().unwrap())
                .collect()
        });
        let (mut moved, mut boundaries, mut lost) = (0usize, 0usize, 0usize);
        for ((m, path), fresh) in measured.iter_mut().zip(paths.iter_mut()).zip(fresh) {
            let Some(fresh) = fresh else {
                lost += 1;
                continue;
            };
            for (j, sound) in m.sounds.iter_mut().enumerate() {
                let start = fresh.partition_point(|&state| state < j * PARTS);
                let end = fresh.partition_point(|&state| state < (j + 1) * PARTS);
                moved += start.abs_diff(sound.start);
                boundaries += 1;
                (sound.start, sound.frames) = (start, end - start);
            }
            *path = fresh;
        }
        println!(
            "round {round}: boundaries moved {:.2} frames on average, {lost} clips left as they were",
            moved as f64 / boundaries as f64
        );
    }
}

// where a sound is cut: its middle; for a stop the quietest frame of its closure, so the burst is never split and always travels with the sound it bursts into; for a pause a few frames in from whichever side is being asked about.
fn cut(m: &Measured, sound: &Sound, silence: u8, stops: &[bool], leaving: bool) -> usize {
    if sound.id == silence {
        return if leaving {
            sound.start + sound.frames - sound.frames.min(SILENCE_FRAMES)
        } else {
            sound.start + sound.frames.min(SILENCE_FRAMES)
        };
    }
    if !stops[sound.id as usize] || sound.frames < 2 {
        return sound.start + sound.frames / 2;
    }
    let closure = sound.start + 1..sound.start + (sound.frames * 3).div_ceil(5).max(2);
    closure
        .min_by(|&a, &b| m.frames[a].gain.total_cmp(&m.frames[b].gain))
        .unwrap_or(sound.start + 1)
}

struct Best {
    cost: f64,
    clip: usize,
    from: usize,
    to: usize,
    join: usize,
    seen: usize,
}

// clips no unit is ever cut from, so a voice can be scored on sentences it has not seen.
fn held_out(clip: usize) -> bool {
    clip % HOLD.get().copied().unwrap_or(131) == 7
}

// one clip in this many is held out; a small corpus wants a smaller number to have enough to probe with.
static HOLD: std::sync::OnceLock<usize> = std::sync::OnceLock::new();

// set to build a voice whose voiced frames are voice all the way up, as every voice was before a frame could say otherwise.
static FLAT_REACH: std::sync::OnceLock<()> = std::sync::OnceLock::new();

// the planner's melody for a recorded sentence's sounds at their recorded lengths: segments rebuilt from the alignment, each length divided by the stretch the planner is about to apply.
fn planned_melody(m: &Measured, names: &[&str], silence: u8, v: &Voice) -> Vec<PitchPoint> {
    let frame_ms = HOP as f32 / RATE as f32 * 1000.0;
    let ms = |frames: usize| frames as f32 * frame_ms;
    let mut segments: Vec<Segment> = Vec::new();
    let mut lengths: Vec<f32> = Vec::new();
    for (j, s) in m.sounds.iter().enumerate() {
        if s.id == silence {
            let cadence = if j + 1 == m.sounds.len() { "." } else { "," };
            if let Some(last) = segments.iter().rposition(|s| s.stress() == STRESSED) {
                if !segments[last..]
                    .iter()
                    .any(|s| matches!(s, Segment::Pause { .. }))
                {
                    if let Segment::Phone { stress, .. } = &mut segments[last] {
                        *stress = NUCLEAR;
                    }
                }
            }
            segments.push(Segment::Pause {
                dur: ms(s.frames) * v.rate,
                cadence,
            });
            lengths.push(0.0);
            continue;
        }
        if s.word && !matches!(segments.last(), None | Some(Segment::Pause { .. })) {
            segments.push(Segment::Boundary);
            lengths.push(0.0);
        }
        let name = phoneme(plain(names[s.id as usize])).unwrap().name;
        segments.push(Segment::phone(name, if s.stressed { STRESSED } else { 0 }));
        lengths.push(ms(s.frames) * v.rate);
    }
    for (segment, length) in segments.iter().zip(lengths.iter_mut()) {
        *length /= match segment.stress() {
            NUCLEAR => 1.34,
            STRESSED => 1.18,
            _ => 1.0,
        };
    }
    plan_timed(&segments, v, Some(&lengths)).pitch
}

// one recorded sentence said four ways, so an ear can tell what costs the most: the recording's own frames or stitched units, under the recording's own melody or the planner's. the timing is the recording's throughout.
fn ladder(
    dir: Option<&str>,
    clip: &Clip,
    m: &Measured,
    names: &[&str],
    silence: u8,
    voice: &UnitVoice,
) -> [Vec<f32>; 4] {
    let v = Voice::woman();
    let frame_ms = HOP as f32 / RATE as f32 * 1000.0;
    let ms = |frames: usize| frames as f32 * frame_ms;

    let phones: Vec<PhoneSpan> = m
        .sounds
        .iter()
        .map(|s| PhoneSpan {
            name: phoneme(plain(names[s.id as usize])).map_or(SILENCE, |p| p.name),
            start: ms(s.start),
            end: ms(s.start + s.frames),
            stressed: s.stressed,
        })
        .collect();
    let sung: Vec<PitchPoint> = clip
        .f0
        .iter()
        .enumerate()
        .filter(|(_, &hz)| hz > 0.0)
        .map(|(i, &hz)| PitchPoint { t: ms(i), hz })
        .collect();
    let duration = ms(m.frames.len());

    let planned = planned_melody(m, names, silence, &v);

    let own = |pitch: &[PitchPoint]| {
        let mut tube = Tube::new(ORDER, RATE as f32, EMPHASIS as f32, DEFAULT_SEED);
        tube.set_sharpened(0.5, 0.8, 0.0);
        tube.set_breath(v.breath);
        let mut out = vec![0.0f32; (m.frames.len() - 1) * HOP];
        for (i, chunk) in out.chunks_mut(HOP).enumerate() {
            let hz = (pitch_at(pitch, ms(i)), pitch_at(pitch, ms(i + 1)));
            tube.run(&m.frames[i], &m.frames[i + 1], hz, chunk);
        }
        out
    };
    let stitched = |pitch: &[PitchPoint]| {
        let plan = Plan {
            atoms: Vec::new(),
            phones: phones.clone(),
            syllables: Vec::new(),
            pitch: pitch.to_vec(),
            duration,
        };
        render_unit_plan(
            &plan,
            &Voice {
                jitter: 0.0,
                shimmer: 0.0,
                ..v.clone()
            },
            voice,
            RATE,
            DEFAULT_SEED,
        )
    };
    let said = [
        own(&sung),
        own(&planned),
        stitched(&sung),
        stitched(&planned),
    ];
    if let Some(dir) = dir {
        std::fs::create_dir_all(dir).unwrap();
        for (name, samples) in [
            "1-own-frames-own-melody",
            "2-own-frames-planned-melody",
            "3-units-own-melody",
            "4-units-planned-melody",
        ]
        .iter()
        .zip(&said)
        {
            let path = format!("{dir}/{}-{name}.wav", clip.id);
            std::fs::write(&path, encode_wav(samples, RATE)).unwrap();
            println!("  {path}");
        }
    }
    said
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("unit_build <LJSpeech dir> <alignment.txt> <out.vbu> [--min 2] [--tract 1.17]");
        std::process::exit(1);
    }
    let flag = |name: &str, default: f64| -> f64 {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
            .map_or(default, |v| v.parse().expect("a number"))
    };
    let (min, tract) = (flag("--min", 2.0) as usize, flag("--tract", 1.17) as f32);
    let path = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .map(|i| args[i + 1].clone())
    };
    let listed = |flag: &str| -> Vec<(String, String)> {
        path(flag).map_or_else(Vec::new, |p| {
            std::fs::read_to_string(p)
                .unwrap()
                .lines()
                .filter_map(|l| l.split_once(' '))
                .map(|(pair, cut)| (pair.to_string(), cut.trim().to_string()))
                .collect()
        })
    };
    let avoid: HashSet<(String, String)> = listed("--avoid").into_iter().collect();
    let force: HashMap<String, String> = listed("--force").into_iter().collect();
    HOLD.set(flag("--hold", 131.0) as usize).unwrap();
    if args.iter().any(|a| a == "--flat-reach") {
        FLAT_REACH.set(()).unwrap();
    }

    if args.iter().any(|a| a == "--stressed-apart") {
        APART.set(()).unwrap();
    }
    let mut names: Vec<&str> = PHONEMES.iter().map(|p| p.name).collect();
    if APART.get().is_some() {
        for p in PHONEMES
            .iter()
            .filter(|p| matches!(p.kind, Kind::Vowel | Kind::Diphthong))
        {
            names.push(Box::leak(format!("{}1", p.name).into_boxed_str()));
        }
    }
    let ids: HashMap<&str, u8> = names
        .iter()
        .enumerate()
        .map(|(i, &n)| (n, i as u8))
        .collect();
    let silence = ids[SILENCE];
    let sonorant = |id: u8| {
        phoneme(plain(names[id as usize])).is_some_and(|p| {
            matches!(
                p.kind,
                Kind::Vowel | Kind::Diphthong | Kind::Glide | Kind::Nasal
            )
        })
    };
    let voiceless = |id: u8| {
        phoneme(plain(names[id as usize]))
            .is_some_and(|p| matches!(p.kind, Kind::Fricative | Kind::Plosive) && !p.voiced)
    };
    // frames whose voicing is not what the phoneme they are filed under should have: the sign of a cut in the wrong place.
    let strays = |frames: &[UnitFrame], id: u8| -> f64 {
        let wrong = |f: &&UnitFrame| {
            (sonorant(id) && f.voicing < 0.5) || (voiceless(id) && f.voicing > 0.5)
        };
        frames.iter().filter(wrong).count() as f64
    };

    let stops: Vec<bool> = names
        .iter()
        .map(|name| phoneme(name).is_some_and(|p| p.kind == Kind::Plosive))
        .collect();

    let clips = read_alignment(&args[1]);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let share = clips.len().div_ceil(threads);
    let mut measured: Vec<Measured> = std::thread::scope(|scope| {
        let workers: Vec<_> = clips
            .chunks(share)
            .map(|part| {
                let (dir, ids) = (&args[0], &ids);
                scope.spawn(move || {
                    part.iter()
                        .map(|c| measure(dir, c, ids))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|w| w.join().unwrap())
            .collect()
    });
    let total: usize = measured.iter().map(|m| m.frames.len()).sum();
    println!(
        "{} clips, {} frames, {:.1} hours",
        measured.len(),
        total,
        total as f64 * HOP as f64 / RATE as f64 / 3600.0
    );

    let n = names.len();
    realign(&mut measured, n, flag("--rounds", 15.0) as usize);

    // what each phoneme looks like in its middle, and how long it usually lasts.
    let mut mean = vec![[0.0; ORDER + 1]; n];
    let mut lengths: Vec<Vec<usize>> = vec![Vec::new(); n];
    for m in &measured {
        for s in m.sounds.iter().filter(|s| s.id != silence) {
            let middle = shape(&m.frames[cut(m, s, silence, &stops, true)]);
            for (sum, x) in mean[s.id as usize].iter_mut().zip(middle) {
                *sum += x;
            }
            lengths[s.id as usize].push(s.frames);
        }
    }
    let mut median = vec![1.0f64; n];
    for id in 0..n {
        let count = lengths[id].len().max(1) as f64;
        mean[id].iter_mut().for_each(|x| *x /= count);
        lengths[id].sort_unstable();
        if let Some(&mid) = lengths[id].get(lengths[id].len() / 2) {
            median[id] = mid as f64;
        }
    }

    // the pitch this speaker spends most of her time at, which is what a probe is spoken on.
    let mut voiced: Vec<f32> = measured
        .iter()
        .flat_map(|m| m.pitch.iter().copied().filter(|&hz| hz > 0.0))
        .collect();
    voiced.sort_unstable_by(f32::total_cmp);
    let usual = voiced[voiced.len() / 2] as f64;

    // how far one end of a cut is from where every other cut of that phoneme ends.
    let edge = |m: &Measured, s: &Sound, at: usize| -> f64 {
        if s.id == silence {
            return 0.0;
        }
        let Some(frame) = m.frames.get(at) else {
            return 1e9;
        };
        let unvoiced = sonorant(s.id) && frame.voicing < 0.5;
        distance(&shape(frame), &mean[s.id as usize])
            + (s.frames as f64 / median[s.id as usize]).ln().abs() * 2.0
            + if unvoiced { 20.0 } else { 0.0 }
    };

    let rich = args.iter().any(|a| a == "--rich");
    // a leftover is kept as this many bits a sample, and unless told to keep all of it, as its lower half only.
    let leftover_bits = flag("--leftover-bits", 4.0) as usize;
    let leftover_step = if args.iter().any(|a| a == "--leftover-whole") {
        1
    } else {
        2
    };
    let leftovers: std::cell::RefCell<HashMap<usize, ClipLeftover>> = Default::default();

    // a voice from the clips `keep` lets through; the tally beside it is units kept, pairs heard, pairs said that a kept unit covers, and pairs said.
    let make = |keep: &dyn Fn(usize) -> bool, min: usize, levelling: f64| {
        let mut pool: HashMap<(u8, u8), Vec<Best>> = HashMap::new();
        let mut exits: Vec<Option<(f64, usize, usize, usize)>> = vec![None; n];
        let mut entries: Vec<Option<(f64, usize, usize, usize)>> = vec![None; n];
        let mut pairs = 0usize;
        for (c, m) in measured.iter().enumerate().filter(|(c, _)| keep(*c)) {
            for w in m.sounds.windows(2) {
                let (a, b) = (&w[0], &w[1]);
                let (from, to) = (
                    cut(m, a, silence, &stops, true),
                    cut(m, b, silence, &stops, false),
                );
                let join = b.start - from;
                pairs += 1;
                let pair = format!("{}-{}", names[a.id as usize], names[b.id as usize]);
                if avoid.contains(&(pair, clips[c].id.clone())) {
                    continue;
                }
                if join == 0 || to <= b.start || to - from > LONGEST || to > m.frames.len() {
                    continue;
                }
                let left = edge(m, a, from) + 4.0 * strays(&m.frames[from..b.start], a.id);
                let right = edge(m, b, to) + 4.0 * strays(&m.frames[b.start..to], b.id);
                pool.entry((a.id, b.id)).or_default().push(Best {
                    cost: left + right,
                    clip: c,
                    from,
                    to,
                    join,
                    seen: 0,
                });
                // a fallback half is judged by its cut end alone, and must not come from beside a pause, where a sound is dying away.
                if b.id != silence && exits[a.id as usize].is_none_or(|e| left < e.0) {
                    exits[a.id as usize] = Some((left, c, from, b.start));
                }
                if a.id != silence && entries[b.id as usize].is_none_or(|e| right < e.0) {
                    entries[b.id as usize] = Some((right, c, b.start, to));
                }
            }
        }

        // of everything said for a pair, the one recording most like all the others along its whole length and not only at its ends, which say nothing of what happens between them.
        let course = |b: &Best| -> Vec<f64> {
            let frames = &measured[b.clip].frames;
            let mut out = Vec::with_capacity(2 * COURSE * (ORDER + 1));
            for (start, count) in [(b.from, b.join), (b.from + b.join, b.to - b.from - b.join)] {
                for i in 0..COURSE {
                    let at = start + (2 * i + 1) * count / (2 * COURSE);
                    out.extend(shape(&frames[at.min(b.to - 1)]));
                }
            }
            out
        };
        let picked: HashMap<(u8, u8), (Best, String)> = pool
            .into_iter()
            .map(|(pair, mut cuts)| {
                let courses: Vec<Vec<f64>> = cuts.iter().map(course).collect();
                let mut centre = vec![0.0; courses[0].len()];
                for c in &courses {
                    for (sum, x) in centre.iter_mut().zip(c) {
                        *sum += x / courses.len() as f64;
                    }
                }
                let away = |c: &Vec<f64>| -> f64 {
                    let square: f64 = c.iter().zip(&centre).map(|(x, y)| (x - y).powi(2)).sum();
                    (square / (2 * COURSE) as f64).sqrt()
                };
                let seen = cuts.len();
                let mut ranked: Vec<(f64, usize)> = cuts
                    .iter()
                    .zip(&courses)
                    .map(|(b, c)| away(c) + b.cost)
                    .enumerate()
                    .map(|(i, score)| (score, i))
                    .collect();
                ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
                let named = |b: &Best| format!("{}@{}", clips[b.clip].id, b.from);
                let runners: Vec<String> = ranked
                    .iter()
                    .take(12)
                    .map(|&(_, i)| named(&cuts[i]))
                    .collect();
                let wanted = force.get(&format!(
                    "{}-{}",
                    names[pair.0 as usize], names[pair.1 as usize]
                ));
                let i = wanted
                    .and_then(|w| ranked.iter().find(|&&(_, i)| &named(&cuts[i]) == w))
                    .map_or(ranked[0].1, |&(_, i)| i);
                let mut chosen = cuts.swap_remove(i);
                chosen.seen = seen;
                (pair, (chosen, runners.join(",")))
            })
            .collect();
        let runners: HashMap<(u8, u8), String> =
            picked.iter().map(|(&p, (_, r))| (p, r.clone())).collect();
        let best: HashMap<(u8, u8), Best> = picked.into_iter().map(|(p, (b, _))| (p, b)).collect();

        // a cut is turned up or down along its length so that each end that sits in the middle of a phoneme is as loud as that phoneme usually is there: two cuts meeting in the same phoneme then meet at the same level.
        let take = |clip: usize, from: usize, to: usize, a: Option<u8>, b: Option<u8>| {
            let frames = &measured[clip].frames;
            let wanted = |id: Option<u8>, at: usize| -> Option<f64> {
                let id = id.filter(|&id| id != silence)?;
                let heard = (frames.get(at)?.gain as f64 + 1e-5).ln();
                Some((mean[id as usize][ORDER] / 3.0 - heard).clamp(-levelling, levelling))
            };
            let (start, end) = (wanted(a, from), wanted(b, to));
            let (start, end) = (start.or(end).unwrap_or(0.0), end.or(start).unwrap_or(0.0));
            let mut out = frames[from..to].to_vec();
            let count = out.len() as f64;
            for (i, frame) in out.iter_mut().enumerate() {
                let lift = start + (end - start) * i as f64 / count;
                frame.gain = (frame.gain as f64 * lift.exp()) as f32;
            }
            out
        };
        // what the recording leaves behind under the frames of a cut, for a voice that speaks with it: worked out a clip at a time and only for clips a cut is taken from, since the whole corpus's would not fit in memory.
        let left = |clip: usize, from: usize, to: usize| -> Leftover {
            if !rich {
                return Leftover::default();
            }
            let mut known = leftovers.borrow_mut();
            let (samples, marks) = known.entry(clip).or_insert_with(|| {
                let (x, _) = read_wav(&format!("{}/wavs/{}.wav", args[0], clips[clip].id));
                // through their bytes and back, so what is taken out is exactly what the tube will put in.
                let coded: Vec<UnitFrame> = measured[clip]
                    .frames
                    .iter()
                    .map(|frame| {
                        let mut bytes = Vec::new();
                        frame.encode(ORDER, &mut bytes);
                        UnitFrame::decode(&bytes, ORDER)
                    })
                    .collect();
                let samples = residual(&x, &coded);
                let marks = pitch_marks(&samples, &measured[clip].pitch);
                // marks are found in the whole of it; what is kept is the half a voice file has room for.
                let samples = if leftover_step == 2 {
                    lower_half(&samples)
                } else {
                    samples
                };
                (samples, marks)
            });
            let (start, end) = (from * HOP, to * HOP);
            Leftover {
                samples: (start..end)
                    .map(|i| samples.get(i).copied().unwrap_or(0.0))
                    .collect(),
                marks: marks
                    .iter()
                    .filter(|&&m| m >= start + EDGE && m + EDGE < end)
                    .map(|&m| (m - start) as u32)
                    .collect(),
            }
        };
        let halves: Vec<Halves> = (0..n)
            .map(|id| {
                let (exit, entry) = (exits[id], entries[id]);
                Halves {
                    exit: exit.map_or(Vec::new(), |(_, c, from, to)| {
                        take(c, from, to, Some(id as u8), None)
                    }),
                    entry: entry.map_or(Vec::new(), |(_, c, from, to)| {
                        take(c, from, to, None, Some(id as u8))
                    }),
                    exit_leftover: exit
                        .map_or(Leftover::default(), |(_, c, from, to)| left(c, from, to)),
                    entry_leftover: entry
                        .map_or(Leftover::default(), |(_, c, from, to)| left(c, from, to)),
                }
            })
            .collect();
        let mut said = 0usize;
        let units: Vec<Unit> = best
            .iter()
            .filter(|(_, b)| b.seen >= min)
            .map(|(&pair, b)| {
                said += b.seen;
                Unit {
                    pair,
                    join: b.join as u8,
                    frames: take(b.clip, b.from, b.to, Some(pair.0), Some(pair.1)),
                    leftover: left(b.clip, b.from, b.to),
                }
            })
            .collect();

        let bytes = UnitVoice::pack(&UnitParts {
            rate: RATE,
            order: ORDER,
            hop: HOP,
            emphasis: EMPHASIS as f32,
            tract,
            names: &names,
            halves: &halves,
            units: &units,
            leftover_bits,
            leftover_step,
        });
        let frames: usize = units.iter().map(|u| u.frames.len()).sum();
        let mut cuts: Vec<String> = best
            .iter()
            .map(|(&(a, b), c)| {
                format!(
                    "{}-{}\t{}\t{}\t{}\t{:.3}\t{}\t{}\n",
                    names[a as usize],
                    names[b as usize],
                    clips[c.clip].id,
                    c.from,
                    c.to,
                    c.cost,
                    c.seen,
                    runners[&(a, b)]
                )
            })
            .collect();
        cuts.sort();
        (
            bytes,
            [units.len(), best.len(), said, pairs, frames],
            cuts.concat(),
        )
    };
    let (bytes, [kept, heard, said, pairs, frames], cuts) = make(&|c| !held_out(c), min, LEVELLING);
    UnitVoice::parse(&bytes).expect("a voice file that reads back");
    std::fs::write(&args[2], &bytes).unwrap();
    if let Some(p) = path("--cuts") {
        std::fs::write(p, cuts).unwrap();
    }

    // how the planner's tune compares with the tune the corpus was read in, in semitones about each one's own usual pitch.
    if args.iter().any(|a| a == "--melody") {
        let v = Voice::woman();
        let frame_ms = HOP as f32 / RATE as f32 * 1000.0;
        let st = |hz: f32, about: f32| 12.0 * (hz / about).log2() as f64;
        #[derive(Default, Clone, Copy)]
        struct Pair {
            sung: f64,
            planned: f64,
            n: f64,
        }
        impl Pair {
            fn add(&mut self, sung: f64, planned: f64) {
                self.sung += sung;
                self.planned += planned;
                self.n += 1.0;
            }
            fn show(&self) -> String {
                format!(
                    "{:6.2} {:6.2}  (n={})",
                    self.sung / self.n.max(1.0),
                    self.planned / self.n.max(1.0),
                    self.n
                )
            }
        }
        let mut along = [Pair::default(); 10];
        let mut ending = [[Pair::default(); 10]; 2];
        let mut class = [Pair::default(); 3];
        let (mut sq, mut ss, mut pp, mut sp, mut count) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (c, m) in measured.iter().enumerate() {
            let planned = planned_melody(m, &names, silence, &v);
            let at = |t: usize| -> Option<(f64, f64)> {
                let hz = *clips[c].f0.get(t)?;
                (hz > 0.0).then(|| {
                    (
                        st(hz, usual as f32),
                        st(pitch_at(&planned, t as f32 * frame_ms), v.f0),
                    )
                })
            };
            // phrases: runs of sounds between silences.
            let mut j = 0;
            while j < m.sounds.len() {
                if m.sounds[j].id == silence {
                    j += 1;
                    continue;
                }
                let first = j;
                while j < m.sounds.len() && m.sounds[j].id != silence {
                    j += 1;
                }
                let (from, to) = (
                    m.sounds[first].start,
                    m.sounds[j - 1].start + m.sounds[j - 1].frames,
                );
                let last_phrase = m.sounds[j..].iter().all(|s| s.id == silence);
                let nuclear = (first..j).rev().find(|&i| m.sounds[i].stressed);
                for t in from..to {
                    let Some((sung, plan)) = at(t) else { continue };
                    along[((t - from) * 10 / (to - from)).min(9)].add(sung, plan);
                    let back = ((to - t) as f32 * frame_ms / 50.0) as usize;
                    if back < 10 {
                        ending[last_phrase as usize][back].add(sung, plan);
                    }
                    sq += (sung - plan).powi(2);
                    ss += sung * sung;
                    pp += plan * plan;
                    sp += sung * plan;
                    count += 1.0;
                }
                for i in first..j {
                    let s = &m.sounds[i];
                    let vowel = phoneme(plain(names[s.id as usize]))
                        .is_some_and(|p| matches!(p.kind, Kind::Vowel | Kind::Diphthong));
                    if !vowel {
                        continue;
                    }
                    if let Some((sung, plan)) = at(s.start + s.frames * 2 / 5) {
                        let which = if Some(i) == nuclear {
                            2
                        } else if s.stressed {
                            1
                        } else {
                            0
                        };
                        class[which].add(sung, plan);
                    }
                }
            }
        }
        println!("semitones about the usual pitch, sung then planned");
        println!(
            "rms apart {:.2}, sung spread {:.2}, planned spread {:.2}, agreement {:.2}",
            (sq / count).sqrt(),
            (ss / count).sqrt(),
            (pp / count).sqrt(),
            sp / (ss * pp).sqrt()
        );
        for (name, p) in ["unstressed vowel", "stressed vowel", "last stressed vowel"]
            .iter()
            .zip(class)
        {
            println!("  {name:22} {}", p.show());
        }
        for (i, p) in along.iter().enumerate() {
            println!("  {:3}% through a phrase   {}", i * 10 + 5, p.show());
        }
        for (name, set) in ["before a pause inside", "before the last pause"]
            .iter()
            .zip(ending)
        {
            for (i, p) in set.iter().enumerate().rev() {
                println!("  {:4} ms {name:22} {}", (i + 1) * 50, p.show());
            }
        }
    }

    // how long the corpus's sounds really ran, against how long the voice's units for them run: the ratio is what the planner has to supply as stretch, by where a sound sits.
    if args.iter().any(|a| a == "--rhythm") {
        let voice = UnitVoice::parse(&bytes).unwrap();
        let ids: Vec<u8> = names.iter().map(|n| voice.id(n).unwrap()).collect();
        let vowel = |id: u8| {
            phoneme(plain(names[id as usize]))
                .is_some_and(|p| matches!(p.kind, Kind::Vowel | Kind::Diphthong))
        };
        let labels = [
            "unstressed vowel",
            "stressed vowel",
            "last stressed vowel",
            "consonant",
            "vowel of a phrase's last syllable",
            "consonant after a phrase's last vowel",
            "first sound of a phrase",
            "everything",
        ];
        let mut sums = [(0.0f64, 0.0f64); 8];
        for m in measured.iter() {
            let mut j = 0;
            while j < m.sounds.len() {
                if m.sounds[j].id == silence {
                    j += 1;
                    continue;
                }
                let first = j;
                while j < m.sounds.len() && m.sounds[j].id != silence {
                    j += 1;
                }
                let nuclear = (first..j).rev().find(|&i| m.sounds[i].stressed);
                let last_vowel = (first..j).rev().find(|&i| vowel(m.sounds[i].id));
                for i in first..j {
                    let s = &m.sounds[i];
                    let before = if i == first {
                        silence
                    } else {
                        m.sounds[i - 1].id
                    };
                    let after = if i + 1 == j {
                        silence
                    } else {
                        m.sounds[i + 1].id
                    };
                    let entry = voice.pair(ids[before as usize], ids[s.id as usize]).1;
                    let exit = voice.pair(ids[s.id as usize], ids[after as usize]).0;
                    let unit = (entry.len + exit.len) as f64;
                    if unit == 0.0 {
                        continue;
                    }
                    let ratio = (s.frames as f64 / unit).ln();
                    let mut add = |k: usize| {
                        sums[k].0 += ratio;
                        sums[k].1 += 1.0;
                    };
                    add(7);
                    if i == first {
                        add(6);
                    }
                    if Some(i) == last_vowel {
                        add(4);
                    } else if last_vowel.is_some_and(|v| i > v) {
                        add(5);
                    } else if !vowel(s.id) {
                        add(3);
                    } else if Some(i) == nuclear {
                        add(2);
                    } else if s.stressed {
                        add(1);
                    } else {
                        add(0);
                    }
                }
            }
        }
        println!(
            "how long a sound ran, as a multiple of the unit that would say it (geometric mean):"
        );
        for (label, (sum, n)) in labels.iter().zip(sums) {
            println!("  {label:40} {:.2}  (n={n})", (sum / n.max(1.0)).exp());
        }
    }

    if let Some(at) = args.iter().position(|a| a == "--ladder") {
        let voice = UnitVoice::parse(&bytes).unwrap();
        for id in args[at + 2].split(',') {
            let c = clips
                .iter()
                .position(|c| c.id == id)
                .expect("a clip by that id");
            ladder(
                Some(&args[at + 1]),
                &clips[c],
                &measured[c],
                &names,
                silence,
                &voice,
            );
        }
    }

    // held-out sentences said several ways at a level pitch, so a recognizer can be asked which ingredient costs the most. writes the renders and a list of them.
    if let Some(at) = args.iter().position(|a| a == "--probe") {
        let dir = &args[at + 1];
        let count: usize = args[at + 2].parse().unwrap();
        std::fs::create_dir_all(dir).unwrap();
        let voice = UnitVoice::parse(&bytes).unwrap();
        let frame_ms = HOP as f32 / RATE as f32 * 1000.0;
        let level = vec![PitchPoint {
            t: 0.0,
            hz: usual as f32,
        }];
        let steady = Voice {
            jitter: 0.0,
            shimmer: 0.0,
            ..Voice::woman()
        };
        let mut list = String::new();
        for c in (0..clips.len()).filter(|&c| held_out(c)).take(count) {
            let m = &measured[c];
            let (own, _, _) = make(&|other| other == c, 1, 0.0);
            let own = UnitVoice::parse(&own).unwrap();
            let name = |s: &Sound| phoneme(plain(names[s.id as usize])).map_or(SILENCE, |p| p.name);
            // the sentence's sounds on a timeline, each given whatever length `long` says.
            let spans = |long: &dyn Fn(usize, &Sound) -> f32| -> Vec<PhoneSpan> {
                let mut t = 0.0;
                m.sounds
                    .iter()
                    .enumerate()
                    .map(|(j, s)| {
                        let length = long(j, s);
                        t += length;
                        PhoneSpan {
                            name: name(s),
                            start: t - length,
                            end: t,
                            stressed: s.stressed,
                        }
                    })
                    .collect()
            };
            let recorded = |_: usize, s: &Sound| s.frames as f32 * frame_ms;
            let warped = |j: usize, s: &Sound| {
                s.frames as f32
                    * frame_ms
                    * if s.id == silence {
                        1.0
                    } else if j.is_multiple_of(2) {
                        0.7
                    } else {
                        1.35
                    }
            };
            let id = |j: usize| m.sounds.get(j).map_or(silence, |s| s.id);
            let unit_long = |j: usize, s: &Sound| {
                if s.id == silence {
                    return s.frames as f32 * frame_ms;
                }
                let before = if j == 0 { silence } else { id(j - 1) };
                let (entry, exit) = (voice.pair(before, s.id).1, voice.pair(s.id, id(j + 1)).0);
                (entry.len + exit.len) as f32 * frame_ms
            };
            let say = |phones: Vec<PhoneSpan>, units: &UnitVoice| {
                let duration = phones.last().map_or(0.0, |p| p.end);
                let plan = Plan {
                    atoms: Vec::new(),
                    phones,
                    syllables: Vec::new(),
                    pitch: level.clone(),
                    duration,
                };
                render_unit_plan(&plan, &steady, units, RATE, DEFAULT_SEED)
            };
            let mut tube = Tube::new(ORDER, RATE as f32, EMPHASIS as f32, DEFAULT_SEED);
            tube.set_sharpened(0.5, 0.8, 0.0);
            let mut frames_out = vec![0.0f32; (m.frames.len() - 1) * HOP];
            for (i, chunk) in frames_out.chunks_mut(HOP).enumerate() {
                tube.run(
                    &m.frames[i],
                    &m.frames[i + 1],
                    (usual as f32, usual as f32),
                    chunk,
                );
            }
            let [sung_frames, _, sung_units, _] =
                ladder(None, &clips[c], m, &names, silence, &voice);
            for (group, samples) in [
                ("6 own frames, own melody", sung_frames),
                ("7 voice units, own melody", sung_units),
                ("1 own frames", frames_out),
                ("2 own units", say(spans(&recorded), &own)),
                ("3 own units, lengths warped", say(spans(&warped), &own)),
                (
                    "4 voice units, sentence's lengths",
                    say(spans(&recorded), &voice),
                ),
                (
                    "5 voice units, their own lengths",
                    say(spans(&unit_long), &voice),
                ),
            ] {
                let path = format!("{dir}/{}-{}.wav", clips[c].id, &group[..1]);
                std::fs::write(&path, encode_wav(&samples, RATE)).unwrap();
                list.push_str(&format!("{group}\t{path}\t{}\n", clips[c].id));
            }
        }
        std::fs::write(format!("{dir}/list.tsv"), list).unwrap();
    }

    println!(
        "{} of {} possible pairs kept ({} heard at least once), covering {:.2}% of the pairs spoken",
        kept,
        (n - 1) * (n - 1) + 2 * (n - 1),
        heard,
        said as f64 / pairs as f64 * 100.0
    );
    println!(
        "{} frames, {:.1} a unit, {} bytes ({:.0} KB) -> {}",
        frames,
        frames as f64 / kept as f64,
        bytes.len(),
        bytes.len() as f64 / 1024.0,
        args[2]
    );
}
