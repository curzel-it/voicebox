// the inventory: every sound this synthesizer can make, as a row of numbers. names are ARPABET, so a better front end than english.rs can be dropped in without this file moving.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Vowel,
    Diphthong,
    Plosive,
    Fricative,
    Nasal,
    Glide,
    Silence,
}

pub type Formants = [f32; 3];

// F4/F5 colour a voice rather than name a vowel, so they sit still while F1..F3 do the talking.
pub const F4: f32 = 3300.0;
pub const F5: f32 = 3850.0;
pub const B4: f32 = 250.0;
pub const B5: f32 = 300.0;

// where a consonant drags the formants of the vowel beside it. the ear reads place of articulation from that bend, not from the burst.
const LABIAL: Formants = [400.0, 800.0, 2200.0];
const ALVEOLAR: Formants = [400.0, 1700.0, 2600.0];
const VELAR: Formants = [400.0, 2100.0, 2500.0];
const DENTAL: Formants = [400.0, 1600.0, 2500.0];
const POSTALVEOLAR: Formants = [400.0, 1900.0, 2600.0];

#[derive(Clone, Copy, Debug)]
pub struct Phoneme {
    pub name: &'static str,
    pub kind: Kind,
    pub f: Option<Formants>,
    pub to: Option<Formants>, // where a diphthong arrives
    pub dur: f32,             // ms at normal rate, before prosody stretches it
    pub nz: f32,              // nasal zero
    pub np: f32,              // nasal pole
    pub ff: f32,              // frication centre
    pub bf: f32,              // frication bandwidth
    pub amp: f32,             // frication level, measured
    pub voiced: bool,
    pub aspirate: bool,
    pub burst: f32, // release centre
    pub bb: f32,    // release bandwidth
    pub bamp: f32,  // release level, measured
    pub vot: f32,   // ms of aspiration after the closure
    pub after: Option<&'static str>,
}

const BASE: Phoneme = Phoneme {
    name: "",
    kind: Kind::Silence,
    f: None,
    to: None,
    dur: 0.0,
    nz: 0.0,
    np: 0.0,
    ff: 0.0,
    bf: 0.0,
    amp: 0.0,
    voiced: false,
    aspirate: false,
    burst: 0.0,
    bb: 0.0,
    bamp: 0.0,
    vot: 0.0,
    after: None,
};

const fn vowel(name: &'static str, f: Formants, dur: f32) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Vowel,
        f: Some(f),
        dur,
        ..BASE
    }
}

const fn diphthong(name: &'static str, f: Formants, to: Formants, dur: f32) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Diphthong,
        f: Some(f),
        to: Some(to),
        dur,
        ..BASE
    }
}

const fn nasal(name: &'static str, f: Formants, nz: f32, dur: f32) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Nasal,
        f: Some(f),
        nz,
        np: 270.0,
        dur,
        ..BASE
    }
}

const fn glide(name: &'static str, f: Formants, dur: f32) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Glide,
        f: Some(f),
        dur,
        ..BASE
    }
}

// ff/bf are the noise band, centre and bandwidth. amp is measured, not chosen: change a bandwidth or the frication gain in synth.rs and they all have to be measured again.
const fn fricative(
    name: &'static str,
    f: Formants,
    ff: f32,
    bf: f32,
    amp: f32,
    voiced: bool,
    dur: f32,
) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Fricative,
        f: Some(f),
        ff,
        bf,
        amp,
        voiced,
        dur,
        ..BASE
    }
}

// vot is the only thing separating B from P in most positions. bamp is measured like a fricative's amp.
#[allow(clippy::too_many_arguments)]
const fn plosive(
    name: &'static str,
    f: Formants,
    burst: f32,
    bb: f32,
    bamp: f32,
    voiced: bool,
    vot: f32,
    dur: f32,
) -> Phoneme {
    Phoneme {
        name,
        kind: Kind::Plosive,
        f: Some(f),
        burst,
        bb,
        bamp,
        voiced,
        vot,
        dur,
        ..BASE
    }
}

// f is Peterson-Barney for an adult male, scaled per voice by tract in voices.rs.
pub static PHONEMES: &[Phoneme] = &[
    vowel("IY", [270.0, 2290.0, 3010.0], 115.0), // beat
    vowel("IH", [390.0, 1990.0, 2550.0], 85.0),  // bit
    vowel("EH", [530.0, 1840.0, 2480.0], 95.0),  // bet
    vowel("AE", [660.0, 1720.0, 2410.0], 125.0), // bat
    vowel("AA", [730.0, 1090.0, 2440.0], 125.0), // father
    vowel("AO", [570.0, 840.0, 2410.0], 120.0),  // bought
    vowel("UH", [440.0, 1020.0, 2240.0], 85.0),  // book
    vowel("UW", [300.0, 870.0, 2240.0], 115.0),  // boot
    vowel("AH", [640.0, 1190.0, 2390.0], 90.0),  // but
    vowel("ER", [490.0, 1350.0, 1690.0], 120.0), // bird
    vowel("AX", [500.0, 1500.0, 2500.0], 60.0),  // about (schwa)
    // one segment that moves; `to` is where it arrives.
    diphthong(
        "EY",
        [530.0, 1840.0, 2480.0],
        [330.0, 2200.0, 2900.0],
        155.0,
    ), // bait
    diphthong(
        "AY",
        [730.0, 1090.0, 2440.0],
        [330.0, 2200.0, 2900.0],
        175.0,
    ), // bite
    diphthong("OY", [570.0, 840.0, 2410.0], [330.0, 2200.0, 2900.0], 185.0), // boy
    diphthong("OW", [570.0, 900.0, 2410.0], [320.0, 800.0, 2240.0], 155.0),  // boat
    diphthong("AW", [730.0, 1090.0, 2440.0], [350.0, 850.0, 2240.0], 175.0), // bout
    // mouth shut, sound out through the nose: where the zero sits is what tells M from N.
    nasal("M", [250.0, 1100.0, 2300.0], 750.0, 75.0),
    nasal("N", [250.0, 1700.0, 2600.0], 1450.0, 70.0),
    nasal("NG", [250.0, 2300.0, 2750.0], 1900.0, 80.0),
    // vowels in all but name, said too fast to be a syllable.
    glide("L", [380.0, 880.0, 2575.0], 65.0),
    glide("R", [310.0, 1060.0, 1380.0], 75.0), // the low F3 IS the R
    glide("W", [290.0, 610.0, 2150.0], 60.0),
    glide("Y", [260.0, 2070.0, 3020.0], 55.0),
    fricative("S", ALVEOLAR, 5500.0, 1400.0, 0.303, false, 110.0),
    fricative("Z", ALVEOLAR, 5200.0, 1400.0, 0.127, true, 90.0),
    fricative("SH", POSTALVEOLAR, 2900.0, 1100.0, 0.32, false, 120.0),
    fricative("ZH", POSTALVEOLAR, 2800.0, 1100.0, 0.139, true, 95.0),
    fricative("F", LABIAL, 4000.0, 3500.0, 0.072, false, 100.0),
    fricative("V", LABIAL, 3800.0, 3500.0, 0.029, true, 75.0),
    fricative("TH", DENTAL, 4400.0, 3800.0, 0.059, false, 95.0),
    fricative("DH", DENTAL, 4200.0, 3800.0, 0.025, true, 70.0),
    // H is the next vowel whispered: prosody.rs gives it that vowel's formants and blows air through them.
    Phoneme {
        name: "HH",
        kind: Kind::Fricative,
        amp: 0.18,
        aspirate: true,
        dur: 70.0,
        ..BASE
    },
    plosive("P", LABIAL, 900.0, 1200.0, 0.358, false, 55.0, 70.0),
    plosive("B", LABIAL, 800.0, 1000.0, 0.168, true, 10.0, 60.0),
    plosive("T", ALVEOLAR, 4000.0, 1600.0, 1.183, false, 60.0, 70.0),
    plosive("D", ALVEOLAR, 3800.0, 1500.0, 0.477, true, 12.0, 60.0),
    plosive("K", VELAR, 2200.0, 1000.0, 0.39, false, 65.0, 75.0),
    plosive("G", VELAR, 2000.0, 900.0, 0.201, true, 15.0, 60.0),
    // a stop that opens into a fricative rather than into a vowel: one segment, two halves.
    Phoneme {
        after: Some("SH"),
        ..plosive("CH", POSTALVEOLAR, 2900.0, 1100.0, 0.494, false, 20.0, 75.0)
    },
    Phoneme {
        after: Some("ZH"),
        ..plosive("JH", POSTALVEOLAR, 2800.0, 1100.0, 0.335, true, 10.0, 70.0)
    },
    // what italian has and english does not. closed E and O beside the open EH and AO; a doubled consonant, which is not a single one held but a mouth shut properly, so a voice cut from recordings needs its own; gn, gl and the two z.
    vowel("E", [400.0, 2050.0, 2650.0], 100.0),
    vowel("O", [430.0, 760.0, 2400.0], 105.0),
    Phoneme {
        name: "PP",
        dur: 140.0,
        ..plosive("P", LABIAL, 900.0, 1200.0, 0.358, false, 20.0, 70.0)
    },
    Phoneme {
        name: "BB",
        dur: 140.0,
        ..plosive("B", LABIAL, 800.0, 1000.0, 0.168, true, 10.0, 60.0)
    },
    Phoneme {
        name: "TT",
        dur: 140.0,
        ..plosive("T", ALVEOLAR, 4000.0, 1600.0, 1.183, false, 20.0, 70.0)
    },
    Phoneme {
        name: "DD",
        dur: 140.0,
        ..plosive("D", ALVEOLAR, 3800.0, 1500.0, 0.477, true, 12.0, 60.0)
    },
    Phoneme {
        name: "KK",
        dur: 140.0,
        ..plosive("K", VELAR, 2200.0, 1000.0, 0.39, false, 20.0, 75.0)
    },
    Phoneme {
        name: "GG",
        dur: 140.0,
        ..plosive("G", VELAR, 2000.0, 900.0, 0.201, true, 15.0, 60.0)
    },
    Phoneme {
        name: "SS",
        dur: 180.0,
        ..fricative("S", ALVEOLAR, 5500.0, 1400.0, 0.303, false, 110.0)
    },
    Phoneme {
        name: "SSH",
        dur: 180.0,
        ..fricative("SH", POSTALVEOLAR, 2900.0, 1100.0, 0.32, false, 120.0)
    },
    Phoneme {
        name: "FF",
        dur: 180.0,
        ..fricative("F", LABIAL, 4000.0, 3500.0, 0.072, false, 100.0)
    },
    Phoneme {
        name: "VV",
        dur: 180.0,
        ..fricative("V", LABIAL, 3800.0, 3500.0, 0.045, true, 75.0)
    },
    Phoneme {
        name: "ZZ",
        dur: 180.0,
        ..fricative("Z", ALVEOLAR, 5200.0, 1400.0, 0.127, true, 90.0)
    },
    Phoneme {
        name: "MM",
        dur: 140.0,
        ..nasal("M", [250.0, 1100.0, 2300.0], 750.0, 75.0)
    },
    Phoneme {
        name: "NN",
        dur: 140.0,
        ..nasal("N", [250.0, 1700.0, 2600.0], 1450.0, 70.0)
    },
    nasal("NJ", [250.0, 2200.0, 2850.0], 1800.0, 120.0),
    Phoneme {
        name: "LL",
        dur: 130.0,
        ..glide("L", [380.0, 880.0, 2575.0], 65.0)
    },
    Phoneme {
        name: "RR",
        dur: 140.0,
        ..glide("R", [310.0, 1060.0, 1380.0], 75.0)
    },
    glide("LJ", [300.0, 2100.0, 2800.0], 120.0),
    Phoneme {
        name: "CCH",
        after: Some("SH"),
        dur: 150.0,
        ..plosive("CH", POSTALVEOLAR, 2900.0, 1100.0, 0.494, false, 20.0, 75.0)
    },
    Phoneme {
        name: "JJH",
        after: Some("ZH"),
        dur: 140.0,
        ..plosive("JH", POSTALVEOLAR, 2800.0, 1100.0, 0.335, true, 10.0, 70.0)
    },
    Phoneme {
        name: "TS",
        after: Some("S"),
        dur: 75.0,
        ..plosive("T", ALVEOLAR, 4000.0, 1600.0, 1.183, false, 60.0, 70.0)
    },
    Phoneme {
        name: "TTS",
        after: Some("S"),
        dur: 150.0,
        ..plosive("T", ALVEOLAR, 4000.0, 1600.0, 1.183, false, 60.0, 70.0)
    },
    Phoneme {
        name: "DZ",
        after: Some("Z"),
        dur: 70.0,
        ..plosive("D", ALVEOLAR, 3800.0, 1500.0, 0.612, true, 12.0, 60.0)
    },
    Phoneme {
        name: "DDZ",
        after: Some("Z"),
        dur: 140.0,
        ..plosive("D", ALVEOLAR, 3800.0, 1500.0, 0.644, true, 12.0, 60.0)
    },
    Phoneme {
        name: "_",
        kind: Kind::Silence,
        dur: 90.0,
        ..BASE
    },
];

pub fn phoneme(name: &str) -> Option<&'static Phoneme> {
    PHONEMES.iter().find(|p| p.name == name)
}

// the sound to say when a voice has no recording of this one: a double falls back to its single, a closed vowel to the open one.
pub fn kin(name: &str) -> Option<&'static str> {
    Some(match name {
        "E" => "EH",
        "O" => "AO",
        "EH" => "E",
        "AO" => "O",
        "PP" => "P",
        "BB" => "B",
        "TT" => "T",
        "DD" => "D",
        "KK" => "K",
        "GG" => "G",
        "SS" => "S",
        "SSH" => "SH",
        "FF" => "F",
        "VV" => "V",
        "ZZ" => "Z",
        "MM" => "M",
        "NN" | "NJ" => "N",
        "LL" | "LJ" => "L",
        "RR" => "R",
        "CCH" => "CH",
        "JJH" => "JH",
        "TTS" => "TS",
        "TS" => "T",
        "DDZ" => "DZ",
        "DZ" => "D",
        _ => return None,
    })
}

pub fn is_vowel(name: &str) -> bool {
    matches!(phoneme(name), Some(p) if matches!(p.kind, Kind::Vowel | Kind::Diphthong))
}

pub fn is_voiced(name: &str) -> bool {
    match phoneme(name) {
        Some(p) => match p.kind {
            Kind::Vowel | Kind::Diphthong | Kind::Nasal | Kind::Glide => true,
            _ => p.voiced,
        },
        None => false,
    }
}
