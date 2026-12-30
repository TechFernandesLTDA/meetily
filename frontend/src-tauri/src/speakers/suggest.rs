//! Suggests who is who from what people say across the whole conversation.
//! Everything is a suggestion the user confirms: nothing here renames a
//! speaker, and nothing logs transcript content.

use std::collections::{HashMap, HashSet};

use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use tauri::Manager;

use crate::database::repositories::transcript::TranscriptsRepository;

/// One transcript segment in order, as the suggester needs it.
#[derive(Debug, Clone)]
pub struct Turn {
    pub speaker_key: String,
    pub label: String,
    pub text: String,
    /// Segment start time in seconds, when available.
    pub start_time: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct SpeakerNameSuggestion {
    pub speaker_key: String,
    /// Current label, e.g. "Pessoa 2".
    pub label: String,
    pub name: String,
    /// 0.0 to 1.0.
    pub confidence: f32,
    /// Short explanation in pt-BR with strength and evidence summary.
    pub reason: String,
    /// The words that gave the name away, shortened ("…meu nome é Carla e…").
    /// Shown only on this computer, never logged. Empty for elimination.
    pub excerpt: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DismissedSuggestion {
    pub speaker_key: String,
    pub name: String,
}

const NAME: &str = r"(\p{Lu}[\p{L}]{1,19})";

const MIN_CONFIDENCE: f32 = 0.70;
const MIN_MARGIN: f32 = 0.20;
const MAX_ADJACENT_GAP_SECONDS: f64 = 35.0;

const WEIGHT_INTRO_CLEAR: f32 = 0.90;
const WEIGHT_INTRO_WEAK: f32 = 0.55;
const WEIGHT_HANDED_OVER: f32 = 0.55;
const WEIGHT_ADDRESSED: f32 = 0.35;
const WEIGHT_THANKED: f32 = 0.35;
const WEIGHT_PARTICIPANT_BONUS: f32 = 0.15;

const PENALTY_CALLER_NOT_SELF: f32 = 0.60;
const PENALTY_THIRD_PERSON: f32 = 0.50;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Evidence {
    Introduced,
    Thanked,
    Addressed,
    HandedOver,
}

impl Evidence {
    fn bit(self) -> u8 {
        match self {
            Evidence::Introduced => 1 << 0,
            Evidence::Thanked => 1 << 1,
            Evidence::Addressed => 1 << 2,
            Evidence::HandedOver => 1 << 3,
        }
    }
}

const REASON_ONLY_ONE_LEFT: &str = "Provável: é a única pessoa dos participantes que ainda não tem voz";
const REASON_PARTICIPANT_SUFFIX: &str = " · está nos participantes";

static INTRODUCED: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i:meu nome (?:completo )?(?:é|e)|me chamo|aqui (?:é|e) (?:o|a)|aqui quem fala (?:é|e)|meu nome:)\s+{NAME}"
    ))
    .unwrap()
});
static INTRODUCED_WEAK: Lazy<Regex> =
    Lazy::new(|| Regex::new(&format!(r"(?i:\bsou (?:o|a))\s+{NAME}")).unwrap());
static THANKED: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(r"(?i:obrigad[oa]|valeu|agrade[cç]o)[,\s]+{NAME}")).unwrap()
});
static ADDRESSED_AFTER_GREETING: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i:\boi|\bol[aá]|bom dia|boa tarde|boa noite|\bfala|\be a[ií]|vamos l[aá]|tudo bem)[,\s]+{NAME}"
    ))
    .unwrap()
});
static ADDRESSED_QUESTION: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?:^|[.!?]\s+){NAME},\s+(?i:o que|como|voc[eê]|pode|poderia|qual|quer|tem|consegue|me conta|vamos)"
    ))
    .unwrap()
});

/// Giving the floor to someone: "passo a palavra para a Carla", "sua vez, Rui".
static HANDED_OVER: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i:passo a palavra (?:para|pra|pro)|(?:vou )?passar a palavra (?:para|pra|pro)|passo (?:para|pra|pro)|vou passar (?:para|pra|pro)|com a palavra|agora (?:é|e) (?:com )?(?:o|a)|sua vez|tua vez|deixo com|fica com)(?:\s+(?i:o|a))?[,:\s]+{NAME}"
    ))
    .unwrap()
});
/// The same, with the name first: "Carla, com você", "Rui, sua vez".
static HANDED_OVER_NAME_FIRST: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?:^|[.!?]\s+){NAME},\s+(?i:com voc[eê]|contigo|sua vez|tua vez|(?:é|e) com voc[eê]|pode (?:falar|continuar|seguir|come[cç]ar)|fica com voc[eê]|a palavra (?:é|e) sua)"
    ))
    .unwrap()
});

/// Third-person mention ("o Lucas vai entrar", "falei com a Mariana"): whoever
/// speaks that line is NOT that person.
static THIRD_PERSON: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"(?i:\b(?:com o|com a|para o|para a|pelo|pela|do|da|no|na|pro|pra|o|a))\s+{NAME}\b"
    ))
    .unwrap()
});

/// Capitalized words that are not names.
const NOT_NAMES: &[&str] = &[
    "bom", "boa", "bem", "oi", "olá", "ola", "obrigado", "obrigada", "então", "entao", "tudo",
    "você", "voce", "pessoal", "gente", "sim", "não", "nao", "ok", "eu", "ele", "ela", "senhor",
    "senhora", "doutor", "doutora", "dr", "dra", "time", "equipe", "galera", "todos", "todas",
    "claro", "certo", "pois", "mas", "agora", "hoje", "ontem", "amanhã", "amanha", "aqui", "lá",
    "la", "bora", "valeu", "legal", "ótimo", "otimo", "perfeito", "desculpa", "desculpe", "por",
    "para", "com", "que", "como", "quando", "onde", "porque", "sobre", "também", "tambem",
    // Fillers that open a sentence like a vocative ("Olha, você pode…").
    "olha", "beleza", "enfim", "show", "nossa", "cara", "tipo", "veja", "escuta", "opa", "pronto",
    "exato", "isso", "entendi", "bacana", "tranquilo", "massa", "uai", "poxa",
    // What a hand-over phrase can point at besides a person ("passo para a próxima").
    "próxima", "próximo", "proxima", "proximo", "frente", "slide", "pauta", "parte", "etapa",
    "fase", "tela", "vez", "palavra", "deus",
    // Frequent sentence starters wrongly treated as vocatives (defense in depth).
    "consegue", "aí", "ai", "acho",
];

/// Contexto que libera nomes raros/estrangeiros ou ambíguos na regra da porta.
/// Todos os valores são guardados em minúsculas e sem acento (`fold`).
#[derive(Debug, Clone, Default)]
pub struct NameGate {
    participants: HashSet<String>,
    saved_or_glossary: HashSet<String>,
}

fn insert_name_tokens(set: &mut HashSet<String>, entries: &[String]) {
    for raw in entries {
        let folded = fold_name(raw);
        if folded.chars().count() >= 2 {
            set.insert(folded.clone());
        }
        for token in folded.split_whitespace() {
            if token.chars().count() >= 2 {
                set.insert(token.to_string());
            }
        }
    }
}

impl NameGate {
    pub fn from_context(
        participants: &[String],
        saved_voices: &[String],
        glossary: &[String],
    ) -> Self {
        let mut gate = Self::default();
        insert_name_tokens(&mut gate.participants, participants);
        insert_name_tokens(&mut gate.saved_or_glossary, saved_voices);
        insert_name_tokens(&mut gate.saved_or_glossary, glossary);
        gate
    }

    pub fn in_participants(&self, name: &str) -> bool {
        let folded = fold_name(name);
        !folded.is_empty() && self.participants.contains(&folded)
    }

    pub fn in_saved_or_glossary(&self, name: &str) -> bool {
        let folded = fold_name(name);
        !folded.is_empty() && self.saved_or_glossary.contains(&folded)
    }

    /// Regra da porta: só libera uma palavra se estiver no banco do IBGE,
    /// nos participantes/convidados, nas vozes salvas/glossário ou vier de
    /// apresentação clara ("meu nome é X", "me chamo X").
    fn allows(&self, name: &str, from_clear_intro: bool) -> bool {
        from_clear_intro
            || super::br_names::is_known(name)
            || self.in_participants(name)
            || self.in_saved_or_glossary(name)
    }
}

struct VoteEntry {
    display_name: String,
    score: f32,
    penalty: f32,
    strongest_weight: f32,
    excerpt: String,
    has_clear_intro: bool,
    evidence_mask: u8,
    turn_indices: HashSet<usize>,
    intro_count: usize,
    handed_count: usize,
    addressed_count: usize,
    thanked_count: usize,
    /// Distinct turn indices already counted for each evidence kind, so one
    /// line matching two regexes of the same kind only counts once.
    counted_by_kind: HashSet<(usize, u8)>,
}

/// An all-caps word of two or more letters is an acronym ("CPU", "API",
/// "OCI"), not a name.
fn is_acronym(word: &str) -> bool {
    word.chars().filter(|c| c.is_alphabetic()).count() >= 2 && !word.chars().any(|c| c.is_lowercase())
}

fn plausible_name(word: &str) -> bool {
    !is_acronym(word) && !NOT_NAMES.contains(&word.to_lowercase().as_str())
}

/// Names a pattern found, each with the shortened words around the match.
fn names_in<'a>(re: &'a Regex, text: &'a str) -> impl Iterator<Item = (String, String)> + 'a {
    re.captures_iter(text)
        .filter_map(|caps| {
            let whole = caps.get(0)?;
            let name = caps.get(1)?.as_str().to_string();
            Some((name, excerpt(text, whole.start(), whole.end())))
        })
        .filter(|(name, _)| plausible_name(name))
}

/// Characters kept on each side of the match in an excerpt.
const EXCERPT_CONTEXT: usize = 30;

/// The match plus a little context on each side, cut at whole characters and
/// marked with "…" where it was shortened.
fn excerpt(text: &str, start: usize, end: usize) -> String {
    let before: Vec<(usize, char)> = text[..start].char_indices().collect();
    let from = before.len().checked_sub(EXCERPT_CONTEXT).map_or(0, |index| before[index].0);
    let after_end = text[end..]
        .char_indices()
        .nth(EXCERPT_CONTEXT)
        .map_or(text.len(), |(offset, _)| end + offset);
    let mut out = String::new();
    if from > 0 {
        out.push('…');
    }
    out.push_str(text[from..after_end].trim());
    if after_end < text.len() {
        out.push('…');
    }
    out
}

fn within_gap(a: &Turn, b: &Turn) -> bool {
    match (a.start_time, b.start_time) {
        (Some(ta), Some(tb)) => (ta - tb).abs() <= MAX_ADJACENT_GAP_SECONDS,
        _ => true,
    }
}

/// Compares speaker keys; a missing neighbour (no different speaker around)
/// or one too far away in time yields no vote.
fn previous_other(turns: &[Turn], index: usize) -> Option<&Turn> {
    let current = &turns[index];
    turns[..index]
        .iter()
        .rev()
        .find(|t| t.speaker_key != current.speaker_key)
        .filter(|other| within_gap(current, other))
}

fn next_other(turns: &[Turn], index: usize) -> Option<&Turn> {
    let current = &turns[index];
    turns[index + 1..]
        .iter()
        .find(|t| t.speaker_key != current.speaker_key)
        .filter(|other| within_gap(current, other))
}

fn times_pt(count: usize) -> String {
    if count == 1 {
        "1 vez".to_string()
    } else {
        format!("{count} vezes")
    }
}

fn strength_label(score: f32, has_clear_intro: bool) -> &'static str {
    if has_clear_intro && score >= 0.90 {
        "Quase certo"
    } else if score >= 0.75 {
        "Muito provável"
    } else {
        "Provável"
    }
}

fn format_reason(entry: &VoteEntry, score: f32) -> String {
    let mut parts: Vec<String> = Vec::new();
    if entry.intro_count > 0 {
        parts.push("disse o próprio nome".to_string());
    }
    if entry.handed_count > 0 {
        if entry.handed_count == 1 {
            parts.push("recebeu a palavra pelo nome".to_string());
        } else {
            parts.push(format!("recebeu a palavra {}", times_pt(entry.handed_count)));
        }
    }
    if entry.addressed_count > 0 {
        if entry.addressed_count == 1 {
            parts.push("chamado pelo nome e respondeu".to_string());
        } else {
            parts.push(format!(
                "chamado {} pelo nome e respondeu",
                times_pt(entry.addressed_count)
            ));
        }
    }
    if entry.thanked_count > 0 {
        if entry.thanked_count == 1 {
            parts.push("agradecido pelo nome".to_string());
        } else {
            parts.push(format!("agradecido {}", times_pt(entry.thanked_count)));
        }
    }
    let summary = if parts.is_empty() {
        "pistas na conversa".to_string()
    } else {
        parts.join(" e ")
    };
    format!("{}: {summary}", strength_label(score, entry.has_clear_intro))
}

fn is_dismissed_pair(dismissed: &HashSet<(String, String)>, speaker_key: &str, name: &str) -> bool {
    dismissed.contains(&(speaker_key.to_string(), fold_name(name)))
}

fn make_dismissed_set(items: &[DismissedSuggestion]) -> HashSet<(String, String)> {
    items
        .iter()
        .filter(|item| !item.speaker_key.trim().is_empty() && !item.name.trim().is_empty())
        .map(|item| (item.speaker_key.trim().to_string(), fold_name(&item.name)))
        .collect()
}

/// Suggests names for speakers whose label is still the default "Pessoa N".
/// Uses default gate and no dismissed pairs (kept for callers and unit tests).
pub fn suggest(turns: &[Turn], already_named: &dyn Fn(&str) -> bool) -> Vec<SpeakerNameSuggestion> {
    suggest_with_gate(turns, already_named, &NameGate::default())
}

/// Same as `suggest`, applying the name gate with the meeting's participants,
/// saved voices and glossary.
pub fn suggest_with_gate(
    turns: &[Turn],
    already_named: &dyn Fn(&str) -> bool,
    gate: &NameGate,
) -> Vec<SpeakerNameSuggestion> {
    suggest_full(turns, already_named, gate, &HashSet::new())
}

/// Full conversation scoring: sums positive clues and negative counter-clues
/// across the entire meeting, skips dismissed pairs, enforces minimum score
/// (`0.70`), margin over runner-up (`0.20`), and at least two clues in
/// different turns (a clear self-introduction stands on its own).
pub fn suggest_full(
    turns: &[Turn],
    already_named: &dyn Fn(&str) -> bool,
    gate: &NameGate,
    dismissed: &HashSet<(String, String)>,
) -> Vec<SpeakerNameSuggestion> {
    let eligible = |turn: &Turn| {
        turn.label.starts_with("Pessoa")
            && !crate::database::repositories::transcript::is_mic_key(&turn.speaker_key)
            && !already_named(&turn.speaker_key)
    };

    let mut votes: HashMap<(String, String), VoteEntry> = HashMap::new();
    let mut penalties: HashMap<(String, String), f32> = HashMap::new();

    let mut add_penalty = |speaker_key: &str, name: &str, amount: f32| {
        let folded = fold_name(name);
        if folded.is_empty() {
            return;
        }
        let slot = penalties
            .entry((speaker_key.to_string(), folded))
            .or_insert(0.0);
        *slot += amount;
    };

    let mut vote = |turn_index: usize,
                    turn: &Turn,
                    (name, excerpt): (String, String),
                    weight: f32,
                    evidence: Evidence,
                    from_clear_intro: bool| {
        if !eligible(turn) || !gate.allows(&name, from_clear_intro) {
            return;
        }
        let folded = fold_name(&name);
        if folded.is_empty() || dismissed.contains(&(turn.speaker_key.clone(), folded.clone())) {
            return;
        }
        let entry = votes
            .entry((turn.speaker_key.clone(), folded))
            .or_insert_with(|| VoteEntry {
                display_name: name.clone(),
                score: 0.0,
                penalty: 0.0,
                strongest_weight: 0.0,
                excerpt: String::new(),
                has_clear_intro: false,
                evidence_mask: 0,
                turn_indices: HashSet::new(),
                intro_count: 0,
                handed_count: 0,
                addressed_count: 0,
                thanked_count: 0,
                counted_by_kind: HashSet::new(),
            });

        // Deduplicate multiple matches of the same evidence kind within one turn.
        if !entry.counted_by_kind.insert((turn_index, evidence.bit())) {
            if from_clear_intro && !entry.has_clear_intro {
                entry.has_clear_intro = true;
                entry.score += (WEIGHT_INTRO_CLEAR - WEIGHT_INTRO_WEAK).max(0.0);
            }
            return;
        }

        entry.score += weight;
        entry.evidence_mask |= evidence.bit();
        entry.turn_indices.insert(turn_index);
        match evidence {
            Evidence::Introduced => entry.intro_count += 1,
            Evidence::HandedOver => entry.handed_count += 1,
            Evidence::Addressed => entry.addressed_count += 1,
            Evidence::Thanked => entry.thanked_count += 1,
        }
        if from_clear_intro {
            entry.has_clear_intro = true;
        }
        let prefers_accent = !name.is_ascii() && entry.display_name.is_ascii();
        if weight > entry.strongest_weight
            || (weight == entry.strongest_weight && prefers_accent)
        {
            entry.display_name = name;
            entry.strongest_weight = weight;
            entry.excerpt = excerpt;
        }
    };

    for (i, turn) in turns.iter().enumerate() {
        let mut self_intro_names: HashSet<String> = HashSet::new();
        for found in names_in(&INTRODUCED, &turn.text) {
            self_intro_names.insert(fold_name(&found.0));
            vote(i, turn, found, WEIGHT_INTRO_CLEAR, Evidence::Introduced, true);
        }
        for found in names_in(&INTRODUCED_WEAK, &turn.text) {
            self_intro_names.insert(fold_name(&found.0));
            vote(i, turn, found, WEIGHT_INTRO_WEAK, Evidence::Introduced, false);
        }

        // Who calls, thanks or hands the floor to X is NOT X.
        for found in names_in(&THANKED, &turn.text) {
            add_penalty(&turn.speaker_key, &found.0, PENALTY_CALLER_NOT_SELF);
            if let Some(other) = previous_other(turns, i) {
                vote(i, other, found, WEIGHT_THANKED, Evidence::Thanked, false);
            }
        }
        for found in names_in(&ADDRESSED_AFTER_GREETING, &turn.text)
            .chain(names_in(&ADDRESSED_QUESTION, &turn.text))
        {
            add_penalty(&turn.speaker_key, &found.0, PENALTY_CALLER_NOT_SELF);
            if let Some(other) = next_other(turns, i) {
                vote(i, other, found, WEIGHT_ADDRESSED, Evidence::Addressed, false);
            }
        }
        for found in names_in(&HANDED_OVER, &turn.text)
            .chain(names_in(&HANDED_OVER_NAME_FIRST, &turn.text))
        {
            add_penalty(&turn.speaker_key, &found.0, PENALTY_CALLER_NOT_SELF);
            if let Some(other) = next_other(turns, i) {
                vote(i, other, found, WEIGHT_HANDED_OVER, Evidence::HandedOver, false);
            }
        }

        // Third-person mentions ("o Lucas", "a Mariana"): whoever speaks it is NOT that person.
        for (name, _) in names_in(&THIRD_PERSON, &turn.text) {
            let folded = fold_name(&name);
            if !self_intro_names.contains(&folded) && gate.allows(&name, false) {
                add_penalty(&turn.speaker_key, &name, PENALTY_THIRD_PERSON);
            }
        }
    }

    // Apply negative clues and participant bonus (+0.15) before thresholding.
    let mut per_speaker: HashMap<&str, Vec<(&str, f32, &VoteEntry)>> = HashMap::new();
    for ((key, folded), entry) in &mut votes {
        if let Some(penalty) = penalties.get(&(key.clone(), folded.clone())) {
            entry.penalty = *penalty;
        }
        if super::br_names::is_ambiguous(&entry.display_name)
            && !entry.has_clear_intro
            && !gate.in_participants(&entry.display_name)
            && !(entry.evidence_mask.count_ones() >= 2 && entry.turn_indices.len() >= 2)
        {
            continue;
        }
        // Require at least 2 clues in different turns, unless clearly introduced.
        if !entry.has_clear_intro && entry.turn_indices.len() < 2 {
            continue;
        }
        let participant_bonus = if gate.in_participants(&entry.display_name) {
            WEIGHT_PARTICIPANT_BONUS
        } else {
            0.0
        };
        let total = (entry.score + participant_bonus - entry.penalty).clamp(0.0, 0.99);
        per_speaker
            .entry(key.as_str())
            .or_default()
            .push((&entry.display_name, total, entry));
    }

    let mut chosen: Vec<(String, String, f32, String, String)> = Vec::new();
    for (key, mut names) in per_speaker {
        names.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        let (name, score, entry) = names[0];
        if let Some(second) = names.get(1) {
            if score - second.1 < MIN_MARGIN {
                continue;
            }
        }
        if score >= MIN_CONFIDENCE {
            let reason = format_reason(entry, score);
            chosen.push((
                key.to_string(),
                name.to_string(),
                score,
                reason,
                entry.excerpt.clone(),
            ));
        }
    }

    // One name belongs to one speaker: the most confident wins.
    chosen.sort_by(|a, b| b.2.total_cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
    let mut used_names: Vec<String> = Vec::new();
    let mut result = Vec::new();
    for (key, name, score, reason, excerpt) in chosen {
        let folded = fold_name(&name);
        if used_names.contains(&folded) {
            continue;
        }
        used_names.push(folded);
        let label = turns
            .iter()
            .find(|t| t.speaker_key == key)
            .map(|t| t.label.clone())
            .unwrap_or_default();
        result.push(SpeakerNameSuggestion {
            speaker_key: key,
            label,
            name,
            confidence: (score.min(0.95) * 100.0).round() / 100.0,
            reason,
            excerpt,
        });
    }
    result.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.speaker_key.cmp(&b.speaker_key)));
    result
}

fn fold_name(name: &str) -> String {
    crate::organize::text::fold(name.trim())
}

fn first_word(folded: &str) -> &str {
    folded.split_whitespace().next().unwrap_or("")
}

/// "Carla" and "Carla Souza" are the same person; so are "carla" and "Carla".
fn same_person(a: &str, b: &str) -> bool {
    let (a, b) = (fold_name(a), fold_name(b));
    if a.is_empty() || b.is_empty() {
        return false;
    }
    a == b
        || (!a.contains(' ') && a == first_word(&b))
        || (!b.contains(' ') && b == first_word(&a))
}

/// A label somebody chose: not "Pessoa N", "Você", the channel name or "Participante".
fn chosen_label(label: &str) -> bool {
    let lowered = label.trim().to_lowercase();
    !crate::database::repositories::transcript::is_default_speaker_label(label)
        && !matches!(lowered.as_str(), "system" | "participante" | "participantes")
}

/// Uses the meeting's participant list (`participants`) on top of what was said:
///
/// - a first name heard in the call that belongs to exactly one participant
///   becomes that participant's full name (skipped if that full name was dismissed);
/// - when exactly one frequent unnamed voice and exactly one participant
///   without a voice are left, they are suggested for each other.
pub fn with_participants(
    suggestions: Vec<SpeakerNameSuggestion>,
    turns: &[Turn],
    participants: &[String],
    me: &[String],
    already_named: &dyn Fn(&str) -> bool,
) -> Vec<SpeakerNameSuggestion> {
    with_participants_and_dismissed(
        suggestions,
        turns,
        participants,
        me,
        already_named,
        &HashSet::new(),
    )
}

pub fn with_participants_and_dismissed(
    mut suggestions: Vec<SpeakerNameSuggestion>,
    turns: &[Turn],
    participants: &[String],
    me: &[String],
    already_named: &dyn Fn(&str) -> bool,
    dismissed: &HashSet<(String, String)>,
) -> Vec<SpeakerNameSuggestion> {
    let participants: Vec<&String> = participants
        .iter()
        .filter(|name| !name.trim().is_empty())
        .collect();
    if participants.is_empty() {
        return suggestions;
    }
    let mut claimed: Vec<String> = me
        .iter()
        .filter(|name| !name.trim().is_empty())
        .cloned()
        .collect();
    for turn in turns {
        if chosen_label(&turn.label) && !claimed.contains(&turn.label) {
            claimed.push(turn.label.clone());
        }
    }
    let is_claimed = |person: &str| claimed.iter().any(|name| same_person(name, person));

    suggestions.retain(|item| !is_dismissed_pair(dismissed, &item.speaker_key, &item.name));
    for item in &mut suggestions {
        let heard = fold_name(&item.name);
        let matches: Vec<&&String> = participants
            .iter()
            .filter(|person| {
                let folded = fold_name(person);
                folded == heard || first_word(&folded) == heard
            })
            .collect();
        if let [person] = matches.as_slice() {
            let full = person.trim();
            if !is_claimed(full) && !is_dismissed_pair(dismissed, &item.speaker_key, full) {
                item.name = full.to_string();
                if !item.reason.ends_with(REASON_PARTICIPANT_SUFFIX) {
                    item.reason.push_str(REASON_PARTICIPANT_SUFFIX);
                }
            }
        }
    }

    // Elimination. Voices with only a few lines are left out, as in the
    // Conversa (`buildTurns`): they are usually noise or a split of a voice.
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut system_lines = 0usize;
    for turn in turns {
        let key = turn.speaker_key.trim();
        if turn.text.trim().is_empty()
            || key.is_empty()
            || key == "system"
            || key == "unknown"
            || crate::database::repositories::transcript::is_mic_key(key)
        {
            continue;
        }
        *counts.entry(key).or_default() += 1;
        system_lines += 1;
    }
    // Same rule as `minorVoiceThreshold` in lib/workspace.ts: 3 lines or 3% of the call.
    let threshold = 3usize.max((system_lines * 3).div_ceil(100));
    let mut open_voices: Vec<&str> = counts
        .iter()
        .filter(|(key, count)| {
            **count >= threshold
                && !already_named(key)
                && !suggestions.iter().any(|item| item.speaker_key == **key)
                && turns
                    .iter()
                    .find(|turn| turn.speaker_key.trim() == **key)
                    .is_some_and(|turn| turn.label.starts_with("Pessoa"))
        })
        .map(|(key, _)| *key)
        .collect();
    open_voices.sort_unstable();
    let open_people: Vec<&&String> = participants
        .iter()
        .filter(|person| {
            !is_claimed(person) && !suggestions.iter().any(|item| same_person(&item.name, person))
        })
        .collect();
    if let ([key], [person]) = (open_voices.as_slice(), open_people.as_slice()) {
        let full = person.trim();
        if !is_dismissed_pair(dismissed, key, full) {
            let label = turns
                .iter()
                .find(|turn| turn.speaker_key.trim() == *key)
                .map(|turn| turn.label.clone())
                .unwrap_or_default();
            suggestions.push(SpeakerNameSuggestion {
                speaker_key: key.to_string(),
                label,
                name: full.to_string(),
                confidence: MIN_CONFIDENCE,
                reason: REASON_ONLY_ONE_LEFT.to_string(),
                excerpt: String::new(),
            });
        }
    }
    suggestions.sort_by(|a, b| a.label.cmp(&b.label).then_with(|| a.speaker_key.cmp(&b.speaker_key)));
    suggestions
}

/// Reads a saved meeting and suggests names for its unnamed speakers.
#[tauri::command]
pub async fn api_suggest_speaker_names(
    app: tauri::AppHandle<tauri::Wry>,
    meeting_id: String,
) -> Result<Vec<SpeakerNameSuggestion>, String> {
    let Some(state) = app.try_state::<crate::state::AppState>() else {
        return Ok(Vec::new());
    };
    let pool = state.db_manager.pool();
    let rows = sqlx::query(
        "SELECT transcript, speaker, speaker_key, audio_start_time FROM transcripts
         WHERE meeting_id = ? AND speaker_key IS NOT NULL
         ORDER BY audio_start_time IS NULL, audio_start_time, rowid",
    )
    .bind(&meeting_id)
    .fetch_all(pool)
    .await
    .map_err(|_| "Não foi possível ler a transcrição.".to_string())?;
    let aliases = TranscriptsRepository::speaker_aliases(pool, &meeting_id)
        .await
        .unwrap_or_default();
    let turns: Vec<Turn> = rows
        .iter()
        .filter_map(|row| {
            let text: String = row.try_get("transcript").ok()?;
            let speaker_key: String = row.try_get("speaker_key").ok()?;
            let label: String = row
                .try_get::<Option<String>, _>("speaker")
                .ok()
                .flatten()
                .unwrap_or_default();
            let start_time: Option<f64> = row.try_get("audio_start_time").ok().flatten();
            Some(Turn {
                speaker_key,
                label,
                text,
                start_time,
            })
        })
        .collect();
    let participants: Vec<String> =
        sqlx::query_scalar("SELECT name FROM meeting_participants WHERE meeting_id = ?")
            .bind(&meeting_id)
            .fetch_all(pool)
            .await
            .unwrap_or_default();
    let saved_voices: Vec<String> = sqlx::query_scalar("SELECT name FROM voice_profiles")
        .fetch_all(pool)
        .await
        .unwrap_or_default();
    let glossary = crate::live_assist::load_glossary_terms(pool).await;
    let dismissed_rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT speaker_key, name_folded FROM speaker_suggestion_feedback
         WHERE meeting_id = ? AND status = 'dismissed'",
    )
    .bind(&meeting_id)
    .fetch_all(pool)
    .await
    .unwrap_or_default();
    let dismissed: HashSet<(String, String)> = dismissed_rows.into_iter().collect();
    let gate = NameGate::from_context(&participants, &saved_voices, &glossary);
    let me: Vec<String> = crate::workspace::load_settings(pool)
        .await
        .map(|settings| {
            std::iter::once(settings.user_name)
                .chain(settings.user_aliases)
                .collect()
        })
        .unwrap_or_default();
    let named = move |key: &str| {
        aliases
            .get(key)
            .is_some_and(|name| !crate::database::repositories::transcript::is_default_speaker_label(name))
    };
    tokio::task::spawn_blocking(move || {
        let found = suggest_full(&turns, &named, &gate, &dismissed);
        with_participants_and_dismissed(found, &turns, &participants, &me, &named, &dismissed)
    })
    .await
    .map_err(|_| "Não foi possível analisar a transcrição.".to_string())
}

/// Saves a user confirmation or dismissal so dismissed suggestions never return.
#[tauri::command]
pub async fn api_record_speaker_suggestion_feedback(
    app: tauri::AppHandle<tauri::Wry>,
    meeting_id: String,
    speaker_key: String,
    name: String,
    status: String,
) -> Result<(), String> {
    let status = match status.as_str() {
        "dismissed" | "confirmed" => status,
        _ => return Err("Status inválido.".to_string()),
    };
    let name_folded = fold_name(&name);
    if meeting_id.trim().is_empty() || speaker_key.trim().is_empty() || name_folded.is_empty() {
        return Ok(());
    }
    let Some(state) = app.try_state::<crate::state::AppState>() else {
        return Ok(());
    };
    let pool = state.db_manager.pool();
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO speaker_suggestion_feedback (meeting_id, speaker_key, name_folded, status, created_at)
         VALUES (?, ?, ?, ?, ?)
         ON CONFLICT(meeting_id, speaker_key, name_folded)
         DO UPDATE SET status = excluded.status, created_at = excluded.created_at",
    )
    .bind(meeting_id.trim())
    .bind(speaker_key.trim())
    .bind(name_folded)
    .bind(status)
    .bind(now)
    .execute(pool)
    .await
    .map_err(|_| "Não foi possível salvar a resposta da sugestão.".to_string())?;
    Ok(())
}

/// One segment of the recording in progress, as the live transcript holds it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveTurn {
    pub speaker_key: String,
    pub label: String,
    pub text: String,
    #[serde(default)]
    pub start_time: Option<f64>,
}

/// The most recent segments looked at during a recording.
const LIVE_TURN_LIMIT: usize = 1500;

/// Suggests names while the meeting is still being recorded. Uses saved voices,
/// glossary, optional participants/calendar guests and dismissed pairs.
#[tauri::command]
pub async fn api_suggest_speaker_names_live(
    app: tauri::AppHandle<tauri::Wry>,
    turns: Vec<LiveTurn>,
    participants: Option<Vec<String>>,
    dismissed: Option<Vec<DismissedSuggestion>>,
) -> Result<Vec<SpeakerNameSuggestion>, String> {
    let skip = turns.len().saturating_sub(LIVE_TURN_LIMIT);
    let turns: Vec<Turn> = turns
        .into_iter()
        .skip(skip)
        .filter(|turn| !turn.speaker_key.trim().is_empty() && !turn.text.trim().is_empty())
        .map(|turn| Turn {
            speaker_key: turn.speaker_key,
            label: turn.label,
            text: turn.text,
            start_time: turn.start_time,
        })
        .collect();
    let participants: Vec<String> = participants.unwrap_or_default();
    let dismissed_set = make_dismissed_set(&dismissed.unwrap_or_default());

    let (saved_voices, glossary, me) = match app.try_state::<crate::state::AppState>() {
        Some(state) => {
            let pool = state.db_manager.pool();
            let voices: Vec<String> = sqlx::query_scalar("SELECT name FROM voice_profiles")
                .fetch_all(pool)
                .await
                .unwrap_or_default();
            let glossary = crate::live_assist::load_glossary_terms(pool).await;
            let me: Vec<String> = crate::workspace::load_settings(pool)
                .await
                .map(|settings| {
                    std::iter::once(settings.user_name)
                        .chain(settings.user_aliases)
                        .collect()
                })
                .unwrap_or_default();
            (voices, glossary, me)
        }
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    let gate = NameGate::from_context(&participants, &saved_voices, &glossary);
    tokio::task::spawn_blocking(move || {
        let found = suggest_full(&turns, &|_| false, &gate, &dismissed_set);
        with_participants_and_dismissed(found, &turns, &participants, &me, &|_| false, &dismissed_set)
    })
    .await
    .map_err(|_| "Não foi possível analisar a transcrição.".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(key: &str, label: &str, text: &str) -> Turn {
        Turn {
            speaker_key: key.into(),
            label: label.into(),
            text: text.into(),
            start_time: None,
        }
    }

    fn turn_at(key: &str, label: &str, text: &str, seconds: f64) -> Turn {
        Turn {
            speaker_key: key.into(),
            label: label.into(),
            text: text.into(),
            start_time: Some(seconds),
        }
    }

    fn none_named(_: &str) -> bool {
        false
    }

    #[test]
    fn microphone_voices_get_no_suggestion() {
        let turns = [
            turn("system:1", "Pessoa 1", "Boa tarde, Tavares. Tudo bem?"),
            turn("mic:3", "Pessoa 3", "Tudo ótimo, e com vocês?"),
            turn("mic:3", "Pessoa 3", "Meu nome é Tavares, sou da equipe de dados."),
        ];
        assert!(suggest(&turns, &none_named)
            .iter()
            .all(|item| !item.speaker_key.starts_with("mic")));
    }

    #[test]
    fn self_introduction_names_the_speaker_alone() {
        let turns = [
            turn("a", "Pessoa 1", "Bom dia a todos, meu nome é Carla e vou apresentar."),
            turn("b", "Pessoa 2", "Bom dia."),
        ];
        let out = suggest(&turns, &none_named);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].speaker_key, "a");
        assert_eq!(out[0].name, "Carla");
        assert!(out[0].confidence >= 0.85);
        assert!(out[0].reason.starts_with("Quase certo:"));
    }

    #[test]
    fn fillers_are_not_names() {
        let turns = [
            turn("a", "Pessoa 1", "Olha, você pode mandar a proposta hoje?"),
            turn("b", "Pessoa 2", "Posso sim, mando à tarde."),
            turn("a", "Pessoa 1", "Beleza, como fica o prazo?"),
            turn("b", "Pessoa 2", "Fica para sexta."),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    #[test]
    fn single_weak_clue_is_not_enough_without_second_clue() {
        let one_thanks = [
            turn("a", "Pessoa 1", "O relatório está pronto e enviado."),
            turn("b", "Pessoa 2", "Obrigado, Maria. Vamos ao próximo item."),
        ];
        assert!(suggest(&one_thanks, &none_named).is_empty());

        let one_question = [
            turn("a", "Pessoa 1", "Pedro, o que você acha do prazo?"),
            turn("b", "Pessoa 2", "Acho apertado."),
        ];
        assert!(suggest(&one_question, &none_named).is_empty());
    }

    #[test]
    fn repeated_clues_across_conversation_reach_threshold_and_explain_count() {
        let turns = [
            turn_at("a", "Pessoa 1", "Pedro, o que você acha?", 0.0),
            turn_at("b", "Pessoa 2", "Acho bom.", 5.0),
            turn_at("a", "Pessoa 1", "Boa tarde, Pedro.", 40.0),
            turn_at("b", "Pessoa 2", "Boa tarde.", 44.0),
            turn_at("a", "Pessoa 1", "Pedro, consegue ver isso?", 90.0),
            turn_at("b", "Pessoa 2", "Consigo sim.", 94.0),
        ];
        let out = suggest(&turns, &none_named);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].speaker_key, "b");
        assert_eq!(out[0].name, "Pedro");
        assert_eq!(
            out[0].reason,
            "Muito provável: chamado 3 vezes pelo nome e respondeu"
        );
    }

    #[test]
    fn clues_far_apart_in_time_do_not_pair() {
        let turns = [
            turn_at("a", "Pessoa 1", "Pedro, o que você acha?", 0.0),
            turn_at("b", "Pessoa 2", "Sim.", 120.0),
            turn_at("a", "Pessoa 1", "Pedro, consegue mandar?", 200.0),
            turn_at("b", "Pessoa 2", "Mando sim.", 320.0),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    #[test]
    fn caller_and_third_person_counter_clues_block_wrong_speaker() {
        let turns = [
            turn("a", "Pessoa 1", "O Pedro vai atrasar um pouco hoje."),
            turn("b", "Pessoa 2", "Obrigado, Pedro."),
            turn("a", "Pessoa 1", "Falei com o Pedro ontem sobre o prazo."),
            turn("b", "Pessoa 2", "Valeu, Pedro."),
        ];
        let out = suggest(&turns, &none_named);
        assert!(out.iter().all(|s| s.speaker_key != "a"));
    }

    #[test]
    fn close_tie_under_margin_suggests_nothing() {
        let turns = [
            turn("b", "Pessoa 2", "Lia, o que você acha?"),
            turn("a", "Pessoa 1", "Bom."),
            turn("b", "Pessoa 2", "Obrigado, Lia."),
            turn("a", "Pessoa 1", "De nada."),
            turn("c", "Pessoa 3", "Bia, como ficou?"),
            turn("a", "Pessoa 1", "Certo."),
            turn("c", "Pessoa 3", "Valeu, Bia."),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    #[test]
    fn dismissed_suggestion_never_comes_back() {
        let turns = [
            turn("a", "Pessoa 1", "Meu nome é Carla."),
            turn("b", "Pessoa 2", "Bom dia."),
        ];
        let dismissed = make_dismissed_set(&[DismissedSuggestion {
            speaker_key: "a".into(),
            name: "carla".into(),
        }]);
        assert!(suggest_full(&turns, &none_named, &NameGate::default(), &dismissed).is_empty());
    }

    #[test]
    fn already_named_or_custom_labels_get_no_suggestion() {
        let turns = [
            turn("a", "Ana", "Meu nome é Carla."),
            turn("b", "Pessoa 2", "Meu nome é Davi."),
            turn("c", "Você", "Meu nome é Rui."),
        ];
        let out = suggest(&turns, &|key| key == "b");
        assert!(out.is_empty());
    }

    #[test]
    fn acronyms_are_not_names() {
        let turns = [
            turn("system:1", "Pessoa 1", "Boa tarde, CPU. Obrigado, API."),
            turn("system:2", "Pessoa 2", "OCI, você pode ver isso?"),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
        assert!(plausible_name("Bia"));
        assert!(!plausible_name("CPU"));
    }

    #[test]
    fn common_capitalized_words_are_not_names() {
        let turns = [
            turn("a", "Pessoa 1", "Olá, Pessoal. Obrigado, Gente."),
            turn("b", "Pessoa 2", "Bom dia, Então vamos."),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    #[test]
    fn a_name_is_suggested_for_one_speaker_only() {
        let turns = [
            turn("a", "Pessoa 1", "Meu nome é Ana."),
            turn("b", "Pessoa 2", "Obrigado, Ana."),
            turn("b", "Pessoa 2", "Ana, consegue seguir?"),
            turn("a", "Pessoa 1", "Sim."),
        ];
        let out = suggest(&turns, &none_named);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].speaker_key, "a");
    }

    #[test]
    fn handing_over_plus_thanks_names_the_speaker_with_full_participant_name() {
        let turns = [
            turn("system:1", "Pessoa 1", "Passo a palavra para a Carla."),
            turn("system:2", "Pessoa 2", "Obrigada. Vou mostrar os números."),
            turn("system:1", "Pessoa 1", "Obrigada, Carla."),
        ];
        let participants = ["Carla Souza".to_string(), "Bruno Reis".to_string()];
        let gate = NameGate::from_context(&participants, &[], &[]);
        let found = suggest_with_gate(&turns, &none_named, &gate);
        let out = with_participants(found, &turns, &participants, &[], &none_named);
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].speaker_key.as_str(), out[0].name.as_str()), ("system:2", "Carla Souza"));
        assert!(out[0].reason.starts_with("Muito provável:"));
        assert!(out[0].reason.ends_with(REASON_PARTICIPANT_SUFFIX));
    }

    #[test]
    fn hand_over_phrases_without_a_person_suggest_nothing() {
        let turns = [
            turn("system:1", "Pessoa 1", "Passo para a Próxima tela. Com você, tudo certo?"),
            turn("system:2", "Pessoa 2", "Tudo certo. Fica com Deus, até amanhã."),
            turn("system:1", "Pessoa 1", "Agora é a vez da pauta."),
            turn("system:2", "Pessoa 2", "Sua vez, Pessoal."),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    #[test]
    fn suggestions_carry_the_words_that_gave_the_name_away() {
        let turns = [
            turn("a", "Pessoa 1", "Bom dia a todos, obrigado pela presença de cada um, meu nome é Carla e eu cuido do financeiro da empresa desde o ano passado."),
            turn("b", "Pessoa 2", "Bom dia."),
        ];
        let out = suggest(&turns, &none_named);
        assert!(out[0].excerpt.contains("meu nome é Carla"));
        assert!(out[0].excerpt.starts_with('…') && out[0].excerpt.ends_with('…'));
        assert!(out[0].excerpt.chars().count() < turns[0].text.chars().count());
    }

    #[test]
    fn excerpt_is_cut_at_whole_characters() {
        let text = "ãéíõú ".repeat(20) + "me chamo Ítalo " + &"çãõ ".repeat(20);
        let start = text.find("me chamo").unwrap();
        let end = start + "me chamo Ítalo".len();
        let cut = excerpt(&text, start, end);
        assert!(cut.contains("me chamo Ítalo"));
        let short = excerpt("me chamo Ítalo", 0, "me chamo Ítalo".len());
        assert_eq!(short, "me chamo Ítalo");
    }

    fn named_keys(keys: &'static [&'static str]) -> impl Fn(&str) -> bool {
        move |key| keys.contains(&key)
    }

    fn call_with_two_voices(second_label: &str) -> Vec<Turn> {
        let mut turns = Vec::new();
        for _ in 0..4 {
            turns.push(turn("system:1", "Bruno Reis", "Vamos ver o cronograma."));
            turns.push(turn("system:2", second_label, "Concordo, mas o prazo é curto."));
            turns.push(turn("mic:0", "Você", "Eu fecho a proposta hoje."));
        }
        turns
    }

    #[test]
    fn the_only_participant_left_is_suggested_for_the_only_voice_left() {
        let turns = call_with_two_voices("Pessoa 2");
        let participants = ["Bruno Reis".to_string(), "Ana Lima".to_string(), "Davi Torres".to_string()];
        let me = ["Davi Torres".to_string()];
        let out = with_participants(suggest(&turns, &none_named), &turns, &participants, &me, &named_keys(&["system:1"]));
        assert_eq!(out.len(), 1);
        assert_eq!((out[0].speaker_key.as_str(), out[0].name.as_str()), ("system:2", "Ana Lima"));
        assert_eq!(out[0].reason, REASON_ONLY_ONE_LEFT);
        assert!(out[0].excerpt.is_empty());
    }

    #[test]
    fn elimination_needs_exactly_one_voice_and_one_person_left() {
        let turns = call_with_two_voices("Pessoa 2");
        let two_left = ["Bruno Reis".to_string(), "Ana Lima".to_string(), "Rita Alves".to_string()];
        assert!(with_participants(suggest(&turns, &none_named), &turns, &two_left, &[], &named_keys(&["system:1"])).is_empty());
        let named = call_with_two_voices("Ana Lima");
        let all = ["Bruno Reis".to_string(), "Ana Lima".to_string()];
        assert!(with_participants(suggest(&named, &none_named), &named, &all, &[], &named_keys(&["system:1", "system:2"])).is_empty());
        let mut short = vec![turn("system:1", "Bruno Reis", "Oi.")];
        short.push(turn("system:2", "Pessoa 2", "Oi."));
        let one_left = ["Bruno Reis".to_string(), "Ana Lima".to_string()];
        assert!(with_participants(suggest(&short, &none_named), &short, &one_left, &[], &named_keys(&["system:1"])).is_empty());
    }

    #[test]
    fn lowercase_words_after_thanks_do_not_match() {
        let turns = [
            turn("a", "Pessoa 1", "Falei tudo."),
            turn("b", "Pessoa 2", "Obrigado a todos, valeu pela ajuda."),
        ];
        assert!(suggest(&turns, &none_named).is_empty());
    }

    include!("suggest_corpus_tests.rs");
}
