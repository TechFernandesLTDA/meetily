//! The local model often writes the same task twice: in the tasks table and again
//! as a "decision". In a comparison with synthetic meetings most of the extra lines
//! under "Decisões" were those repeats.

use crate::organize::text::fold;

/// Words that turn a task into a sentence without adding a fact.
const FILLER: [&str; 30] = [
    "que", "para", "com", "por", "uma", "dos", "das", "nos", "nas", "ate", "ficou", "fica", "ficara", "vai", "vao",
    "ira", "sera", "responsavel", "definido", "decidido", "decidiu", "deve", "devera", "foi", "the", "and", "will",
    "should", "responsible", "decided",
];

fn words(text: &str) -> Vec<String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.len() >= 3 || word.chars().all(|c| c.is_ascii_digit()) && !word.is_empty())
        .filter(|word| !FILLER.contains(word))
        .map(str::to_string)
        .collect()
}

/// "enviar" and "enviara" are the same word here; numbers have to be equal.
fn same_word(a: &str, b: &str) -> bool {
    a == b || (a.len() >= 5 && b.len() >= 5 && a.bytes().take(5).eq(b.bytes().take(5)))
}

/// The section a heading line opens: "## Decisões", "**Tarefas**", "**Action Items:**".
fn heading(line: &str) -> Option<String> {
    let line = line.trim();
    let bold = line.len() > 4 && line.starts_with("**") && line.trim_end_matches(':').ends_with("**");
    if !line.starts_with('#') && !bold {
        return None;
    }
    Some(fold(line.trim_matches(|c: char| matches!(c, '#' | '*' | ':' | ' '))))
}

fn bullet(line: &str) -> Option<&str> {
    let line = line.trim_start();
    if let Some(rest) = ["- ", "* ", "• "].iter().find_map(|mark| line.strip_prefix(mark)) {
        return Some(rest);
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    (digits > 0).then(|| line[digits..].strip_prefix(". ")).flatten()
}

struct Task {
    owner: Vec<String>,
    what: Vec<String>,
}

fn tasks(lines: &[&str]) -> Vec<Task> {
    let mut inside = false;
    let mut body = false;
    let mut found = Vec::new();
    for line in lines {
        if let Some(name) = heading(line) {
            inside = name == "tarefas" || name == "action items";
            body = false;
            continue;
        }
        let line = line.trim();
        if !inside || !line.starts_with('|') {
            continue;
        }
        if line.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
            body = true;
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').collect();
        if body && cells.len() >= 2 {
            let what = format!("{} {}", cells[1], cells.get(2).unwrap_or(&""));
            found.push(Task { owner: words(cells[0]), what: words(&what) });
        }
    }
    found
}

/// The decision names the owner of a task and says little besides what the task says.
fn repeats(decision: &str, task: &Task) -> bool {
    let words = words(decision);
    let Some(first_name) = task.owner.first() else { return false };
    if !words.contains(first_name) {
        return false;
    }
    let rest: Vec<&String> = words.iter().filter(|word| !task.owner.contains(word)).collect();
    let shared = rest.iter().filter(|word| task.what.iter().any(|other| same_word(word, other))).count();
    shared >= 2 && shared * 10 >= rest.len() * 7
}

/// Removes from "Decisões" the lines that only repeat a row of "Tarefas". A decision
/// that does not name who does it stays: it may be the decision itself.
pub(crate) fn drop_tasks_from_decisions(markdown: &str) -> String {
    let lines: Vec<&str> = markdown.split('\n').collect();
    let tasks = tasks(&lines);
    if tasks.is_empty() {
        return markdown.to_string();
    }
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        out.push(line.to_string());
        index += 1;
        let Some(name) = heading(line).filter(|name| name == "decisoes" || name == "key decisions") else {
            continue;
        };
        let end = lines[index..].iter().position(|line| heading(line).is_some()).map_or(lines.len(), |at| index + at);
        let section = &lines[index..end];
        let repeated = |line: &&str| bullet(line).is_some_and(|text| tasks.iter().any(|task| repeats(text, task)));
        let kept: Vec<&str> = section.iter().copied().filter(|line| !repeated(line)).collect();
        if kept.len() < section.len() && !kept.iter().any(|line| !line.trim().is_empty()) {
            out.push(String::new());
            out.push(if name == "decisoes" { "Nada registrado nesta seção." } else { "None noted in this section." }.to_string());
            out.push(String::new());
        } else {
            out.extend(kept.iter().map(|line| line.to_string()));
        }
        index = end;
    }
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::drop_tasks_from_decisions;

    const TASKS: &str = "**Tarefas**\n\n| **Responsável** | Tarefa | Prazo |\n| --- | --- | --- |\n| Marina | Enviar a proposta ao cliente | sexta-feira |\n| Caio | Revisar o orçamento de 3 mil | terça |\n";

    #[test]
    fn a_task_written_again_as_a_decision_is_removed() {
        let text = format!(
            "**Decisões**\n\n- Publicar o cardápio novo na sexta-feira.\n- Marina vai enviar a proposta ao cliente até sexta-feira.\n- Caio ficou responsável por revisar o orçamento até terça.\n- Marina aprovou o aumento do preço do almoço.\n\n{TASKS}"
        );
        let expected = format!("**Decisões**\n\n- Publicar o cardápio novo na sexta-feira.\n- Marina aprovou o aumento do preço do almoço.\n\n{TASKS}");
        assert_eq!(drop_tasks_from_decisions(&text), expected);
    }

    #[test]
    fn an_emptied_section_says_so_and_other_text_is_left_alone() {
        let text = format!("## Decisões\n- Caio vai revisar o orçamento de 3 mil.\n{TASKS}");
        assert_eq!(drop_tasks_from_decisions(&text), format!("## Decisões\n\nNada registrado nesta seção.\n\n{TASKS}"));
        let without_table = "**Decisões**\n- Marina vai enviar a proposta.\n";
        assert_eq!(drop_tasks_from_decisions(without_table), without_table);
    }

    /// Shows what would leave saved model outputs (one JSON per line, field "texto"):
    /// `MEETILY_SUMMARIES=base.jsonl cargo test --lib measure_decision_filter -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn measure_decision_filter() {
        let file = std::fs::read_to_string(std::env::var("MEETILY_SUMMARIES").unwrap()).unwrap();
        for line in file.lines() {
            let entry: serde_json::Value = serde_json::from_str(line).unwrap();
            let before = entry["texto"].as_str().unwrap();
            let after = drop_tasks_from_decisions(before);
            let kept: Vec<&str> = after.lines().collect();
            for removed in before.lines().filter(|line| !kept.contains(line)) {
                println!("{}\t{removed}", entry["id"].as_str().unwrap_or_default());
            }
        }
    }
}
