// words whose spelling does not say how they sound, looked up before the letter rules get a turn. a dictionary is bytes a host hands over, sorted and packed so a word is found in place with nothing copied and nothing built.

use crate::phonemes::phoneme;
use crate::segment::Phone;
use crate::stress::{NONE, STRESSED};
use crate::text::Lang;

const MAGIC: &[u8; 4] = b"VBD1";
const HEADER: usize = 12;
const NAME: usize = 4;

// words between one index entry and the next; a lookup searches the index and then reads at most this many.
const BLOCK: usize = 16;

// the stress a phoneme byte carries above its six bits of name.
const PRIMARY: u8 = 1;
const SECONDARY: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DictionaryError {
    NotADictionary,
    Truncated,
    Malformed,
}

// header, phoneme names, the offset of every sixteenth word, then the words: a length, the letters, a count, and a byte per phoneme.
#[derive(Clone, Copy, Debug)]
pub struct Dictionary<'a> {
    names: &'a [u8],
    index: &'a [u8],
    words: &'a [u8],
    count: usize,
    lang: Lang,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

impl<'a> Dictionary<'a> {
    pub fn parse(bytes: &'a [u8]) -> Result<Dictionary<'a>, DictionaryError> {
        if bytes.len() < 4 || &bytes[..4] != MAGIC {
            return Err(DictionaryError::NotADictionary);
        }
        if bytes.len() < HEADER {
            return Err(DictionaryError::Truncated);
        }
        let names = bytes[4] as usize;
        let count = word(bytes, 8) as usize;
        // the byte after the names says whose words these are; the files before it held a zero there, and were english.
        let lang = match bytes[5] {
            0 => Lang::En,
            1 => Lang::It,
            _ => return Err(DictionaryError::Malformed),
        };
        if names == 0 || names > 64 {
            return Err(DictionaryError::Malformed);
        }
        let index_at = HEADER + names * NAME;
        let words_at = index_at + count.div_ceil(BLOCK) * 4;
        if bytes.len() < words_at {
            return Err(DictionaryError::Truncated);
        }
        let dictionary = Dictionary {
            names: &bytes[HEADER..index_at],
            index: &bytes[index_at..words_at],
            words: &bytes[words_at..],
            count,
            lang,
        };
        // every word is walked once here so that no lookup can run off the end later.
        let mut at = 0;
        for i in 0..count {
            if i % BLOCK == 0 && word(dictionary.index, i / BLOCK * 4) as usize != at {
                return Err(DictionaryError::Malformed);
            }
            let (_, phones, next) = dictionary.entry(at).ok_or(DictionaryError::Truncated)?;
            if phones.iter().any(|&p| (p & 63) as usize >= names) {
                return Err(DictionaryError::Malformed);
            }
            at = next;
        }
        Ok(dictionary)
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    // the word at an offset, its phoneme bytes, and where the next word starts.
    fn entry(&self, at: usize) -> Option<(&'a [u8], &'a [u8], usize)> {
        let letters = *self.words.get(at)? as usize;
        let spelled = self.words.get(at + 1..at + 1 + letters)?;
        let phones = *self.words.get(at + 1 + letters)? as usize;
        let said = self
            .words
            .get(at + 2 + letters..at + 2 + letters + phones)?;
        Some((spelled, said, at + 2 + letters + phones))
    }

    fn block(&self, i: usize) -> usize {
        word(self.index, i * 4) as usize
    }

    // `word` is spelled as text.rs keys it: upper case. a secondary stress is an accent only where the word has no primary.
    pub fn lookup(&self, word: &str) -> Option<Vec<Phone>> {
        let wanted = word.as_bytes();
        let blocks = self.count.div_ceil(BLOCK);
        let (mut low, mut high) = (0, blocks);
        while low < high {
            let mid = (low + high) / 2;
            match self.entry(self.block(mid)) {
                Some((first, _, _)) if first <= wanted => low = mid + 1,
                _ => high = mid,
            }
        }
        let block = low.checked_sub(1)?;
        let mut at = self.block(block);
        for _ in 0..BLOCK.min(self.count - block * BLOCK) {
            let (spelled, said, next) = self.entry(at)?;
            if spelled == wanted {
                let primary = said.iter().any(|&p| p >> 6 == PRIMARY);
                return Some(
                    said.iter()
                        .filter_map(|&p| {
                            let raw = &self.names[(p & 63) as usize * NAME..][..NAME];
                            let len = raw.iter().position(|&b| b == 0).unwrap_or(NAME);
                            let name = phoneme(core::str::from_utf8(&raw[..len]).ok()?)?.name;
                            let accent = p >> 6 == PRIMARY || (p >> 6 == SECONDARY && !primary);
                            Some(Phone {
                                name,
                                long: false,
                                stress: if accent { STRESSED } else { NONE },
                            })
                        })
                        .collect(),
                );
            }
            at = next;
        }
        None
    }

    // the builder's side of the format: `names` are at most four ASCII letters, and each word comes with its phonemes as (index into names, stress digit 0..2).
    pub fn pack(names: &[&str], words: &[(String, Vec<(u8, u8)>)]) -> Vec<u8> {
        Self::pack_for(Lang::En, names, words)
    }

    // the language a dictionary answers for: text in any other walks past it.
    pub fn lang(&self) -> Lang {
        self.lang
    }

    pub fn pack_for(lang: Lang, names: &[&str], words: &[(String, Vec<(u8, u8)>)]) -> Vec<u8> {
        let mut sorted: Vec<&(String, Vec<(u8, u8)>)> = words.iter().collect();
        sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
        sorted.dedup_by(|a, b| a.0 == b.0);
        // a file holds at most 64 names, so it carries only the ones its words say, in the order of `names`.
        let mut used: Vec<u8> = sorted
            .iter()
            .flat_map(|(_, said)| said.iter().map(|&(name, _)| name))
            .collect();
        used.sort_unstable();
        used.dedup();
        let at = |name: u8| used.iter().position(|&u| u == name).unwrap() as u8;
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(used.len() as u8);
        out.extend_from_slice(&[lang as u8, 0, 0]);
        out.extend_from_slice(&(sorted.len() as u32).to_le_bytes());
        for name in used.iter().map(|&u| names[u as usize]) {
            let mut raw = [0u8; NAME];
            raw[..name.len()].copy_from_slice(name.as_bytes());
            out.extend_from_slice(&raw);
        }
        let mut index = Vec::new();
        let mut body = Vec::new();
        for (i, (spelled, said)) in sorted.iter().enumerate() {
            if i % BLOCK == 0 {
                index.extend_from_slice(&(body.len() as u32).to_le_bytes());
            }
            body.push(spelled.len() as u8);
            body.extend_from_slice(spelled.as_bytes());
            body.push(said.len() as u8);
            body.extend(said.iter().map(|&(name, stress)| at(name) | stress << 6));
        }
        out.extend_from_slice(&index);
        out.extend_from_slice(&body);
        out
    }
}
