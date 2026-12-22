// the rules the codebase is supposed to hold to, checked by reading the source rather than by trusting anybody to remember them.

use std::fs;
use std::path::Path;

fn library() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut out: Vec<(String, String)> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "rs"))
        .filter(|p| p.file_name().unwrap() != "main.rs")
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                fs::read_to_string(&p).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

// the source with its comments taken out: a comment may name anything.
fn code(text: &str) -> String {
    text.lines()
        .map(|l| l.split("//").next().unwrap())
        .collect::<Vec<_>>()
        .join("\n")
}

fn file(name: &str) -> String {
    library()
        .into_iter()
        .find(|(n, _)| n == name)
        .unwrap_or_else(|| panic!("no src/{name}"))
        .1
}

#[test]
fn every_library_file_is_checked() {
    assert!(library().len() >= 15);
}

// no dependencies, ever: not at runtime, not for tests.
#[test]
fn nothing_is_depended_on() {
    let manifest =
        fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")).unwrap();
    for section in [
        "[dependencies]",
        "[dev-dependencies]",
        "[build-dependencies]",
    ] {
        if let Some(at) = manifest.find(section) {
            let body = manifest[at + section.len()..].split("\n[").next().unwrap();
            assert!(
                body.lines()
                    .all(|l| l.trim().is_empty() || l.trim().starts_with('#')),
                "{section} is empty"
            );
        }
    }
}

// the library is a pure function of text: no clock, no files, no network, no threads, no environment, no randomness but its own seeded stream.
#[test]
fn the_library_touches_nothing_outside_itself() {
    let banned = [
        "std::fs",
        "std::net",
        "std::thread",
        "std::time",
        "std::env",
        "std::process",
        "SystemTime",
        "Instant::",
        "unsafe",
    ];
    for (name, text) in library() {
        for b in banned {
            assert!(!text.contains(b), "src/{name} names {b}");
        }
    }
}

// the embedded targets have a single-precision FPU and emulate doubles in software. the generator's one division is the exception, done once per draw.
#[test]
fn the_library_runs_in_single_precision() {
    for (name, text) in library() {
        let doubles = text.matches("f64").count();
        let allowed = if name == "rng.rs" { 2 } else { 0 };
        assert!(doubles <= allowed, "src/{name} uses f64 {doubles} times");
    }
}

// one feature one file, checked the only way it can be: the public face defines nothing of its own.
#[test]
fn lib_only_re_exports() {
    for line in code(&file("lib.rs")).lines() {
        let l = line.trim_start().trim_start_matches("pub ");
        for item in [
            "fn ",
            "struct ",
            "enum ",
            "const ",
            "static ",
            "impl ",
            "type ",
            "trait ",
            "macro_rules!",
        ] {
            assert!(!l.starts_with(item), "lib.rs defines something: {line}");
        }
    }
}

// the synthesizer is the hot path, and a stray allocation per sample would show.
#[test]
fn the_sample_loop_allocates_nothing() {
    let synth = file("synth.rs");
    let from = synth
        .find("for (i, sample) in out.iter_mut().enumerate()")
        .expect("the sample loop");
    let body = &synth[from..from + synth[from..].find("\n    normalize(").unwrap()];
    for alloc in [
        "vec!", "Vec::", ".collect", ".to_vec", "Box::", "String", "format!",
    ] {
        assert!(
            !body.contains(alloc),
            "the sample loop allocates with {alloc}"
        );
    }
}

// the unit voice has two hot paths, the tube's loop per sample and the stream's step per block, and neither may allocate either.
#[test]
fn the_unit_loops_allocate_nothing() {
    let synth = file("unit_synth.rs");
    for (opens, closes) in [
        (
            "for (at, sample) in out.iter_mut().enumerate() {",
            "\n        }\n    }\n}",
        ),
        ("fn glide(&mut self) -> Glide {", "\n    }\n}"),
    ] {
        let from = synth.find(opens).expect("the loop");
        let body = &synth[from..from + synth[from..].find(closes).expect("its end")];
        for word in [
            "vec!", "Vec::", ".collect", ".to_vec", "Box::", "String", "format!", ".push(",
        ] {
            assert!(!body.contains(word), "a unit loop reaches for {word}");
        }
    }
}

// a voice is a row of numbers: nothing downstream of voices.rs asks who is speaking.
#[test]
fn nothing_branches_on_who_is_speaking() {
    for (name, text) in library() {
        if name == "voices.rs" {
            continue;
        }
        for who in ["\"man\"", "\"woman\"", "\"ai\"", ".label"] {
            assert!(
                !text.contains(who),
                "src/{name} asks who is speaking ({who})"
            );
        }
    }
}

// text knows about letters, and nothing below text.rs does.
#[test]
fn only_the_front_ends_have_heard_of_spelling() {
    for name in ["prosody.rs", "synth.rs", "unit_synth.rs", "unit_voice.rs"] {
        let text = code(&file(name));
        for word in ["english", "italian", "text::", "lexicon"] {
            assert!(!text.contains(word), "src/{name} reaches for {word}");
        }
    }
}

fn repo(path: &str) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .unwrap_or_else(|_| panic!("no {path}"))
}

// every word in `text` that starts with `prefix` and runs on in identifier characters.
fn names(text: &str, prefix: &str) -> std::collections::BTreeSet<String> {
    text.match_indices(prefix)
        .filter(|(at, _)| {
            !text[..*at]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() || c == '_')
        })
        .map(|(at, _)| {
            text[at..]
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect::<String>()
        })
        .filter(|n| n.len() > prefix.len())
        .collect()
}

// the C door is written once in Rust and declared by hand everywhere else: the header declares every vb_* the door has and nothing it lacks, and the JavaScript calls nothing it lacks.
#[test]
fn every_platform_sees_the_same_door() {
    let door = repo("platforms/ffi/src/lib.rs");
    let exported: std::collections::BTreeSet<String> = door
        .lines()
        .filter(|l| l.contains("extern \"C\" fn vb_"))
        .flat_map(|l| names(l, "vb_"))
        .collect();
    assert!(exported.len() >= 15, "{exported:?}");
    let header = names(&repo("platforms/apple/include/VoiceBoxFFI/voicebox.h"), "vb_");
    let header: std::collections::BTreeSet<String> =
        header.into_iter().filter(|n| n != "vb_host").collect();
    assert_eq!(header, exported, "voicebox.h and platforms/ffi differ");
    for called in names(&repo("web/voicebox.js"), "vb_") {
        assert!(
            exported.contains(&called),
            "voicebox.js calls {called}, which the door lacks"
        );
    }
    let kmp = repo("platforms/kmp/voicebox/src/iosMain/kotlin/it/curzel/voicebox/Engine.ios.kt");
    for called in names(&kmp, "vb_").into_iter().filter(|n| n != "vb_host") {
        assert!(
            exported.contains(&called),
            "the KMP iOS engine calls {called}, which the door lacks"
        );
    }
}

// the JNI glue and its Kotlin half name the same methods.
#[test]
fn the_jni_glue_and_native_kt_agree() {
    let glue: std::collections::BTreeSet<String> = names(
        &repo("platforms/android/jni/src/lib.rs"),
        "Java_it_curzel_voicebox_Native_",
    )
    .into_iter()
    .map(|n| {
        n.trim_start_matches("Java_it_curzel_voicebox_Native_")
            .to_string()
    })
    .collect();
    let kotlin: std::collections::BTreeSet<String> =
        repo("platforms/android/voicebox/src/native/kotlin/it/curzel/voicebox/Native.kt")
            .lines()
            .filter_map(|l| l.split("external fun ").nth(1))
            .map(|l| l.split('(').next().unwrap().to_string())
            .collect();
    assert_eq!(glue, kotlin);
}

// every voice in voices/ is a pack on every platform, byte for byte: tools/voice-packs.sh writes them.
#[test]
fn every_voice_is_a_pack_everywhere() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let pascal = |slug: &str| -> String {
        slug.split('-')
            .map(|w| w[..1].to_uppercase() + &w[1..])
            .collect()
    };
    let package = repo("platforms/apple/Package.swift");
    let settings = repo("platforms/android/settings.gradle.kts");
    let mut packs = 0;
    for entry in fs::read_dir(root.join("voices")).unwrap() {
        let path = entry.unwrap().path();
        let ext = path
            .extension()
            .map_or(String::new(), |e| e.to_string_lossy().into_owned());
        if ext != "vbu" && ext != "vbd" {
            continue;
        }
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        let base = path.file_stem().unwrap().to_string_lossy().into_owned();
        let slug = if ext == "vbd" {
            format!("{base}-dictionary")
        } else {
            base
        };
        let name = pascal(&slug);
        let bytes = fs::read(&path).unwrap();
        let apple = root.join(format!("platforms/apple/Sources/VoiceBox{name}/{file}"));
        let android = root.join(format!(
            "platforms/android/voice-{slug}/src/main/assets/voicebox/{file}"
        ));
        for copy in [apple, android] {
            assert_eq!(
                fs::read(&copy).ok().as_ref(),
                Some(&bytes),
                "{} is missing or stale: run tools/voice-packs.sh",
                copy.display()
            );
        }
        assert!(
            package.contains(&format!("\"VoiceBox{name}\"")),
            "Package.swift lacks VoiceBox{name}"
        );
        assert!(
            settings.contains(&format!("\":voice-{slug}\"")),
            "settings.gradle.kts lacks :voice-{slug}"
        );
        packs += 1;
    }
    assert!(packs >= 5);
}

// the version lives in Cargo.toml; the crates and the package beside it carry the same one.
#[test]
fn every_package_carries_the_one_version() {
    let version = |text: &str, key: &str| -> String {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(key))
            .map(|v| {
                v.trim_matches(|c: char| c == '"' || c == ',' || c == ' ')
                    .to_string()
            })
            .unwrap()
    };
    let ours = version(&repo("Cargo.toml"), "version = ");
    assert_eq!(
        version(&repo("platforms/ffi/Cargo.toml"), "version = "),
        ours
    );
    assert_eq!(
        version(&repo("platforms/android/jni/Cargo.toml"), "version = "),
        ours
    );
    assert_eq!(version(&repo("package.json"), "\"version\": "), ours);
}

// the one dependency in the repository is the JNI glue's, and the door depends on nothing but the library.
#[test]
fn the_door_depends_on_nothing_but_the_library() {
    let door = repo("platforms/ffi/Cargo.toml");
    let deps = door
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .split("\n[")
        .next()
        .unwrap();
    let lines: Vec<&str> = deps
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    assert_eq!(lines, ["voicebox = { path = \"../..\" }"]);
}
