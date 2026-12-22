// the words the letter rules get wrong, packed for a small device: every word of a pronouncing dictionary is put through the rules, the ones that come out right are dropped, and of the rest the commonest are kept until the budget is spent.
//
//   cargo run --release --example dictionary -- <cmudict.dict> <out.vbd> <text to count words in> [more text ...] [--budget 65536]
//   cargo run --release --example dictionary -- <words.tsv> <out.vbd> <word counts> --lang it --counts
//
// the texts only say how common a word is; any plain text will do, and what is counted is every run of letters and apostrophes. with --counts each line is a word and how often it is seen.
// an italian list is `word<TAB>the word with its accent`, è ò open, é ó closed, one accent on the stress: `notte	nòtte`. the rules say the accented form, so the list needs no phoneme names.

use std::collections::HashMap;

use voicebox::{text_to_segments, Dictionary, Lang, Segment, PHONEMES};

// what the rules make of a word on its own: names, and which of them carries the stress.
fn by_rule(word: &str, lang: Lang) -> (Vec<&'static str>, Option<usize>) {
    let segments = text_to_segments(word, lang, &HashMap::new());
    let phones: Vec<&Segment> = segments
        .iter()
        .filter(|s| matches!(s, Segment::Phone { .. }))
        .collect();
    (
        phones.iter().map(|s| s.name()).collect(),
        phones.iter().position(|s| s.stress() != 0),
    )
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let budget: usize = args
        .iter()
        .position(|a| a == "--budget")
        .map_or(65_536, |i| args[i + 1].parse().expect("a number of bytes"));
    let lang = match args
        .iter()
        .position(|a| a == "--lang")
        .map(|i| args[i + 1].as_str())
    {
        None | Some("en") => Lang::En,
        Some("it") => Lang::It,
        Some(other) => panic!("--lang {other}: en or it"),
    };
    let counts = args.iter().any(|a| a == "--counts");
    let texts: Vec<&String> = args
        .iter()
        .skip(2)
        .take_while(|a| !a.starts_with("--"))
        .collect();
    if texts.is_empty() {
        eprintln!("dictionary <cmudict.dict> <out.vbd> <text> [more text ...] [--budget 65536]");
        std::process::exit(1);
    }

    let names: Vec<&str> = PHONEMES.iter().map(|p| p.name).collect();
    let id = |name: &str| names.iter().position(|&n| n == name).map(|i| i as u8);

    // the dictionary writes a schwa as an unstressed AH; the synthesizer has a phoneme for it.
    let mut said: HashMap<String, Vec<(u8, u8)>> = HashMap::new();
    for line in std::fs::read_to_string(&args[0]).unwrap().lines() {
        if lang == Lang::It {
            let Some((word, marked)) = line.split_once('\t') else {
                continue;
            };
            // a word the rules leave unstressed is a function word, and in a sentence it has neither stress nor an open vowel.
            if by_rule(word, Lang::It).1.is_none() {
                continue;
            }
            let (ruled, accent) = by_rule(marked, Lang::It);
            let phones: Vec<(u8, u8)> = ruled
                .iter()
                .enumerate()
                .map(|(k, n)| (id(n).unwrap(), u8::from(Some(k) == accent)))
                .collect();
            if !phones.is_empty() && phones.len() < 256 && word.len() < 256 {
                said.insert(word.to_uppercase(), phones);
            }
            continue;
        }
        let line = line.split('#').next().unwrap();
        let mut parts = line.split_whitespace();
        let Some(word) = parts.next() else { continue };
        if word.contains('(') || !word.bytes().all(|b| b.is_ascii_alphabetic() || b == b'\'') {
            continue;
        }
        let phones: Option<Vec<(u8, u8)>> = parts
            .map(|p| {
                let (name, digit) = match p.as_bytes().last() {
                    Some(d @ b'0'..=b'2') => (&p[..p.len() - 1], d - b'0'),
                    _ => (p, 0),
                };
                let name = if name == "AH" && digit == 0 {
                    "AX"
                } else {
                    name
                };
                id(name).map(|i| (i, digit))
            })
            .collect();
        if let Some(phones) = phones.filter(|p| !p.is_empty() && p.len() < 256 && word.len() < 256)
        {
            said.insert(word.to_uppercase(), phones);
        }
    }

    let mut common: HashMap<String, usize> = HashMap::new();
    for path in texts {
        let text = std::fs::read_to_string(path).unwrap().to_uppercase();
        if counts {
            for line in text.lines() {
                if let Some((word, n)) = line.split_once(char::is_whitespace) {
                    *common.entry(word.to_string()).or_default() += n.trim().parse().unwrap_or(1);
                }
            }
            continue;
        }
        let letter = |c: char| c.is_ascii_alphabetic() || (lang == Lang::It && c.is_alphabetic());
        for word in text.split(|c: char| !(letter(c) || c == '\'')) {
            let word = word.trim_matches('\'');
            if !word.is_empty() {
                *common.entry(word.to_string()).or_default() += 1;
            }
        }
    }
    let running: usize = common.values().sum();

    // a word the rules get right - the same sounds, the stress on the same one - needs no entry.
    let (mut right, mut unknown) = (0usize, 0usize);
    let mut wrong: Vec<(&String, usize)> = Vec::new();
    for (word, &count) in &common {
        let Some(phones) = said.get(word) else {
            unknown += count;
            continue;
        };
        let (ruled, accent) = by_rule(word, lang);
        let same_sounds = ruled.len() == phones.len()
            && ruled
                .iter()
                .zip(phones)
                .all(|(r, p)| *r == names[p.0 as usize]);
        let primary = phones.iter().position(|p| p.1 == 1);
        let single = phones.iter().filter(|p| p.1 != 0).count() <= 1 && ruled.len() <= 3;
        if same_sounds && (accent == primary || accent.is_none() || single) {
            right += count;
        } else {
            wrong.push((word, count));
        }
    }
    wrong.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));

    let mut kept: Vec<(String, Vec<(u8, u8)>)> = Vec::new();
    let (mut fixed, mut size) = (0usize, 0usize);
    for (word, count) in &wrong {
        let cost = 2 + word.len() + said[*word].len();
        if size + cost + 4 > budget.saturating_sub(12 + names.len() * 4 + kept.len() / 4) {
            break;
        }
        size += cost;
        fixed += count;
        kept.push(((*word).clone(), said[*word].clone()));
    }
    let bytes = Dictionary::pack_for(lang, &names, &kept);
    Dictionary::parse(&bytes).expect("a dictionary that reads back");
    std::fs::write(&args[1], &bytes).unwrap();

    let share = |n: usize| n as f64 / running as f64 * 100.0;
    let missed: usize = wrong.iter().map(|w| w.1).sum::<usize>() - fixed;
    println!("{running} running words, {} different", common.len());
    println!("  {:5.1}%  the rules already say right", share(right));
    println!(
        "  {:5.1}%  put right by the {} words kept",
        share(fixed),
        kept.len()
    );
    println!(
        "  {:5.1}%  still wrong ({} words left out)",
        share(missed),
        wrong.len() - kept.len()
    );
    println!(
        "  {:5.1}%  not in the pronouncing dictionary",
        share(unknown)
    );
    println!(
        "{} bytes ({:.0} KB) -> {}",
        bytes.len(),
        bytes.len() as f64 / 1024.0,
        args[1]
    );
}
