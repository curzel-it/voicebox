// titles written short, said whole: the dot of `Dr. Smith` ends no sentence. only before a capitalised name, because `Mulholland Dr.` is a street and does end one.

use crate::text::Lang;

fn titles(lang: Lang) -> &'static [(&'static str, &'static str)] {
    match lang {
        Lang::En => &[
            ("DR", "Doctor"),
            ("MR", "Mister"),
            ("MRS", "Missiz"),
            ("MS", "Miz"),
            ("PROF", "Professor"),
            ("ST", "Saint"),
        ],
        Lang::It => &[
            ("DR", "Dottor"),
            ("DOTT", "Dottor"),
            ("SIG", "Signor"),
            ("PROF", "Professor"),
        ],
    }
}

// `keep` says which words a host spells out for itself; those are left as written.
pub fn expand_titles(text: &str, lang: Lang, keep: impl Fn(&str) -> bool) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(dot) = rest.find('.') {
        let (before, after) = (&rest[..dot], &rest[dot + 1..]);
        let start = before
            .rfind(|c: char| !c.is_alphanumeric() && c != '\'' && c != '\u{2019}')
            .map_or(0, |i| {
                i + before[i..].chars().next().map_or(1, char::len_utf8)
            });
        let short = &before[start..];
        // a dot straight before this one, as in `U.S. St.`, is no trouble: `short` starts after it.
        let name = after.trim_start();
        let named = name.len() < after.len() && name.chars().next().is_some_and(char::is_uppercase);
        let key = short.to_uppercase();
        let title = titles(lang)
            .iter()
            .find(|(t, _)| named && *t == key && !keep(&key));
        match title {
            Some((_, whole)) => {
                out.push_str(&before[..start]);
                // capitals mean a shout, so they are kept only where the line had them.
                if short == key {
                    out.push_str(&whole.to_uppercase());
                } else {
                    out.push_str(whole);
                }
            }
            None => out.push_str(&rest[..=dot]),
        }
        rest = after;
    }
    out.push_str(rest);
    out
}
