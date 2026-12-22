// the three levels of prominence a segment can carry: text.rs and lexicon.rs assign them, prosody.rs turns them into length and pitch.
pub const NONE: u8 = 0;
pub const STRESSED: u8 = 1;
pub const NUCLEAR: u8 = 2; // the last stressed syllable before a break; the sentence turns here
