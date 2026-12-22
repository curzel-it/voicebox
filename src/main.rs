// Render a line to a WAV so a person can hear it.
//
//   voicebox "systems nominal" --voice ai --out out/jx9.wav
//   voicebox "systems nominal" --f0 150 --rate 1.2  # any voice knob, by field name
//   voicebox --all            # every voice saying the same demo lines
//   voicebox "systems nominal" --voice woman --units voices/en-female.vbu --dictionary voices/en.vbd

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use voicebox::{
    encode_wav, render_speech, Dictionary, Lang, Options, Segment, UnitVoice, Voice, VOICE_NAMES,
};

const DEMO: [(&str, &str); 4] = [
    (
        "hull-breach",
        "Hull integrity at thirty percent. Recommend immediate withdrawal.",
    ),
    ("question", "Are you certain you want to do that?"),
    ("ident", "This is J X nine. All systems nominal."),
    ("short", "Watch the heat."),
];

const HULL: &str = "Hull integrity at thirty percent.";

struct Args {
    text: Option<String>,
    flags: Vec<(String, Option<String>)>,
}

impl Args {
    fn parse() -> Self {
        let argv: Vec<String> = std::env::args().skip(1).collect();
        let mut text = None;
        let mut flags = Vec::new();
        let mut i = 0;
        while i < argv.len() {
            if let Some(name) = argv[i].strip_prefix("--") {
                let value = argv.get(i + 1).filter(|v| !v.starts_with("--")).cloned();
                i += 1 + usize::from(value.is_some());
                flags.push((name.to_string(), value));
            } else {
                text.get_or_insert_with(|| argv[i].clone());
                i += 1;
            }
        }
        Args { text, flags }
    }

    fn has(&self, name: &str) -> bool {
        self.flags.iter().any(|(n, _)| n == name)
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, v)| v.as_deref())
    }
}

// a unit voice and a dictionary are files the command line reads; the library is only ever handed their bytes.
fn load(args: &Args, flag: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(path) = args.get(flag) else {
        return Ok(None);
    };
    fs::read(path).map(Some).map_err(|e| format!("{path}: {e}"))
}

fn write(path: &Path, opts: &Options, line: &str) -> std::io::Result<f32> {
    let speech = render_speech(line, opts);
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    fs::write(path, encode_wav(&speech.samples, speech.sample_rate))?;
    Ok(speech.duration)
}

fn run(args: &Args) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let dir = Path::new(args.get("out").unwrap_or("out"));
    let (units, dictionary) = (load(args, "units")?, load(args, "dictionary")?);
    let units = match &units {
        Some(bytes) => Some(UnitVoice::parse(bytes).map_err(|e| format!("--units: {e:?}"))?),
        None => None,
    };
    let dictionary = match &dictionary {
        Some(bytes) => Some(Dictionary::parse(bytes).map_err(|e| format!("--dictionary: {e:?}"))?),
        None => None,
    };
    let with = |voice: Voice| Options {
        units,
        dictionary,
        ..Options::voice(voice)
    };

    if args.has("all") {
        for name in VOICE_NAMES {
            for (slug, line) in DEMO {
                let path = dir.join(format!("{name}-{slug}.wav"));
                let d = write(&path, &with(Voice::named(name)), line).map_err(io)?;
                println!("{}  {d:.2}s  \"{line}\"", path.display());
            }
        }
        println!(
            "\n{} files in {}/",
            VOICE_NAMES.len() * DEMO.len(),
            dir.display()
        );
        return Ok(());
    }

    let text = args.text.clone().unwrap_or_else(|| HULL.to_string());
    let name = args.get("voice").unwrap_or("man");
    let mut opts = with(Voice::named(name));
    opts.lang = Lang::parse(args.get("lang").unwrap_or("en"));
    if let Some(seed) = args.get("seed") {
        opts.seed = seed
            .parse()
            .map_err(|_| format!("--seed {seed} is not a number"))?;
    }
    for (key, value) in &args.flags {
        if matches!(
            key.as_str(),
            "voice" | "lang" | "out" | "seed" | "units" | "dictionary"
        ) {
            continue;
        }
        let value = value.as_deref().unwrap_or("1");
        if !opts.voice.set(key, value) {
            return Err(format!(
                "--{key} {value}: no such voice knob, or not a number"
            ));
        }
    }

    let out = args
        .get("out")
        .map_or_else(|| format!("out/{name}.wav"), str::to_string);
    let speech = render_speech(&text, &opts);
    if let Some(parent) = Path::new(&out).parent() {
        fs::create_dir_all(parent).map_err(io)?;
    }
    fs::write(&out, encode_wav(&speech.samples, speech.sample_rate)).map_err(io)?;

    let phones: Vec<String> = speech
        .segments
        .iter()
        .map(|s| match s {
            Segment::Pause { .. } => "/".to_string(),
            other => other.name().to_string(),
        })
        .collect();
    println!("\"{text}\"");
    println!("  {}", phones.join(" "));
    println!("  {:.2}s  ->  {out}", speech.duration);
    Ok(())
}

fn main() -> ExitCode {
    match run(&Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("voicebox: {e}");
            ExitCode::FAILURE
        }
    }
}
