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

/// The words that say what an item is about. Endings of long words are dropped, so "revisar a
/// proposta" matches "revisão da proposta". Names stay whole: "Fernanda" is not "Fernando".
fn keywords(text: &str) -> HashSet<String> {
    const EMPTY: [&str; 40] = [
        "a", "o", "as", "os", "um", "uma", "de", "do", "da", "dos", "das", "em", "no", "na", "nos", "nas", "e", "ou", "que", "com",
        "para", "pra", "pro", "por", "pelo", "pela", "ao", "aos", "se", "ate", "seu", "sua", "the", "to", "of", "and", "for", "in",
        "on", "with",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .enumerate()
        .map(|(position, word)| {
            let plain = fold(word);
            // The first word has a capital anyway. It is taken for a name unless it looks like
            // the action that opens a task ("Enviar", "Revisão").
            let action = position == 0 && (plain.ends_with('r') || plain.ends_with("ao"));
            let name = word.starts_with(char::is_uppercase) && !action;
            if name || plain.chars().count() <= 5 { plain } else { plain.chars().take(5).collect() }
        })
        .filter(|word| !EMPTY.contains(&word.as_str()))
        .collect()
}

/// The same task or decision, told in two parts with other words. One has to say everything the
/// other says: losing a task ("ligar para a Ana", "ligar para o Leo") is worse than showing one twice.
pub fn same_item(a: &str, b: &str) -> bool {
    let (a, b) = (keywords(a), keywords(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    let (short, long) = if a.len() <= b.len() { (&a, &b) } else { (&b, &a) };
    let says_no = |words: &HashSet<String>| ["nao", "nunca", "sem", "not", "no"].iter().any(|word| words.contains(*word));
    short.is_subset(long) && long.len() - short.len() <= 1 && short.len() >= 2 && says_no(short) == says_no(long)
        || short == long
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
        assert!(same_item("Enviar a proposta", "enviar a proposta revisada"));
        assert!(same_item("Revisar o cronograma", "Revisão do cronograma"));
        for (a, b) in [
            ("Ligar para a Ana", "Ligar para o Leo"),
            ("Enviar proposta para o cliente Alfa", "Enviar proposta para o cliente Beta"),
            ("Enviar o contrato para o João", "Enviar o contrato para o Pedro"),
            ("Aprovar o orçamento de marketing", "Não aprovar o orçamento de marketing"),
            ("Ligar para a Fernanda", "Ligar para o Fernando"),
            ("Falar com a Renata", "Falar com o Renato"),
            ("Fernanda assume o projeto", "Fernando assume o projeto"),
            ("Enviar proposta à Marina", "Enviar proposta à Mariana"),
            ("Enviar o contrato", "Enviar o contato"),
            ("", ""),
        ] {
            assert!(!same_item(a, b), "{a} / {b}");
        }
    }
}
