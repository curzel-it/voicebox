// titles written short: said whole, with no stop after them, and only where a name follows.

use std::collections::HashMap;

use voicebox::{text_to_segments, Lang, Segment};

fn say(text: &str, lang: Lang) -> Vec<Segment> {
    text_to_segments(text, lang, &HashMap::new())
}

fn pauses(segments: &[Segment]) -> usize {
    segments
        .iter()
        .filter(|s| matches!(s, Segment::Pause { .. }))
        .count()
}

#[test]
fn a_title_before_a_name_is_the_whole_word() {
    for (short, whole) in [
        ("Dr. Smith is in.", "Doctor Smith is in."),
        ("I saw Mr. Jones.", "I saw Mister Jones."),
        ("(Prof. Lee)", "(Professor Lee)"),
        ("St. John", "Saint John"),
        ("DR. SMITH", "DOCTOR SMITH"),
        ("Dr. Smith and Mr. Jones", "Doctor Smith and Mister Jones"),
    ] {
        assert_eq!(say(short, Lang::En), say(whole, Lang::En), "{short}");
    }
    assert_eq!(
        say("Il dott. Rossi e il sig. Bianchi.", Lang::It),
        say("Il dottor Rossi e il signor Bianchi.", Lang::It)
    );
}

#[test]
fn a_dot_that_ends_something_still_does() {
    assert_eq!(pauses(&say("He is in. Smith is out.", Lang::En)), 2);
    assert_eq!(pauses(&say("Mulholland Dr.", Lang::En)), 1);
    assert_eq!(pauses(&say("Mulholland Dr. is long.", Lang::En)), 2);
    assert_eq!(pauses(&say("Perché no? È vero. Sì…", Lang::It)), 3);
}

#[test]
fn a_hosts_own_title_wins() {
    let mine = HashMap::from([("dr".to_string(), "D R AY1 V".to_string())]);
    let said = text_to_segments("Dr. Smith", Lang::En, &mine);
    assert_eq!(said[3].name(), "V");
}
