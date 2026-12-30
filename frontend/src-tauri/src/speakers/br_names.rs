//! Banco offline de nomes e sobrenomes brasileiros (IBGE, Censo 2022).
//!
//! Os arquivos TSV são gerados por `scripts/baixar-nomes-ibge.py` e embutidos
//! no binário com `include_str!`. O app nunca acessa a API do IBGE em execução.
//!
//! Os dados do IBGE vêm em minúsculas e sem acentos, então a comparação usa
//! `crate::organize::text::fold`. A exibição mantém sempre o texto ouvido.

use std::collections::HashSet;

use once_cell::sync::Lazy;

const NAMES_TSV: &str = include_str!("data/ibge_nomes.tsv");
const SURNAMES_TSV: &str = include_str!("data/ibge_sobrenomes.tsv");

fn parse_tsv_keys(tsv: &'static str) -> HashSet<&'static str> {
    tsv.lines()
        .filter_map(|line| {
            let word = line.split('\t').next()?.trim();
            (!word.is_empty()).then_some(word)
        })
        .collect()
}

static FIRST_NAMES: Lazy<HashSet<&'static str>> = Lazy::new(|| parse_tsv_keys(NAMES_TSV));
static SURNAMES: Lazy<HashSet<&'static str>> = Lazy::new(|| parse_tsv_keys(SURNAMES_TSV));

/// Nomes e sobrenomes presentes no ranking do IBGE que também são palavras
/// comuns do português (ou artigos/siglas/verbos/cores/lugares frequentes em
/// reuniões). Quando aparecem isolados, só valem como nome se houver:
/// - apresentação clara ("meu nome é X", "me chamo X"),
/// - presença na lista de participantes/convidados, ou
/// - pelo menos duas pistas diferentes na conversa.
///
/// Lista mantida em minúsculas e sem acentos, ordenada para facilitar revisão.
const AMBIGUOUS_NAMES: &[&str] = &[
    // Obrigatoriamente incluídos e palavras de altíssima frequência em fala
    "boa", "bom", "bem", "claro", "flor", "graca", "luz", "nao", "rosa", "sol", "vitoria",
    // Artigos, preposições, pronomes, advérbios e siglas curtas no IBGE
    "an", "ap", "dr", "el", "este", "jr", "la", "ma", "re", "rn", "sa", "se", "so",
    // Verbos / expressões comuns em reuniões
    "corte", "faria", "maior", "massa", "passo", "sabe", "tome", "vale",
    // Cores, adjetivos e virtudes
    "alta", "amor", "bela", "belo", "branca", "branco", "clara", "esperanca", "fe", "fiel",
    "forte", "gloria", "grande", "leal", "linda", "lindo", "nobre", "nova", "novo", "paz",
    "pequeno", "preto", "real", "roxa", "roxo", "velho", "verde", "vida", "vital",
    // Natureza, flores, animais, meses e datas
    "abril", "acacia", "alma", "aurora", "brisa", "campo", "campos", "celeste", "coelho",
    "cravo", "dalia", "dia", "domingo", "estrela", "fa", "falcao", "ferro", "folha", "fonte",
    "fontes", "galo", "hora", "hortensia", "ilha", "iris", "jasmim", "julho", "junho", "lago",
    "leao", "lobo", "lua", "madeira", "maio", "mar", "margarida", "mel", "monte", "natal",
    "neve", "neves", "palma", "pascoa", "pedra", "pena", "pinto", "ponte", "porto", "praia",
    "prata", "ramo", "ramos", "raposo", "rio", "rocha", "serra", "terra", "torre", "torres",
    "violeta", "zero",
    // Substantivos / termos de negócio, lugares e família/tratamento
    "anjo", "anjos", "bahia", "brasil", "canal", "canto", "casa", "chave", "conceicao", "cruz",
    "deus", "dona", "filha", "filho", "franca", "freira", "frota", "guia", "irma", "irmao",
    "italia", "jardim", "jesus", "lisboa", "mae", "mata", "neta", "neto", "padre", "papa",
    "paris", "piedade", "rainha", "rei", "roda", "roma", "sala", "santa", "santo", "senhora",
    "socorro",
    // Termos em inglês que também aparecem em reuniões e no IBGE
    "bill", "grace", "hope", "joy", "june", "mark", "may", "ray", "rose", "ruby", "will",
];

static AMBIGUOUS: Lazy<HashSet<&'static str>> =
    Lazy::new(|| AMBIGUOUS_NAMES.iter().copied().collect());

/// Retorna `true` se a palavra (ignorando caixa e acentos) existe nos 20.000
/// primeiros nomes ou nos 3.000 sobrenomes do IBGE (Censo 2022).
pub fn is_known(word: &str) -> bool {
    let folded = crate::organize::text::fold(word.trim());
    !folded.is_empty() && (FIRST_NAMES.contains(folded.as_str()) || SURNAMES.contains(folded.as_str()))
}

/// Retorna `true` se a palavra também é uma palavra comum do português e
/// exige evidência reforçada para ser sugerida como nome de pessoa.
pub fn is_ambiguous(word: &str) -> bool {
    let folded = crate::organize::text::fold(word.trim());
    !folded.is_empty() && AMBIGUOUS.contains(folded.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_full_ibge_ranking() {
        assert_eq!(FIRST_NAMES.len(), 20_000);
        assert_eq!(SURNAMES.len(), 3_000);
    }

    #[test]
    fn recognizes_brazilian_names_with_and_without_accents() {
        assert!(is_known("João"));
        assert!(is_known("joao"));
        assert!(is_known("Maria"));
        assert!(is_known("Carla"));
        assert!(is_known("Ítalo"));
        assert!(is_known("Tavares"));
        assert!(is_known("Souza"));
        assert!(is_known("Vitória"));
        assert!(is_known("Letícia"));
        assert!(is_known("André"));
    }

    #[test]
    fn rejects_common_non_names_absent_from_ibge() {
        assert!(!is_known("Consegue"));
        assert!(!is_known("Aí"));
        assert!(!is_known("Acho"));
        assert!(!is_known("Olha"));
        assert!(!is_known("Beleza"));
        assert!(!is_known("Veja"));
        assert!(!is_known("Entendi"));
        assert!(!is_known(""));
    }

    #[test]
    fn flags_ambiguous_names_including_required_words() {
        for word in ["Rosa", "Luz", "Flor", "Vitória", "Sol", "Graça", "Boa", "Não", "nao"] {
            assert!(is_ambiguous(word), "esperava {word} como ambíguo");
        }
        for unambiguous in ["Maria", "Ana", "João", "Pedro", "Carla", "Bruno", "Lucas", "Rafael", "Rita", "Lia", "Bia", "Rui", "Tavares"] {
            assert!(!is_ambiguous(unambiguous), "não esperava {unambiguous} como ambíguo");
        }
    }
}
