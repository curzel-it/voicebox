// what pronunciation hands to timing: a flat list, where a break is a segment like any other that simply makes no sound.

#[derive(Clone, Debug, PartialEq)]
pub enum Segment {
    // a phoneme, by its name in phonemes.rs
    Phone {
        name: &'static str,
        stress: u8,
        long: bool,
        emphatic: bool,
    },
    // a pause, and what the pitch should do arriving at it: one of "." "!" "?" "," ""
    Pause {
        dur: f32,
        cadence: &'static str,
    },
    // a word boundary; no time of its own
    Boundary,
}

impl Segment {
    pub fn phone(name: &'static str, stress: u8) -> Self {
        Segment::Phone {
            name,
            stress,
            long: false,
            emphatic: false,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Segment::Phone { name, .. } => name,
            Segment::Pause { .. } => "_",
            Segment::Boundary => "|",
        }
    }

    pub fn stress(&self) -> u8 {
        match self {
            Segment::Phone { stress, .. } => *stress,
            _ => 0,
        }
    }
}

// what a front end gives back for one word, before stress is decided.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Phone {
    pub name: &'static str,
    pub long: bool,
    pub stress: u8,
}

impl Phone {
    pub fn plain(name: &'static str) -> Self {
        Phone {
            name,
            long: false,
            stress: 0,
        }
    }
}

// a space-separated rule output, read into names out of the inventory.
pub fn phones(spelled: &str) -> impl Iterator<Item = &'static str> + '_ {
    spelled
        .split(' ')
        .filter(|p| !p.is_empty())
        .filter_map(|p| crate::phonemes::phoneme(p).map(|q| q.name))
}
