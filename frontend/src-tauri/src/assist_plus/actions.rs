#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionItem {
    pub who: String,
    pub what: String,
    pub deadline: Option<String>,
}

#[derive(Debug, Clone, Copy)]
struct TaskTableColumns {
    who: Option<usize>,
    what: usize,
    due: Option<usize>,
}

pub fn parse_action_items(text: &str) -> Vec<ActionItem> {
    let mut items = Vec::new();
    let mut table_cols: Option<TaskTableColumns> = None;
    for raw_line in text.lines() {
        let trimmed = raw_line.trim();
        if trimmed.starts_with('|') && trimmed.contains('|') {
            if let Some(cells) = split_table_row(trimmed) {
                if is_separator_row(&cells) {
                    continue;
                }
                if let Some(cols) = parse_task_table_header(&cells) {
                    table_cols = Some(cols);
                    continue;
                }
                if let Some(cols) = table_cols {
                    if let Some(item) = parse_table_action(&cells, cols) {
                        push_unique(&mut items, item);
                        if items.len() == 12 {
                            break;
                        }
                    }
                    continue;
                }
            }
            // Non-task markdown tables (decisions, risks, blockers, etc.) should not fall into colon heuristics.
            table_cols = None;
            continue;
        }
        table_cols = None;
        let line = trimmed.trim_start_matches(['-', '*', '•']).trim();
        if line.chars().count() < 6 {
            continue;
        }
        let Some(item) = parse_line(line) else { continue };
        push_unique(&mut items, item);
        if items.len() == 12 {
            break;
        }
    }
    items
}

fn push_unique(items: &mut Vec<ActionItem>, item: ActionItem) {
    let exists = items.iter().any(|existing| {
        existing.who.eq_ignore_ascii_case(&item.who) && existing.what.eq_ignore_ascii_case(&item.what)
    });
    if !exists {
        items.push(item);
    }
}

fn clean_cell(cell: &str) -> String {
    cell.trim()
        .trim_matches(['*', '_', '`'])
        .trim()
        .to_string()
}

fn split_table_row(line: &str) -> Option<Vec<String>> {
    let inner = line.strip_prefix('|')?.trim_end();
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    let cells: Vec<String> = inner.split('|').map(clean_cell).collect();
    (cells.len() >= 2).then_some(cells)
}

fn is_separator_row(cells: &[String]) -> bool {
    !cells.is_empty()
        && cells
            .iter()
            .all(|cell| cell.chars().all(|c| matches!(c, '-' | ':' | ' ')))
        && cells.iter().any(|cell| cell.contains('-'))
}

fn parse_task_table_header(cells: &[String]) -> Option<TaskTableColumns> {
    let mut who = None;
    let mut what = None;
    let mut due = None;
    for (index, cell) in cells.iter().enumerate() {
        let key = crate::organize::fold(cell);
        let key = key.trim();
        if who.is_none()
            && matches!(key, "responsavel" | "owner" | "dono" | "assignee" | "quem")
        {
            who = Some(index);
        } else if what.is_none()
            && matches!(
                key,
                "tarefa"
                    | "task"
                    | "action"
                    | "acao"
                    | "acoes"
                    | "actions"
                    | "deliverable"
                    | "entregavel"
                    | "compromisso"
                    | "item de acao"
                    | "action item"
            )
        {
            what = Some(index);
        } else if due.is_none()
            && matches!(
                key,
                "prazo" | "due" | "due date" | "data" | "vencimento" | "eta" | "deadline"
            )
        {
            due = Some(index);
        }
    }
    let what = what?;
    (who.is_some() || due.is_some()).then_some(TaskTableColumns { who, what, due })
}

fn is_placeholder(value: &str) -> bool {
    let folded = crate::organize::fold(value);
    matches!(
        folded.trim(),
        "" | "-" | "—" | "n/a" | "na" | "nenhum" | "nenhuma" | "none" | "tbd" | "a definir" | "sem prazo"
    )
}

fn parse_table_action(cells: &[String], cols: TaskTableColumns) -> Option<ActionItem> {
    let raw_what = cells.get(cols.what)?.trim();
    if is_placeholder(raw_what) {
        return None;
    }
    let who = cols
        .who
        .and_then(|idx| cells.get(idx))
        .map(String::as_str)
        .filter(|value| !is_placeholder(value))
        .unwrap_or("A definir")
        .to_string();
    let deadline = cols
        .due
        .and_then(|idx| cells.get(idx))
        .map(String::as_str)
        .filter(|value| !is_placeholder(value))
        .map(|value| {
            let trimmed = value.trim();
            let stripped = trimmed
                .strip_prefix("até ")
                .or_else(|| trimmed.strip_prefix("Até "))
                .or_else(|| trimmed.strip_prefix("ate "))
                .or_else(|| trimmed.strip_prefix("Ate "))
                .unwrap_or(trimmed);
            stripped.trim().chars().take(40).collect()
        });
    Some(ActionItem {
        who,
        what: raw_what.chars().take(160).collect(),
        deadline,
    })
}

fn parse_line(line: &str) -> Option<ActionItem> {
    let lower = line.to_lowercase();
    let actionable = lower.contains(" vai ")
        || lower.starts_with("vai ")
        || lower.contains(" precisa ")
        || lower.contains(" ficou de ")
        || lower.contains(" até ")
        || lower.contains(" ate ")
        || lower.contains("todo:")
        || lower.starts_with("todo ")
        || lower.contains("ação:")
        || lower.contains("acao:")
        || lower.contains(':');
    if !actionable {
        return None;
    }
    let (who, rest) = if let Some((name, after)) = line.split_once(':') {
        let name = name.trim();
        if name.chars().count() <= 40 && !name.to_lowercase().starts_with("http") {
            (name.to_string(), after.trim().to_string())
        } else {
            (String::new(), line.to_string())
        }
    } else if let Some(index) = lower.find(" vai ") {
        (line[..index].trim().to_string(), line[index + 5..].trim().to_string())
    } else {
        (String::new(), line.to_string())
    };
    if rest.is_empty() {
        return None;
    }
    let deadline = extract_deadline(&rest);
    Some(ActionItem {
        who: if who.is_empty() { "A definir".to_string() } else { who },
        what: rest.chars().take(160).collect(),
        deadline,
    })
}

fn extract_deadline(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    for marker in ["até ", "ate ", "prazo "] {
        if let Some(index) = lower.find(marker) {
            let rest = text[index + marker.len()..].trim();
            let end = rest.find([',', '.']).unwrap_or(rest.len());
            let deadline = rest[..end].trim();
            if !deadline.is_empty() {
                return Some(deadline.chars().take(40).collect());
            }
        }
    }
    None
}

pub fn to_ics(items: &[ActionItem], stamp: &str) -> String {
    let mut body = String::from("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Meetily Live//PT\r\n");
    for (index, item) in items.iter().enumerate() {
        body.push_str("BEGIN:VTODO\r\n");
        body.push_str(&format!("UID:meetily-{stamp}-{index}@local\r\n"));
        body.push_str(&format!("DTSTAMP:{stamp}\r\n"));
        body.push_str(&format!("SUMMARY:{}\r\n", escape(&item.what)));
        body.push_str(&format!(
            "DESCRIPTION:Responsável: {}\r\n",
            escape(&item.who)
        ));
        if item.deadline.is_some() {
            body.push_str("STATUS:NEEDS-ACTION\r\n");
        }
        body.push_str("END:VTODO\r\n");
    }
    body.push_str("END:VCALENDAR\r\n");
    body
}

fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', " ")
        .replace(',', "\\,")
        .replace(';', "\\;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_who_what_and_deadline() {
        let text = "Ana vai enviar a proposta até sexta.\nJoão: revisar o contrato até 20/11\nBom dia a todos";
        let items = parse_action_items(text);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].who, "Ana");
        assert_eq!(items[0].deadline.as_deref(), Some("sexta"));
        assert_eq!(items[1].who, "João");
        assert_eq!(items[1].deadline.as_deref(), Some("20/11"));
    }

    #[test]
    fn parses_markdown_task_tables_and_ignores_other_tables() {
        let text = "\
| Decisão | Horário |
| --- | --- |
| Revisar plano | 10:30 |

| **Deliverable** | **Owner** | **Due Date** |
| --- | --- | --- |
| Enviar proposta | Ana | até 20/11 |
| Enviar proposta | Bruno | sem prazo |
| - | - | - |
";
        let items = parse_action_items(text);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].who, "Ana");
        assert_eq!(items[0].what, "Enviar proposta");
        assert_eq!(items[0].deadline.as_deref(), Some("20/11"));
        assert_eq!(items[1].who, "Bruno");
        assert_eq!(items[1].deadline, None);
    }

    #[test]
    fn ics_is_a_calendar_of_todos() {
        let ics = to_ics(
            &[ActionItem {
                who: "Ana".to_string(),
                what: "enviar a proposta".to_string(),
                deadline: Some("sexta".to_string()),
            }],
            "20261119T010000Z",
        );
        assert!(ics.contains("BEGIN:VTODO"));
        assert!(ics.contains("SUMMARY:enviar a proposta"));
        assert!(ics.contains("END:VCALENDAR"));
    }
}
