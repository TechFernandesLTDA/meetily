//! Writes the names the owner taught the app (glossary terms and known clients) the way they
//! are written, after transcription. Works with every engine, because it only sees text.
//!
//! Speech models spell unknown names by ear: "KronoFlow" comes out as "cronoflou" or "crono
//! flow". Comparing by how a word sounds in Brazilian Portuguese finds those and leaves
//! alone words that merely look alike ("Marina" and "marinha"). A wrong correction is worse
//! than a missed one, so a name that is also an ordinary word ("Vale", "Concerto") is only
//! touched when the transcript itself shows a name (a capital in the middle of a sentence).

use std::collections::HashMap;

use sqlx::SqlitePool;

use crate::organize::fold;

/// Shorter sounds match too many ordinary words.
const MIN_SOUND_CHARS: usize = 4;

struct Term {
    written: String,
    /// Written in a way ordinary words are not ("KronoFlow", "B3").
    distinctive: bool,
}

#[derive(Default)]
pub struct Vocabulary {
    by_sound: HashMap<String, Term>,
    longest: usize,
}

struct Word<'a> {
    start: usize,
    end: usize,
    text: &'a str,
}

impl Vocabulary {
    pub fn new<S: AsRef<str>>(terms: impl IntoIterator<Item = S>) -> Self {
        let mut vocabulary = Self::default();
        for term in terms {
            let written = term.as_ref().split_whitespace().collect::<Vec<_>>().join(" ");
            let words = words_of(&written).len();
            let sound = sound_of(&written);
            if words == 0 || sound.chars().count() < MIN_SOUND_CHARS {
                continue;
            }
            vocabulary.longest = vocabulary.longest.max(words);
            let distinctive = is_distinctive(&written);
            // The first term wins: the glossary comes before the client list.
            vocabulary.by_sound.entry(sound).or_insert(Term { written, distinctive });
        }
        vocabulary
    }

    /// Glossary terms, known clients, saved voice names and meeting
    /// participants. Read once per recording or file, never per segment.
    pub async fn load(pool: &SqlitePool) -> Self {
        let glossary = crate::live_assist::load_glossary_terms(pool).await;
        let clients = crate::live_assist::load_known_clients(pool).await;
        let saved_voices = load_saved_voice_names(pool).await;
        let participants = load_participant_names(pool).await;
        let mut terms = Vec::new();
        terms.extend(glossary);
        terms.extend(clients);
        // Priority: glossary -> clients -> saved voices -> participants.
        // Full names come first, then first names for spoken references ("Mateus").
        for name in saved_voices.into_iter().chain(participants.into_iter()) {
            let trimmed = name.trim().to_string();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(first) = trimmed.split_whitespace().next() {
                let first_trimmed = first.trim();
                let is_multi = trimmed.split_whitespace().count() > 1;
                terms.push(trimmed.clone());
                if is_multi && !first_trimmed.is_empty() {
                    terms.push(first_trimmed.to_string());
                }
            }
        }
        Self::new(terms)
    }

    pub fn len(&self) -> usize {
        self.by_sound.len()
    }

    pub fn correct(&self, text: &str) -> String {
        if self.by_sound.is_empty() {
            return text.to_string();
        }
        let words = words_of(text);
        let mut corrected = String::with_capacity(text.len() + 16);
        let mut copied = 0;
        let mut i = 0;
        while i < words.len() {
            // A name can come out split in one more piece than it has.
            let most = (self.longest + 1).min(words.len() - i);
            let found = (1..=most).rev().find_map(|size| {
                let span = &words[i..i + size];
                let heard = &text[span[0].start..span[size - 1].end];
                let joined_by_spaces = span
                    .windows(2)
                    .all(|pair| text[pair[0].end..pair[1].start].chars().all(|c| c == ' ' || c == '-'));
                if !joined_by_spaces {
                    return None;
                }
                let term = self.by_sound.get(&sound_of(heard))?;
                accepts(term, heard, span, starts_sentence(text, span[0].start)).then_some((size, &term.written))
            });
            match found {
                Some((size, written)) => {
                    corrected.push_str(&text[copied..words[i].start]);
                    corrected.push_str(written);
                    copied = words[i + size - 1].end;
                    i += size;
                }
                None => i += 1,
            }
        }
        corrected.push_str(&text[copied..]);
        corrected
    }
}

fn is_usable_person_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return false;
    }
    let lowered = trimmed.to_lowercase();
    !crate::database::repositories::transcript::is_default_speaker_label(trimmed)
        && !matches!(lowered.as_str(), "system" | "participante" | "participantes")
}

async fn load_saved_voice_names(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT name FROM voice_profiles ORDER BY updated_at DESC, name LIMIT 200",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter(|name| is_usable_person_name(name))
    .collect()
}

async fn load_participant_names(pool: &SqlitePool) -> Vec<String> {
    sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT name FROM meeting_participants ORDER BY created_at DESC LIMIT 200",
    )
    .fetch_all(pool)
    .await
    .unwrap_or_default()
    .into_iter()
    .filter(|name| is_usable_person_name(name))
    .collect()
}

fn accepts(term: &Term, heard: &str, span: &[Word<'_>], at_sentence_start: bool) -> bool {
    if term.distinctive {
        return true;
    }
    // Capitals say "this is a name", except on the first word of a sentence.
    span.iter()
        .enumerate()
        .any(|(index, word)| word.text.starts_with(char::is_uppercase) && !(index == 0 && at_sentence_start))
        && heard != term.written
}

fn is_distinctive(written: &str) -> bool {
    let inner_capital = written
        .split_whitespace()
        .any(|word| word.chars().any(char::is_lowercase) && word.chars().skip(1).any(char::is_uppercase));
    // K, W, Y or PH are not enough: a client called "Kasa" sounds just like "casa".
    inner_capital || written.chars().any(|c| c.is_ascii_digit())
}

fn starts_sentence(text: &str, at: usize) -> bool {
    match text[..at].trim_end().chars().last() {
        None => true,
        Some(last) => matches!(last, '.' | '!' | '?' | '…' | ':' | '"' | '“' | '—' | '-'),
    }
}

fn words_of(text: &str) -> Vec<Word<'_>> {
    let mut words = Vec::new();
    let mut start = None;
    for (at, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        match (c.is_alphanumeric(), start) {
            (true, None) => start = Some(at),
            (false, Some(from)) => {
                words.push(Word { start: from, end: at, text: &text[from..at] });
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// How the text sounds in Brazilian Portuguese, without spaces. Not a full phonetic
/// transcription: only the spellings speech models swap.
pub(crate) fn sound_of(text: &str) -> String {
    // `fold` drops the cedilla; keep its sound.
    let letters: Vec<char> = fold(&text.replace(['ç', 'Ç'], "ss")).chars().filter(|c| c.is_alphanumeric()).collect();
    let vowel = |c: Option<&char>| c.is_some_and(|c| "aeiouy".contains(*c));
    let front = |c: Option<&char>| c.is_some_and(|c| "eiy".contains(*c));
    let mut sound = String::with_capacity(letters.len());
    let mut i = 0;
    while i < letters.len() {
        let (current, next) = (letters[i], letters.get(i + 1));
        let after = letters.get(i + 2);
        let before = i.checked_sub(1).and_then(|at| letters.get(at));
        let mut used = 1;
        match current {
            'c' if next == Some(&'h') => {
                sound.push(if vowel(after) { 'x' } else { 'k' });
                used = 2;
            }
            's' if next == Some(&'h') => {
                sound.push('x');
                used = 2;
            }
            'p' if next == Some(&'h') => {
                sound.push('f');
                used = 2;
            }
            'l' | 'n' if next == Some(&'h') => {
                sound.push(if current == 'l' { 'L' } else { 'N' });
                used = 2;
            }
            't' if next == Some(&'h') => {
                sound.push('t');
                used = 2;
            }
            'c' if next == Some(&'k') => {
                sound.push('k');
                used = 2;
            }
            'c' if front(next) => sound.push('s'),
            'c' | 'k' => sound.push('k'),
            'q' => {
                sound.push('k');
                used = if next == Some(&'u') && front(after) { 2 } else { 1 };
            }
            'g' if front(next) => sound.push('j'),
            'g' if next == Some(&'u') && front(after) => {
                sound.push('g');
                used = 2;
            }
            's' if next == Some(&'s') => {
                sound.push('s');
                used = 2;
            }
            's' if vowel(before) && vowel(next) => sound.push('z'),
            'z' if next.is_none() => sound.push('s'),
            'r' if next == Some(&'r') => {
                sound.push('R');
                used = 2;
            }
            'r' if before.is_none() => sound.push('R'),
            // "flow" and "flou" end alike; elsewhere W sounds like V.
            'w' if vowel(before) && !vowel(next) => sound.push('u'),
            'w' => sound.push('v'),
            'y' => sound.push('i'),
            'h' => {}
            'l' if !vowel(next) && next != Some(&'l') => sound.push('u'),
            'm' | 'n' if !vowel(next) && next != Some(&current) => sound.push('n'),
            'o' if next.is_none() => sound.push('u'),
            'e' if next.is_none() => sound.push('i'),
            // Other doubled consonants ("Matteo") sound like one.
            _ if next == Some(&current) && !vowel(Some(&current)) => {}
            _ => sound.push(current),
        }
        i += used;
    }
    sound
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vocabulary() -> Vocabulary {
        Vocabulary::new(["KronoFlow", "Tech Fernandes", "Vale", "Concerto", "Matheus Azevedo", "Marina", "TOTVS", "SLA", "Kasa", "Kilo"])
    }

    #[test]
    fn names_spelled_by_ear_come_out_as_they_are_written() {
        let vocabulary = vocabulary();
        for (heard, written) in [
            ("a gente abriu o cronoflou ontem", "a gente abriu o KronoFlow ontem"),
            ("O Crono Flow caiu, e o crono-flow voltou.", "O KronoFlow caiu, e o KronoFlow voltou."),
            ("falei com o Mateus Azevedo hoje", "falei com o Matheus Azevedo hoje"),
            ("a equipe da TechFernandes ligou", "a equipe da Tech Fernandes ligou"),
        ] {
            assert_eq!(vocabulary.correct(heard), written);
        }
    }

    #[test]
    fn ordinary_words_are_never_touched() {
        let vocabulary = vocabulary();
        for text in [
            "isso vale a pena, vale mesmo",
            "Vale lembrar que o conserto do carro atrasou.",
            "a marinha chegou na marina",
            "o tech, Fernandes, é bom",
            "sla, acho que sim",
            "a casa fica a um quilo daqui",
            "",
            "…",
        ] {
            assert_eq!(vocabulary.correct(text), text);
        }
        assert_eq!(vocabulary.correct("o contrato com a Valle fechou"), "o contrato com a Vale fechou");
    }

    #[test]
    fn different_sounds_stay_different() {
        for (a, b) in [("caro", "carro"), ("casa", "caça"), ("sono", "sonho"), ("gato", "jato"), ("Marina", "marinha")] {
            assert_ne!(sound_of(a), sound_of(b), "{a} / {b}");
        }
        for (a, b) in [("caça", "cassa"), ("Philips", "Filips"), ("Kleber", "Cleber"), ("Brasil", "Brasiu"), ("Queiroz", "Keiros")] {
            assert_eq!(sound_of(a), sound_of(b), "{a} / {b}");
        }
    }

    #[test]
    fn an_empty_vocabulary_returns_the_same_text() {
        assert_eq!(Vocabulary::default().correct("Bom dia."), "Bom dia.");
        assert_eq!(Vocabulary::new(["", "  ", "SLA"]).len(), 0);
    }

    #[test]
    fn saved_voice_and_participant_names_keep_their_spelling() {
        let vocabulary = Vocabulary::new(["Matheus", "Letícia", "Thorsten", "KronoFlow"]);
        assert_eq!(vocabulary.correct("falei com o Mateus ontem"), "falei com o Matheus ontem");
        assert_eq!(vocabulary.correct("a Letissia mandou o arquivo"), "a Letícia mandou o arquivo");
        assert_eq!(vocabulary.correct("o Torsten abriu a pauta"), "o Thorsten abriu a pauta");
        // Lowercase ordinary words are still protected.
        assert_eq!(vocabulary.correct("isso vale a pena, vale mesmo"), "isso vale a pena, vale mesmo");
    }

    #[tokio::test]
    async fn load_includes_saved_voices_and_participants_without_default_labels() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE voice_profiles (name TEXT PRIMARY KEY NOT NULL, embedding TEXT NOT NULL, updated_at TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("CREATE TABLE meeting_participants (id TEXT PRIMARY KEY NOT NULL, meeting_id TEXT NOT NULL, name TEXT NOT NULL, created_at TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO voice_profiles VALUES ('Matheus Azevedo', '[1.0]', '2026-12-01T10:00:00Z')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO voice_profiles VALUES ('Pessoa 2', '[1.0]', '2026-12-02T10:00:00Z')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO meeting_participants VALUES ('1', 'm1', 'Letícia Souza', '2026-12-03T10:00:00Z')")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("INSERT INTO meeting_participants VALUES ('2', 'm1', 'Você', '2026-12-03T10:00:00Z')")
            .execute(&pool)
            .await
            .unwrap();

        let vocabulary = Vocabulary::load(&pool).await;
        assert_eq!(vocabulary.correct("falei com o Mateus ontem"), "falei com o Matheus ontem");
        assert_eq!(vocabulary.correct("a Letissia Souza confirmou"), "a Letícia Souza confirmou");
        assert_eq!(vocabulary.correct("a Letissia confirmou"), "a Letícia confirmou");
        assert_eq!(vocabulary.correct("a Pessoa 2 respondeu"), "a Pessoa 2 respondeu");
    }

    /// Reads public transcripts and checks how many words invented names would change.
    /// `MEETILY_TEXTOS=refs.tsv cargo test -p meetily --lib public_speech -- --ignored`
    #[test]
    #[ignore]
    fn public_speech_is_not_changed_by_unrelated_names() {
        let texts = std::fs::read_to_string(std::env::var("MEETILY_TEXTOS").unwrap()).unwrap();
        let names = [
            "Aurora", "Boreal", "Vale", "Natura", "Claro", "Vivo", "Oi", "Prime", "Kopenhagen", "Localiza", "Porto", "Rede", "Stone",
            "Casa Nova", "Boa Vista", "Bom Preço", "Mateus", "Marina", "Rosa", "Clara", "Vitória", "Concerto", "Paço", "Cera", "Nubank",
            "Kabum", "Wizard", "Yara", "Ypê", "Whirlpool", "Karsten", "Tok Stok", "Havan", "Renner", "Riachuelo", "Magalu", "Sadia",
        ];
        let vocabulary = Vocabulary::new(names);
        let mut lines = 0;
        for line in texts.lines() {
            let text = line.split_once('\t').map_or(line, |(_, text)| text);
            lines += 1;
            let corrected = vocabulary.correct(text);
            if corrected != text {
                println!("- {text}\n+ {corrected}");
            }
        }
        println!("{lines} lines");
    }
}
