use once_cell::sync::Lazy;
use regex::Regex;

use super::context::mentions;
use super::window::{TranscriptPiece, TranscriptWindow};
use crate::organize::fold;

/// Ceiling of the system prompt, checked by a test.
#[cfg(test)]
pub const SYSTEM_PROMPT_MAX_CHARS: usize = 1600;

/// Last line of the user prompt when there is no talk yet.
const CLOSING_LINE: &str = "Responda agora sobre as últimas falas do trecho recente.";

/// Questions about the call itself. Nobody needs a suggested answer to "vocês me ouvem?".
static SMALL_TALK: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"ouvindo|me ouve|repet|tudo (bem|certo|bom)|\b(ok|certo|ne|viu)\?$").expect("small talk regex"));

/// The instruction gives the model this sentence as its way of saying it does not know.
static PLACEHOLDER: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^(para [^:]{1,40}: ?)?vou confirmar[^.]{0,30} e te retorno\.?$").expect("placeholder regex"));

/// An answer that only says "I will check" helps nobody: it is not shown.
pub fn is_placeholder_answer(text: &str) -> bool {
    PLACEHOLDER.is_match(fold(text).trim())
}

fn is_owner(source: &str) -> bool {
    matches!(source, "Você" | "mic")
}

/// The question another person just asked and the owner has not answered: who and what.
fn pending_question<'a>(pieces: &[&'a TranscriptPiece]) -> Option<(&'a str, &'a str)> {
    pieces.iter().rev().take(3).take_while(|piece| !is_owner(&piece.source)).find_map(|piece| {
        let text = piece.text.trim();
        let end = text.rfind('?')?;
        let start = text[..end].rfind(['.', '!', '?', '…']).map_or(0, |at| at + text[at..].chars().next().map_or(1, char::len_utf8));
        let question = text[start..=end].trim();
        (!SMALL_TALK.is_match(&fold(question))).then_some((piece.source.as_str(), question))
    })
}

/// Glossary terms of the automatic context that this line mentions.
fn cited_terms<'a>(auto_context: &'a str, line: &str) -> Vec<&'a str> {
    let line = fold(line);
    auto_context
        .lines()
        .skip_while(|row| *row != "Glossário:")
        .skip(1)
        .map_while(|row| row.strip_prefix("- "))
        .filter_map(|row| row.split_once(':').map(|(term, _)| term.trim()))
        .filter(|term| mentions(&line, &fold(term)))
        .collect()
}

/// Says what to do now. A small model did not notice by itself that someone had asked the owner
/// something: it suggested an answer in 0 of 6 questions, and in all of them when told.
fn closing_line(window: &TranscriptWindow, auto_context: &str) -> String {
    let pieces: Vec<&TranscriptPiece> = window.recent().collect();
    let Some(last) = pieces.last() else {
        return CLOSING_LINE.to_string();
    };
    if let Some((who, question)) = pending_question(&pieces) {
        let named = !matches!(who, "system" | "Participantes" | "Participante");
        let (asker, start) = if named { (who, format!("Para {who}: ")) } else { ("Outra pessoa", String::new()) };
        let how = if named { format!(", começando por \"Para {who}:\"") } else { String::new() };
        return format!(
            "{asker} acabou de perguntar: \"{question}\" Escreva em respostas uma só frase, a que o dono pode dizer agora{how}. \
Use o perfil do dono e as reuniões anteriores; se não estiver lá, escreva \"{start}vou confirmar e te retorno.\" Deixe perguntas vazia."
        );
    }
    let said = last.text.trim();
    let terms = cited_terms(auto_context, said);
    let glossary = if terms.is_empty() {
        String::new()
    } else {
        format!("A fala cita {}: explique em contexto, pelo glossário. ", terms.join(" e "))
    };
    format!(
        "A última fala foi: \"{said}\" Ninguém fez pergunta ao dono: respostas fica vazio. {glossary}Se a fala volta a um assunto de reunião anterior, \
diga em contexto o que ficou combinado. Se for só cumprimento, elogio ou conversa solta, deixe as três listas vazias."
    )
}

pub fn system_prompt() -> &'static str {
    "Você é um assistente de reunião ao vivo e ajuda o dono da reunião. Responda APENAS com um objeto JSON, sem markdown e sem texto fora do JSON. O objeto tem exatamente estas chaves e nenhuma outra: {\"perguntas\":[],\"respostas\":[],\"contexto\":[]}. Cada lista tem no máximo 2 strings e cada string tem no máximo 25 palavras. \
contexto é a lista mais importante: explique em uma frase um termo, sigla, pessoa, empresa, produto, número ou combinado anterior que apareceu na fala recente, usando o glossário, o perfil do dono, as reuniões anteriores e as fontes da internet recebidas. Diga a origem na própria frase, por exemplo: Na reunião de 12/11 ficou pendente..., Pelo glossário, SLA é..., Segundo a Wikipédia... Não copie os blocos nem liste o que não foi falado agora; se nada da fala recente tiver explicação nos blocos, contexto fica vazio. \
perguntas são as que a pessoa do microfone (rótulo Você ou mic) deveria fazer agora, de preferência sobre pendências e decisões anteriores. respostas só existem quando outra pessoa (qualquer rótulo que não seja Você nem mic, como Pessoa 1, Participantes ou system) fez uma pergunta; dizem para quem servem e usam o perfil do dono quando a pergunta é sobre a empresa ou os serviços dele. Não invente um link que não esteja nas fontes; não invente fatos ausentes do trecho e dos blocos; não repita sugestões já listadas; se a fala recente não for português, a resposta pode sair no idioma da reunião e o contexto pode começar com Tradução: seguido do sentido em pt-BR; escreva as strings no idioma pedido."
}

/// `auto_context` is the block built by `context::render_context` (meeting
/// data, owner profile, glossary, earlier meetings).
///
/// Order matters for memory and speed. What stays the same during the meeting
/// comes first (language, agenda), then the talk, which only grows at the end
/// between two trims of the window. What is chosen again on every call (the
/// automatic context, the internet sources, the suggestions already shown)
/// comes after the talk. So two consecutive prompts are equal up to the new
/// lines of talk and the model server reuses what it already read instead of
/// keeping one more cache entry per call. The last line sends a small model
/// back to the latest talk before it answers.
pub fn user_prompt(
    language: &str,
    meeting_context: &str,
    auto_context: &str,
    window: &TranscriptWindow,
    already_shown: &[String],
    sources: &str,
) -> String {
    let mut recent = String::new();
    for piece in window.recent() {
        recent.push_str(&format!("[{}] {}\n", piece.source, piece.text.trim()));
    }
    let shown = if already_shown.is_empty() {
        "(nenhuma)".to_string()
    } else {
        already_shown
            .iter()
            .map(|line| format!("- {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let auto = if auto_context.trim().is_empty() {
        String::new()
    } else {
        format!("{}\n\n", auto_context.trim())
    };
    format!(
        "Idioma das sugestões: {language}\n\nContexto da reunião (pauta):\n{context}\n\nResumo do que ficou de fora da janela recente:\n{earlier}\n\nTrecho recente (o rótulo entre colchetes é quem falou; Você ou mic é o usuário):\n{recent}\n\n{auto}Fontes da internet (use o link se explicar um item de contexto):\n{sources}\n\nSugestões já mostradas:\n{shown}\n\n{closing}\n",
        language = if language.trim().is_empty() { "pt-BR" } else { language.trim() },
        context = if meeting_context.trim().is_empty() { "(não informado)" } else { meeting_context.trim() },
        auto = auto,
        earlier = if window.earlier_summary().trim().is_empty() { "(nada)" } else { window.earlier_summary().trim() },
        recent = if recent.trim().is_empty() { "(vazio)" } else { recent.trim() },
        sources = if sources.trim().is_empty() { "(nenhuma)" } else { sources.trim() },
        shown = shown,
        closing = closing_line(window, auto_context),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live_assist::window::{TranscriptPiece, TranscriptWindow};

    fn window() -> TranscriptWindow {
        let mut window = TranscriptWindow::default();
        window.push(TranscriptPiece {
            at: 1.0,
            source: "system".to_string(),
            text: "O SLA é de 99,9%.".to_string(),
        });
        window
    }

    #[test]
    fn prompt_carries_language_context_and_sources() {
        let prompt = user_prompt("pt-BR", "Cliente Aurora, fechar proposta", "", &window(), &[], "");
        assert!(prompt.contains("pt-BR"));
        assert!(prompt.contains("Cliente Aurora"));
        assert!(prompt.contains("[system] O SLA é de 99,9%."));
        assert!(system_prompt().contains("\"perguntas\""));
        // No automatic context: no empty block is left behind.
        assert!(!prompt.contains("\n\n\n"));
    }

    #[test]
    fn system_prompt_asks_for_grounded_context_with_origin() {
        let system = system_prompt();
        assert!(system.contains("contexto é a lista mais importante"));
        // Plain strings: asking a 3B model for objects made it ramble and break the JSON.
        assert!(!system.contains("origem\""));
        for label in ["glossário", "perfil do dono", "reunião de 12/11", "Wikipédia", "reuniões anteriores"] {
            assert!(system.contains(label), "missing origin label {label}");
        }
        assert!(system.contains("não invente fatos"));
        // Paid on every call: keep it short for a 3B model on an 8 GB machine.
        assert!(system.chars().count() <= SYSTEM_PROMPT_MAX_CHARS, "{}", system.chars().count());
        // No dash punctuation in text the model may copy to the owner.
        assert!(!system.contains('—') && !system.contains('–'));
    }

    #[test]
    fn what_changes_on_every_call_sits_after_the_talk() {
        let auto = "Dados desta reunião:\nCliente: Aurora | Projeto: Portal\n\nReuniões anteriores com Aurora:\n- [reunião de 12/11] Pendência: enviar a proposta";
        let prompt = user_prompt(
            "pt-BR",
            "Renovação",
            auto,
            &window(),
            &["Qual é o prazo?".to_string()],
            "- [Wikipédia] SLA é um acordo https://pt.wikipedia.org/wiki/SLA",
        );
        let position = |needle: &str| prompt.find(needle).unwrap_or_else(|| panic!("missing {needle}"));
        assert!(position("Contexto da reunião (pauta)") < position("Trecho recente (o rótulo"));
        assert!(position("[system] O SLA é de 99,9%.") < position("Dados desta reunião"));
        assert!(position("[reunião de 12/11] Pendência") < position("Fontes da internet"));
        assert!(position("[Wikipédia]") < position("Sugestões já mostradas"));
        assert!(position("Sugestões já mostradas") < position("A última fala foi: \"O SLA é de 99,9%.\""));
    }

    fn closing_of(lines: &[(&str, &str)], auto: &str) -> String {
        let mut window = TranscriptWindow::default();
        for (index, (source, text)) in lines.iter().enumerate() {
            window.push(TranscriptPiece { at: index as f64, source: source.to_string(), text: text.to_string() });
        }
        closing_line(&window, auto)
    }

    #[test]
    fn a_question_to_the_owner_asks_for_an_answer_to_who_asked() {
        let closing = closing_of(&[("Você", "Bom dia."), ("Ana", "Tudo certo. Vocês fazem backup de banco? É urgente.")], "");
        assert!(closing.starts_with("Ana acabou de perguntar: \"Vocês fazem backup de banco?\""), "{closing}");
        assert!(closing.contains("Para Ana:"));
        // The answer still comes when someone else adds a remark after the question.
        assert!(closing_of(&[("Ana", "Qual é o prazo?"), ("Bruno", "Boa pergunta.")], "").starts_with("Ana acabou"));
        // Without a name there is nobody to address.
        let unnamed = closing_of(&[("system", "Qual é o prazo?")], "");
        assert!(unnamed.starts_with("Outra pessoa acabou") && !unnamed.contains("Para "), "{unnamed}");
    }

    #[test]
    fn only_the_bare_i_will_check_answer_is_hidden() {
        for text in ["Para Ana: vou confirmar e te retorno.", "Vou confirmar com o time e te retorno"] {
            assert!(is_placeholder_answer(text), "{text}");
        }
        for text in ["Para Ana: não alugamos gerador, mas vou confirmar e te retorno.", "Para Ana: sim, fazemos backup."] {
            assert!(!is_placeholder_answer(text), "{text}");
        }
    }

    #[test]
    fn small_talk_own_questions_and_answered_ones_ask_for_no_answer() {
        for lines in [
            &[("Ana", "Vocês estão me ouvindo bem?")][..],
            &[("Ana", "Bom dia, tudo certo?")],
            &[("Você", "Qual é o prazo?")],
            &[("Ana", "Qual é o prazo?"), ("Você", "Sexta-feira.")],
            &[("Ana", "O contrato saiu.")],
        ] {
            assert!(closing_of(lines, "").contains("respostas fica vazio"), "{lines:?}");
        }
    }

    #[test]
    fn a_glossary_term_just_said_is_pointed_out() {
        let auto = "Perfil do dono:\nEmpresa: X\n\nGlossário:\n- SLA: prazo de atendimento\n- RTO: tempo de volta\n\nReuniões anteriores:\n- SLA: outro";
        let closing = closing_of(&[("Ana", "O nosso SLA estourou de novo.")], auto);
        assert!(closing.contains("A fala cita SLA: explique"), "{closing}");
        assert!(!closing.contains("RTO"));
    }

    #[test]
    fn a_new_line_of_talk_keeps_everything_before_it_unchanged() {
        let mut talk = window();
        let before = user_prompt("pt-BR", "Renovação", "Glossário:\n- SLA: acordo", &talk, &["Qual é o prazo?".to_string()], "");
        talk.push(TranscriptPiece {
            at: 9.0,
            source: "mic".to_string(),
            text: "E a multa?".to_string(),
        });
        // Different automatic context, sources and shown suggestions, as in a real next call.
        let after = user_prompt("pt-BR", "Renovação", "Reuniões anteriores:\n- multa de 2%", &talk, &[], "- [Wikipédia] Multa");
        let shared = before.find("[system] O SLA é de 99,9%.").unwrap() + "[system] O SLA é de 99,9%.".len();
        assert_eq!(&before[..shared], &after[..shared]);
        assert!(after[shared..].starts_with("\n[mic] E a multa?"));
    }
}
