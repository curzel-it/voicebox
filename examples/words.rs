// many lines rendered at once, with what each word was said as, so a recognizer's score for a word can be laid on the sounds and the diphones that said it.
//
//   cargo run --release --example words -- <lines.tsv> <out dir> [--units voices/en-female.vbu] [--dictionary voices/en.vbd] [--seed n]
//
// lines.tsv is "id \t text" a line. writes <out>/<id>.wav and <out>/words.tsv: id, word index, word, phonemes, the diphones that say it, where the word starts and ends and where each of its phonemes starts, in ms.
// a word owns every diphone with half of it inside the word, the ones into and out of it included; "_" is a pause or either end of the line.

use std::fs;
use std::path::Path;

use voicebox::{
    encode_wav, render_speech, Dictionary, Options, Segment, UnitVoice, Voice, DEFAULT_SEED,
    SILENCE,
};

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}

// what a reader would call the words of a line: runs between spaces, without the punctuation around them.
fn spelled(text: &str) -> Vec<String> {
    text.split_whitespace()
        .map(|w| {
            w.trim_matches(|c: char| !c.is_alphanumeric())
                .to_lowercase()
        })
        .filter(|w| !w.is_empty())
        .collect()
}

// the phonemes of each word in order, a pause standing between words as "_".
fn said(segments: &[Segment]) -> (Vec<Vec<&'static str>>, Vec<&'static str>) {
    let mut words: Vec<Vec<&'static str>> = Vec::new();
    let mut stream = vec!["_"];
    let mut open = false;
    for s in segments {
        match s {
            Segment::Phone { name, .. } => {
                if !open {
                    words.push(Vec::new());
                    open = true;
                }
                words.last_mut().unwrap().push(name);
                stream.push(name);
            }
            Segment::Pause { .. } => {
                open = false;
                if stream.last() != Some(&"_") {
                    stream.push("_");
                }
            }
            Segment::Boundary => open = false,
        }
    }
    if stream.last() != Some(&"_") {
        stream.push("_");
    }
    (words, stream)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("words <lines.tsv> <out dir> [--units <vbu>] [--dictionary <vbd>]");
        std::process::exit(1);
    }
    let read = |name: &str| flag(&args, name).map(|p| fs::read(p).expect("a readable file"));
    let (units, dictionary) = (read("--units"), read("--dictionary"));
    let opts = Options {
        units: units
            .as_deref()
            .map(|b| UnitVoice::parse(b).expect("a unit voice")),
        dictionary: dictionary
            .as_deref()
            .map(|b| Dictionary::parse(b).expect("a dictionary")),
        seed: flag(&args, "--seed").map_or(DEFAULT_SEED, |s| s.parse().expect("a number")),
        ..Options::voice(Voice::woman())
    };
    let out = Path::new(&args[1]);
    fs::create_dir_all(out).unwrap();

    let mut table = String::new();
    let (mut lines, mut skipped) = (0, 0);
    for line in fs::read_to_string(&args[0]).unwrap().lines() {
        let Some((id, text)) = line.split_once('\t') else {
            continue;
        };
        let speech = render_speech(text, &opts);
        fs::write(
            out.join(format!("{id}.wav")),
            encode_wav(&speech.samples, speech.sample_rate),
        )
        .unwrap();
        let (words, stream) = said(&speech.segments);
        let names = spelled(text);
        if words.len() != names.len() {
            skipped += 1;
            eprintln!(
                "{id}: {} words written, {} said - left out",
                names.len(),
                words.len()
            );
            continue;
        }
        lines += 1;
        let spans: Vec<_> = speech
            .plan
            .phones
            .iter()
            .filter(|p| p.name != SILENCE)
            .collect();
        // stream position of each word's first phoneme, counting the pauses that stand between words; and its first span.
        let (mut at, mut span) = (1, 0);
        for (w, (phones, name)) in words.iter().zip(&names).enumerate() {
            if stream[at] == "_" {
                at += 1;
            }
            let pairs: Vec<String> = (at..at + phones.len() + 1)
                .map(|k| format!("{}-{}", stream[k - 1], stream[k]))
                .collect();
            let own = &spans[span..span + phones.len()];
            let (start, end) = (own[0].start, own[own.len() - 1].end);
            let starts: Vec<String> = own.iter().map(|p| format!("{:.0}", p.start)).collect();
            table.push_str(&format!(
                "{id}\t{w}\t{name}\t{}\t{}\t{start:.0}\t{end:.0}\t{}\n",
                phones.join(" "),
                pairs.join(" "),
                starts.join(" ")
            ));
            at += phones.len();
            span += phones.len();
        }
    }
    fs::write(out.join("words.tsv"), table).unwrap();
    println!("{lines} lines in {}, {skipped} left out", out.display());
}
