//! Long meetings are read in parts. Sending only the beginning and the end dropped what was
//! agreed in the middle: in sample meetings of about an hour, 2 of every 3 tasks.

use std::collections::HashSet;

use crate::organize::text::fold;

/// About 5 thousand tokens: fits the context of any local model with room for the answer.
pub const PART_CHARS: usize = 20_000;
/// Lines repeated at the start of the next part, so a question keeps its answer.
const OVERLAP_LINES: usize = 6;
const MAX_NAME_CHARS: usize = 40;

/// "Ana Lima: bom dia" → "Ana Lima". The transcript writes the name only when the voice changes.
fn speaker_of(line: &str) -> Option<&str> {
    let (name, _) = line.split_once(": ")?;
    let is_name = name.chars().count() <= MAX_NAME_CHARS
        && name.split_whitespace().count() <= 4
        && name.chars().next().is_some_and(char::is_uppercase)
        && name.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '\'' | '.'));
    is_name.then_some(name)
}

/// Splits at line breaks, in parts of at most about `max_chars`. Every part starts by saying
/// who is speaking.
pub fn split(transcript: &str, max_chars: usize) -> Vec<String> {
    if transcript.chars().count() <= max_chars {
        return vec![transcript.to_string()];
    }
    let lines: Vec<&str> = transcript.lines().collect();
    let mut speakers: Vec<Option<&str>> = Vec::with_capacity(lines.len());
    for line in &lines {
        speakers.push(speaker_of(line).or_else(|| speakers.last().copied().flatten()));
    }
    let mut parts = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let mut size = 0;
        let mut end = start;
        while end < lines.len() && (end == start || size + lines[end].chars().count() < max_chars) {
            size += lines[end].chars().count() + 1;
            end += 1;
        }
        let mut part = String::with_capacity(size + MAX_NAME_CHARS);
        if speaker_of(lines[start]).is_none() {
            if let Some(name) = speakers[start] {
                part.push_str(name);
                part.push_str(": ");
            }
        }
        part.push_str(&lines[start..end].join("\n"));
        parts.push(part);
        if end == lines.len() {
            break;
        }
        // Always moves forward, even when a single line fills the part.
        start = end.saturating_sub(OVERLAP_LINES).max(start + 1);
    }
    parts
}

/// Word beginnings that carry meaning, so "enviar a proposta" matches "envio da proposta".
fn stems(text: &str) -> HashSet<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() > 3 || word.chars().any(|c| c.is_ascii_digit()))
        .map(|word| word.chars().take(4).collect())
        .collect()
}

/// The same task or decision, told in two parts with other words.
pub fn same_item(a: &str, b: &str) -> bool {
    let (a, b) = (stems(a), stems(b));
    if a.is_empty() || b.is_empty() {
        return a == b;
    }
    let shared = a.intersection(&b).count() as f32;
    shared / (a.len() + b.len()) as f32 * 2.0 >= 0.75
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_meeting_stays_whole() {
        assert_eq!(split("Ana: oi\nBia: olá", PART_CHARS), vec!["Ana: oi\nBia: olá".to_string()]);
    }

    #[test]
    fn no_line_is_lost_and_every_part_says_who_speaks() {
        let lines: Vec<String> = (0..400)
            .map(|i| if i % 7 == 0 { format!("Pessoa {}: fala número {i} da reunião", i % 3 + 1) } else { format!("fala número {i} da reunião") })
            .collect();
        let parts = split(&lines.join("\n"), 2_000);
        assert!(parts.len() > 4);
        for part in &parts {
            assert!(part.starts_with("Pessoa "), "{}", &part[..30]);
            assert!(part.chars().count() <= 2_100);
        }
        for i in 0..400 {
            assert!(parts.iter().any(|part| part.contains(&format!("número {i} "))), "{i}");
        }
    }

    #[test]
    fn a_huge_line_does_not_stop_the_split() {
        let text = format!("Ana: {}\nBia: fim", "a ".repeat(3_000));
        let parts = split(&text, 1_000);
        assert!(parts.last().unwrap().contains("fim"));
    }

    #[test]
    fn the_same_item_is_recognized_in_other_words() {
        assert!(same_item("Enviar a proposta revisada", "enviar proposta revisada"));
        assert!(!same_item("Enviar a proposta revisada", "Enviar o contrato revisado"));
        assert!(!same_item("Pagar a parcela 2", "Pagar a parcela 3"));
        assert!(!same_item("Revisar o cronograma", "Atualizar a planilha de custos"));
    }
}
