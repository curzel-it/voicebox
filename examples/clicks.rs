// find the clicks, the way an ear finds them: a click is a sudden rise in energy across the whole spectrum at once, so this is an onset detector of the kind used to find drum hits. a plosive burst is correctly one too, which is what --ablate is for - the detector says where to look, a person says what is wrong.
//
//   cargo run --release --example clicks                 report transients in a line
//   cargo run --release --example clicks -- --ablate     render the line with one feature removed at a time
//   cargo run --release --example clicks -- --sweep      the same line at five release levels
//   cargo run --release --example clicks -- --character  the release, four ways

use std::collections::BTreeMap;
use std::f32::consts::PI;
use std::fs;

use voicebox::{
    encode_wav, plan_utterance, render_speech, render_utterance, text_to_segments, AtomKind, Lang,
    Options, Plan, Voice, DEFAULT_SEED,
};

const SR: u32 = 44_100;

// six bands, logarithmically spaced, covering everything that carries speech.
const BANDS: [f32; 6] = [250.0, 550.0, 1100.0, 2200.0, 4400.0, 8000.0];

// digital silence divided into gives an infinite rise that means nothing, so everything under FLOOR counts as the same quiet.
const FLOOR: f32 = 1e-4; // -80 dBFS

fn bandpass(buf: &[f32], freq: f32, sr: f32, q: f32) -> Vec<f32> {
    let w0 = 2.0 * PI * freq / sr;
    let alpha = w0.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let (b0, b2, a1, a2) = (
        alpha / a0,
        -alpha / a0,
        -2.0 * w0.cos() / a0,
        (1.0 - alpha) / a0,
    );
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    buf.iter()
        .map(|&x| {
            let y = b0 * x + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

// rectify and smooth. slower than a pitch period, or this follows individual glottal pulses; 5ms still catches a 9ms burst.
fn envelope(buf: &[f32], sr: f32, tau_ms: f32) -> Vec<f32> {
    let k = 1.0 - (-1000.0 / (tau_ms * sr)).exp();
    let mut v = 0.0f32;
    buf.iter()
        .map(|&x| {
            v += (x.abs() - v) * k;
            v
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Transient {
    ms: usize,
    wide: usize,
    rise: f32,
}

// how many bands jumped at once, and by how much, at 2ms resolution.
fn transients(buf: &[f32], sr: u32) -> Vec<Transient> {
    let srf = sr as f32;
    let hop = (sr as usize / 1000) * 2;
    let envs: Vec<Vec<f32>> = BANDS
        .iter()
        .map(|&f| envelope(&bandpass(buf, f, srf, 1.4), srf, 5.0))
        .collect();
    let frames = (buf.len() / hop).saturating_sub(1);
    let mut hits = Vec::new();
    for n in 1..frames {
        let (mut rise, mut wide) = (0.0f32, 0);
        for e in &envs {
            let a = e[(n - 1) * hop].max(FLOOR);
            let b = e[n * hop].max(FLOOR);
            let db = 20.0 * (b / a).log10();
            if db > 6.0 {
                wide += 1;
                rise += db;
            }
        }
        // broadband means most of the spectrum moved together: five of six is a tick, two or three is a vowel arriving.
        if wide >= 5 {
            hits.push(Transient {
                ms: n * 2,
                wide,
                rise,
            });
        }
    }
    // collapse runs into one event each.
    let mut events: Vec<Transient> = Vec::new();
    for t in hits {
        match events.last_mut() {
            Some(last) if t.ms - last.ms < 20 => {
                if t.rise > last.rise {
                    *last = t;
                }
            }
            _ => events.push(t),
        }
    }
    events
}

fn kind_name(k: AtomKind) -> &'static str {
    match k {
        AtomKind::Silence => "silence",
        AtomKind::Voice => "voice",
        AtomKind::Nasal => "nasal",
        AtomKind::Aspirate => "aspirate",
        AtomKind::Fric => "fric",
        AtomKind::Burst => "burst",
    }
}

fn plan_of(line: &str, v: &Voice) -> Plan {
    plan_utterance(&text_to_segments(line, Lang::En, &Default::default()), v)
}

fn write(name: &str, buf: &[f32]) -> String {
    fs::create_dir_all("out/clicks").expect("out/clicks");
    let path = format!("out/clicks/{name}.wav");
    fs::write(&path, encode_wav(buf, SR)).expect("write wav");
    path
}

fn report(line: &str) {
    let r = render_speech(
        line,
        &Options {
            sample_rate: SR,
            ..Options::default()
        },
    );
    let events = transients(&r.samples, SR);
    println!("\"{line}\"\n");
    println!("BROADBAND TRANSIENTS: {}", events.len());
    let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
    for e in &events {
        let ms = e.ms as f32;
        let k = r
            .plan
            .atoms
            .iter()
            .find(|x| ms >= x.start - 4.0 && ms < x.end + 4.0)
            .map_or("-", |a| kind_name(a.kind));
        println!(
            "  @{:>5}ms  {}/6 bands, +{:.0}dB total   in {k}",
            e.ms, e.wide, e.rise
        );
        *kinds.entry(k).or_default() += 1;
    }
    let by: Vec<String> = kinds.iter().map(|(k, n)| format!("{k} {n}")).collect();
    println!("\n  by atom: {}", by.join(", "));
}

type Edit = fn(&mut Plan);

fn each(p: &mut Plan, kind: AtomKind, f: impl Fn(&mut voicebox::Atom)) {
    p.atoms.iter_mut().filter(|a| a.kind == kind).for_each(f);
}

const ABLATIONS: [(&str, Edit); 7] = [
    ("00-asis", |_| {}),
    ("01-no-bursts", |p| each(p, AtomKind::Burst, |a| a.af = 0.0)),
    ("02-no-aspiration", |p| {
        each(p, AtomKind::Aspirate, |a| a.ah = 0.0)
    }),
    ("03-no-voicebar", |p| {
        each(p, AtomKind::Silence, |a| a.av = 0.0)
    }),
    ("04-no-frication", |p| {
        each(p, AtomKind::Fric, |a| a.af = 0.0)
    }),
    // closures kept open: the voice never stops, so every amplitude gate in the line disappears.
    ("05-no-closures", |p| {
        each(p, AtomKind::Silence, |a| {
            if a.end - a.start < 120.0 {
                a.av = 1.0
            }
        })
    }),
    // nothing but the voiced source: every noise event in the line silenced at once.
    ("06-voiced-only", |p| {
        for a in p
            .atoms
            .iter_mut()
            .filter(|a| !matches!(a.kind, AtomKind::Voice | AtomKind::Nasal))
        {
            a.af = 0.0;
            a.ah = 0.0;
        }
    }),
];

fn ablate(line: &str) {
    let v = Voice::man();
    println!("\"{line}\"\n");
    println!("name                 transients   file");
    for (name, edit) in ABLATIONS {
        let mut plan = plan_of(line, &v);
        edit(&mut plan);
        let buf = render_utterance(&plan, &v, SR, DEFAULT_SEED);
        let n = transients(&buf, SR).len();
        println!("  {name:<18} {n:>6}   {}", write(name, &buf));
    }
    println!("\n  Listen down the list. The one where the ticking stops names the cause.");
}

// how hard the consonants hit, swept: whether a burst reads as a /t/ or as a tick is a question about loudness that measurement cannot settle on its own.
fn sweep(line: &str) {
    println!("\"{line}\"\n");
    println!("burst level        transients   file");
    for scale in [1.0f32, 0.5, 0.25, 0.12, 0.0] {
        let v = Voice {
            burst: scale,
            ..Voice::man()
        };
        let buf = render_utterance(&plan_of(line, &v), &v, SR, DEFAULT_SEED);
        let label = if scale == 1.0 {
            "full".to_string()
        } else if scale > 0.0 {
            format!("{:.0}dB", 20.0 * scale.log10())
        } else {
            "off".to_string()
        };
        let name = format!("burst-{:03}", (scale * 100.0).round() as i32);
        println!(
            "  {label:<16} {:>6}   {}",
            transients(&buf, SR).len(),
            write(&name, &buf)
        );
    }
    println!("\n  Pick the loudest one with no ticking. That number becomes the default.");
}

const VARIANTS: [(&str, Edit); 5] = [
    ("ring-000-none", |p| {
        each(p, AtomKind::Burst, |a| a.af = 0.0)
    }),
    ("ring-100", |_| {}),
    ("ring-050", |p| each(p, AtomKind::Burst, |a| a.af *= 0.5)),
    ("ring-025", |p| each(p, AtomKind::Burst, |a| a.af *= 0.25)),
    // the older release, for reference: long, and out of the mouth rather than into the tract.
    ("hiss-old-style", |p| {
        each(p, AtomKind::Burst, |a| {
            a.back = Some(0.22);
            a.end = a.start + 9.0;
        })
    }),
];

// the release, four ways: a level sweep already answered its question, so this varies what the burst is instead. on a voice with releases on, or there is nothing to vary.
fn character(line: &str) {
    println!("\"{line}\"\n");
    println!("variant             transients   file");
    let v = Voice {
        burst: 1.0,
        ..Voice::man()
    };
    for (name, edit) in VARIANTS {
        let mut plan = plan_of(line, &v);
        edit(&mut plan);
        let buf = render_utterance(&plan, &v, SR, DEFAULT_SEED);
        println!(
            "  {name:<18} {:>6}   {}",
            transients(&buf, SR).len(),
            write(name, &buf)
        );
    }
    println!("\n  ring-000-none is the known-good control. Compare the others against it.");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let line = args
        .iter()
        .find(|a| !a.starts_with("--") && a.contains(' '))
        .map_or("Hull integrity at thirty percent.", |s| s.as_str());
    let has = |f: &str| args.iter().any(|a| a == f);
    if has("--ablate") {
        ablate(line);
    } else if has("--sweep") {
        sweep(line);
    } else if has("--character") {
        character(line);
    } else {
        report(line);
    }
}
