// the ceiling of the unit voice: a recording measured into frames and played straight back through the lattice, with its own pitch and no joins. if this does not sound like a person, nothing built from the same frames will. every way the tube can be driven is written out side by side, so they can be listened to and scored against the recording.
//
//   cargo run --release --example unit_copy -- <corpus dir> <alignment.txt> <out dir> [clip id ...]

#[allow(dead_code)]
#[path = "support/analysis.rs"]
mod analysis;

use analysis::{
    analyse, band_levels, cycles, pitch_marks, read_alignment, read_wav, residual, voiced_reach,
    EMPHASIS, HOP, ORDER, RATE,
};
use voicebox::{encode_wav, Tube, UnitFrame, DEFAULT_SEED};

const DEFAULT_CLIPS: [&str; 3] = ["LJ001-0002", "LJ010-0042", "LJ025-0076"];

// one way of driving the tube.
struct Drive {
    name: &'static str,
    coded: bool,                // frames through their bytes, or as measured
    smeared: bool,              // a pulse spread by all-pass sections, or a bare spike
    mixed: f32,                 // noise instead of pulses above this many Hz, whatever a frame says
    reach: bool,                // each frame's own say in how far up it is voice
    sharpened: (f32, f32, f32), // post-filter
}

const PLAIN: Drive = Drive {
    name: "",
    coded: true,
    smeared: true,
    mixed: 0.0,
    reach: false,
    sharpened: (0.0, 0.0, 0.0),
};

fn drives() -> Vec<Drive> {
    vec![
        Drive {
            name: "1-measured",
            coded: false,
            ..PLAIN
        },
        Drive {
            name: "2-coded",
            ..PLAIN
        },
        Drive {
            name: "3-bare-spike",
            smeared: false,
            ..PLAIN
        },
        Drive {
            name: "4-mixed",
            mixed: 2500.0,
            ..PLAIN
        },
        Drive {
            name: "5-mixed-sharpened",
            mixed: 2500.0,
            sharpened: (0.5, 0.8, 0.0),
            ..PLAIN
        },
        Drive {
            name: "6-reach",
            reach: true,
            ..PLAIN
        },
        Drive {
            name: "7-reach-capped-2500",
            reach: true,
            mixed: 2500.0,
            ..PLAIN
        },
        Drive {
            name: "8-reach-capped-4000",
            reach: true,
            mixed: 4000.0,
            ..PLAIN
        },
    ]
}

fn render(frames: &[UnitFrame], f0: &[f32], drive: &Drive) -> Vec<f32> {
    let flat: Vec<UnitFrame> = frames
        .iter()
        .map(|f| UnitFrame {
            reach: if drive.reach { f.reach } else { f.voicing },
            ..*f
        })
        .collect();
    let frames = &flat[..];
    let mut tube = Tube::new(ORDER, RATE as f32, EMPHASIS as f32, DEFAULT_SEED);
    tube.set_smeared(drive.smeared);
    tube.set_mixed(drive.mixed);
    tube.set_sharpened(drive.sharpened.0, drive.sharpened.1, drive.sharpened.2);
    let mut out = vec![0.0f32; (frames.len() - 1) * HOP];
    for (i, chunk) in out.chunks_mut(HOP).enumerate() {
        tube.run(&frames[i], &frames[i + 1], (f0[i], f0[i + 1]), chunk);
    }
    out
}

// mean distance in dB between two signals' band levels, over the frames loud enough to matter.
fn distance(original: &[f32], copy: &[f32], frames: usize) -> f64 {
    let (mut sum, mut count) = (0.0, 0usize);
    for f in 2..frames - 2 {
        let (a, b) = (band_levels(original, f * HOP), band_levels(copy, f * HOP));
        if a.iter().cloned().fold(f64::MIN, f64::max) < -30.0 {
            continue;
        }
        let square: f64 = a.iter().zip(&b).map(|(x, y)| (x - y).powi(2)).sum();
        sum += (square / a.len() as f64).sqrt();
        count += 1;
    }
    sum / count.max(1) as f64
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 3 {
        eprintln!("unit_copy <corpus dir> <alignment.txt> <out dir> [clip id ...]");
        std::process::exit(1);
    }
    let wanted: Vec<&str> = if args.len() > 3 {
        args[3..].iter().map(String::as_str).collect()
    } else {
        DEFAULT_CLIPS.to_vec()
    };
    std::fs::create_dir_all(&args[2]).unwrap();

    let clips = read_alignment(&args[1]);
    let taken: Vec<_> = clips
        .iter()
        .filter(|c| wanted.contains(&c.id.as_str()))
        .map(|clip| {
            let (x, rate) = read_wav(&format!("{}/wavs/{}.wav", args[0], clip.id));
            assert_eq!(rate, RATE);
            let mut frames = analyse(&x, clip.f0.len());
            let reach = voiced_reach(&x, &clip.f0);
            for ((frame, &hz), reach) in frames.iter_mut().zip(&clip.f0).zip(reach) {
                frame.voicing = if hz > 0.0 { 1.0 } else { 0.0 };
                frame.reach = reach;
            }
            (clip, x, frames)
        })
        .collect();

    for (clip, x, frames) in &taken {
        let original: Vec<f32> = x.iter().map(|&s| s as f32).collect();
        let voiced: Vec<f32> = frames
            .iter()
            .filter(|f| f.voicing > 0.0)
            .map(|f| f.reach)
            .collect();
        let mut sorted = voiced.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        if !sorted.is_empty() {
            let at = |q: usize| sorted[sorted.len() * q / 100] * RATE as f32 / 2.0;
            println!(
                "{} voiced up to: a tenth of frames under {:.0} Hz, half under {:.0}, nine tenths under {:.0}",
                clip.id,
                at(10),
                at(50),
                at(90)
            );
        }
        let mut bytes = Vec::new();
        for frame in frames {
            frame.encode(ORDER, &mut bytes);
        }
        let coded: Vec<UnitFrame> = bytes
            .chunks(UnitFrame::size(ORDER))
            .map(|b| UnitFrame::decode(b, ORDER))
            .collect();
        let write = |name: &str, samples: &[f32]| {
            let path = format!("{}/{}-{}.wav", args[2], clip.id, name);
            std::fs::write(&path, encode_wav(samples, RATE)).unwrap();
        };
        write("0-original", &original);
        // the residual is taken from the frames as a voice file would hold them, so what drives the tube is what the tube undoes.
        let left = residual(x, &coded);
        let marks = pitch_marks(&left, &clip.f0);
        for (name, excitation) in [
            ("9-residual-itself", left.clone()),
            (
                "9-residual-cycles",
                cycles(&left, &marks, &clip.f0, DEFAULT_SEED, false),
            ),
            (
                "9-residual-cycles-in-place",
                cycles(&left, &marks, &clip.f0, DEFAULT_SEED, true),
            ),
            // which half of the residual a model of it can least afford to lose: each of these keeps one half real.
            ("9-real-unvoiced-cycles-in-place", {
                let mut e = cycles(&left, &marks, &clip.f0, DEFAULT_SEED, true);
                for (n, slot) in e.iter_mut().enumerate() {
                    if clip.f0[(n + HOP / 2) / HOP] <= 0.0 {
                        *slot = left[n];
                    }
                }
                e
            }),
            ("9-real-voiced-noise-unvoiced", {
                let mut e = cycles(&left, &marks, &clip.f0, DEFAULT_SEED, true);
                for (n, slot) in e.iter_mut().enumerate() {
                    if clip.f0[(n + HOP / 2) / HOP] > 0.0 {
                        *slot = left[n];
                    }
                }
                e
            }),
            ("9-real-unvoiced-pulses", {
                let frames: Vec<UnitFrame> = coded
                    .iter()
                    .map(|f| UnitFrame {
                        reach: f.voicing,
                        ..*f
                    })
                    .collect();
                let mut tube = Tube::new(ORDER, RATE as f32, 0.0, DEFAULT_SEED);
                tube.set_mixed(2500.0);
                let flat = UnitFrame {
                    gain: 1.0,
                    voicing: 1.0,
                    reach: 1.0,
                    ..UnitFrame::SILENT
                };
                let mut e = vec![0.0f32; (frames.len() - 1) * HOP];
                for (i, chunk) in e.chunks_mut(HOP).enumerate() {
                    tube.run(&flat, &flat, (clip.f0[i], clip.f0[i + 1]), chunk);
                }
                for (n, slot) in e.iter_mut().enumerate() {
                    if clip.f0[(n + HOP / 2) / HOP] <= 0.0 {
                        *slot = left[n];
                    }
                }
                e
            }),
        ] {
            let mut tube = Tube::new(ORDER, RATE as f32, EMPHASIS as f32, DEFAULT_SEED);
            let mut copy = vec![0.0f32; (coded.len() - 1) * HOP];
            for (i, chunk) in copy.chunks_mut(HOP).enumerate() {
                tube.run_driven(&coded[i], &coded[i + 1], &excitation[i * HOP..], chunk);
            }
            println!(
                "{} {:22} {:5.2} dB from the original, peak {:.2}, {} pitch marks",
                clip.id,
                name,
                distance(&original, &copy, clip.f0.len()),
                copy.iter().fold(0.0f32, |p, s| p.max(s.abs())),
                marks.len()
            );
            write(name, &copy);
        }
        for drive in drives() {
            let set = if drive.coded { &coded } else { frames };
            let copy = render(set, &clip.f0, &drive);
            println!(
                "{} {:22} {:5.2} dB from the original, peak {:.2}",
                clip.id,
                drive.name,
                distance(&original, &copy, clip.f0.len()),
                copy.iter().fold(0.0f32, |p, s| p.max(s.abs()))
            );
            write(drive.name, &copy);
        }
    }
}
