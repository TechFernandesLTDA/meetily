//! In automatic mode Whisper guesses the language segment by segment, and on short ones it
//! guesses wrong: short Portuguese sentences came out in other languages. The longer segments
//! say which language the meeting is in, and the short ones follow it.

use std::collections::HashMap;
use std::sync::Mutex;

/// Segments shorter than this follow the meeting; longer ones are detected and count.
const SHORT_SECONDS: f64 = 5.0;
/// Speech needed before the meeting is said to have a language.
const ENOUGH_SECONDS: f64 = 15.0;
/// Share of that speech one language must have. A meeting in two languages stays automatic.
const DOMINANT_SHARE: f64 = 0.8;

#[derive(Default)]
struct Heard {
    seconds: HashMap<String, f64>,
}

impl Heard {
    fn add(&mut self, language: &str, seconds: f64) {
        if seconds >= SHORT_SECONDS {
            *self.seconds.entry(language.to_string()).or_default() += seconds;
        }
    }

    fn dominant(&self) -> Option<String> {
        let total: f64 = self.seconds.values().sum();
        if total < ENOUGH_SECONDS {
            return None;
        }
        self.seconds
            .iter()
            .find(|(_, seconds)| **seconds >= total * DOMINANT_SHARE)
            .map(|(language, _)| language.clone())
    }

    /// The language to force on a segment, when the user left the choice automatic.
    fn language_for(&self, preference: Option<&str>, seconds: f64) -> Option<String> {
        let automatic = matches!(preference, None | Some("") | Some("auto"));
        if !automatic || seconds >= SHORT_SECONDS {
            return None;
        }
        self.dominant()
    }
}

static HEARD: std::sync::LazyLock<Mutex<Heard>> = std::sync::LazyLock::new(Default::default);

fn heard_so_far() -> std::sync::MutexGuard<'static, Heard> {
    HEARD.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A new recording knows nothing about its language yet.
pub fn reset() {
    *heard_so_far() = Heard::default();
}

pub fn language_for(preference: Option<&str>, seconds: f64) -> Option<String> {
    heard_so_far().language_for(preference, seconds)
}

/// Counts a segment whose language Whisper detected by itself.
pub fn add(language: &str, seconds: f64) {
    heard_so_far().add(language, seconds);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_segments_follow_the_language_of_the_meeting() {
        let mut heard = Heard::default();
        assert_eq!(heard.language_for(Some("auto"), 1.5), None);
        heard.add("pt", 8.0);
        assert_eq!(heard.language_for(Some("auto"), 1.5), None, "too little speech yet");
        heard.add("pt", 9.0);
        assert_eq!(heard.language_for(Some("auto"), 1.5).as_deref(), Some("pt"));
        assert_eq!(heard.language_for(None, 1.5).as_deref(), Some("pt"));
        // Short guesses do not count: they are the unreliable ones.
        for _ in 0..50 {
            heard.add("de", 1.5);
        }
        assert_eq!(heard.language_for(Some("auto"), 1.5).as_deref(), Some("pt"));
        // Long segments are still detected, so a change of language is noticed.
        assert_eq!(heard.language_for(Some("auto"), 9.0), None);
    }

    #[test]
    fn a_chosen_language_and_a_mixed_meeting_are_left_alone() {
        let mut heard = Heard::default();
        heard.add("pt", 20.0);
        assert_eq!(heard.language_for(Some("en"), 1.0), None);
        assert_eq!(heard.language_for(Some("auto-translate"), 1.0), None);
        heard.add("en", 10.0);
        assert_eq!(heard.language_for(Some("auto"), 1.0), None);
    }
}
