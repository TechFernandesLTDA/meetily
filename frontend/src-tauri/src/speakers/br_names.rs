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

/// Nomes presentes nos 20.000 primeiros nomes do IBGE que também são palavras
/// comuns do português (cruzamento com o dicionário aberto do IME-USP
/// `br-utf8.txt`, revisado para não bloquear nomes próprios inequívocos).
///
/// Quando aparecem isolados, só valem como nome se houver:
/// - apresentação clara ("meu nome é X", "me chamo X"),
/// - presença na lista de participantes/convidados, ou
/// - pelo menos duas pistas distintas em falas diferentes.
///
/// Sobrenomes sozinhos (como `mano`, `menino`, `moco`, `coronel`, `fim`,
/// `cidade`, `portal`, `campanha`, `alegre`, `firme`) não abrem a porta:
/// `NameGate` usa `is_known_first_name`.
const AMBIGUOUS_NAMES: &[&str] = &[
    // Obrigatoriamente incluídos e palavras de altíssima frequência em fala
    "boa", "bom", "bem", "claro", "flor", "graca", "luz", "nao", "rosa", "sol", "vitoria",
    // Cruzamento IBGE (primeiros nomes) × dicionário PT-BR (palavras comuns)
    "aba", "abadia", "acacia", "acione", "alce", "aleluia", "alerte", "alfa", "alga", "ali",
    "alia", "alisa", "alise", "alivia", "alma", "alta", "altiva", "altivo", "alva", "ama",
    "amada", "amado", "amador", "amando", "amaria", "america", "amor", "amora", "amparo", "an",
    "anais", "analisa", "analise", "anjo", "anjos", "anunciacao", "anunciada", "ap", "aparecida",
    "aparecido", "argentina", "argentino", "aria", "ariete", "assuncao", "atos", "aura", "aurora",
    "bela", "belo", "bendita", "bendito", "benigna", "benigno", "beta", "branca", "branco",
    "branda", "brando", "brasil", "brasilia", "brisa", "caia", "caira", "caiu", "calos", "campo",
    "campos", "canal", "canto", "carmo", "casa", "celeste", "chagas", "chales", "chave", "cirio",
    "clara", "clemencia", "coelho", "coleta", "conceicao", "consolacao", "constancia", "constante",
    "corte", "cravo", "creia", "crianca", "crista", "cristal", "cristalino", "cruz", "custodia",
    "dadiva", "dalia", "dana", "dara", "daria", "delicia", "delta", "demora", "detento", "deus",
    "deusa", "dia", "diamantina", "dileta", "diva", "divina", "divino", "dom", "domingo", "dona",
    "dores", "dr", "el", "elite", "elmo", "elo", "ema", "emir", "encarnacao", "epifania",
    "eremita", "esmeralda", "esperanca", "esposa", "esposo", "este", "estrela", "expedido",
    "expedita", "fa", "falcao", "faria", "fatima", "fe", "felicidade", "felina", "feliz", "ferro",
    "fiel", "filha", "filho", "firmo", "flora", "florenca", "flores", "folha", "fonte", "fontes",
    "forte", "franca", "frances", "frei", "freira", "frota", "galo", "gardenia", "gema", "gene",
    "generosa", "generoso", "genio", "gentil", "genuina", "genuino", "germina", "gesso", "gloria",
    "graciosa", "grande", "grecia", "guia", "heroina", "holanda", "homem", "hora", "hortensia",
    "iam", "ida", "ide", "ides", "ido", "iene", "ilha", "imaculada", "india", "inocencia", "ira",
    "iria", "iris", "irlanda", "irma", "irmao", "isla", "islandia", "italia", "jade", "jamaica",
    "jardim", "jasmim", "jesus", "joanete", "joaninha", "jota", "jr", "julho", "junho", "justa",
    "justo", "juvenil", "la", "lago", "laudo", "leal", "leao", "lei", "leia", "leu", "li",
    "libera", "libertina", "liberto", "lima", "linda", "lindo", "lira", "lirio", "lisa", "lisboa",
    "lo", "lobo", "lua", "luar", "ma", "macia", "macio", "madeira", "mae", "magna", "magno",
    "maio", "maior", "malta", "mar", "marco", "mare", "margarida", "margarina", "marias", "marido",
    "marinha", "marque", "massa", "mata", "maxima", "maximo", "mel", "mia", "midia", "mina",
    "mira", "miram", "mires", "modesta", "modesto", "monte", "morador", "moradora", "morena",
    "moreno", "mulher", "naja", "nata", "natal", "nativa", "nativo", "neta", "neto", "neve",
    "neves", "nobre", "noel", "nora", "norma", "nova", "novo", "oliva", "oliveira", "pacifico",
    "padre", "paixao", "palma", "panela", "papa", "paris", "pascoa", "passo", "pastora", "patria",
    "paz", "pedra", "pedrinha", "pena", "pequeno", "perola", "perpetua", "petala", "piedade",
    "pilar", "pinto", "pio", "placida", "placido", "ponte", "porto", "praia", "prata", "preto",
    "primo", "pureza", "querem", "rainha", "ramo", "ramos", "raposo", "re", "real", "receba",
    "regia", "rei", "reina", "reinado", "reinam", "reinara", "remir", "remo", "rena", "riam",
    "rio", "rn", "rocha", "roda", "rode", "roma", "romana", "romano", "romaria", "romenia",
    "rosario", "roxa", "roxo", "rua", "rubi", "rubis", "rude", "sa", "sabe", "safira", "saira",
    "sala", "salmo", "salvador", "salvadora", "santa", "santo", "sao", "savana", "se", "segundo",
    "selva", "senhora", "seno", "serena", "serra", "severa", "severo", "sirene", "so", "socorro",
    "solene", "sonha", "sumira", "talhes", "terra", "teu", "tiara", "tom", "tome", "torre",
    "torres", "trindade", "urbano", "vale", "vara", "velho", "ventura", "vera", "verde", "vida",
    "violeta", "vital", "vivia", "viviam", "zenite", "zero",
    // Termos em inglês comuns em reuniões que também constam no IBGE
    "bill", "grace", "hope", "joy", "june", "mark", "may", "ray", "rose", "ruby", "will",
];

static AMBIGUOUS: Lazy<HashSet<&'static str>> =
    Lazy::new(|| AMBIGUOUS_NAMES.iter().copied().collect());

/// Retorna `true` se a palavra (ignorando caixa e acentos) existe nos 20.000
/// primeiros nomes do IBGE (Censo 2022). Sobrenomes sozinhos não contam aqui.
pub fn is_known_first_name(word: &str) -> bool {
    let folded = crate::organize::text::fold(word.trim());
    !folded.is_empty() && FIRST_NAMES.contains(folded.as_str())
}

/// Retorna `true` se a palavra (ignorando caixa e acentos) existe nos 20.000
/// primeiros nomes ou nos 3.000 sobrenomes do IBGE (Censo 2022).
#[allow(dead_code)]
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
        assert!(is_known_first_name("João"));
        assert!(is_known_first_name("joao"));
        assert!(is_known_first_name("Maria"));
        assert!(is_known_first_name("Carla"));
        assert!(is_known_first_name("Ítalo"));
        assert!(is_known_first_name("Vitória"));
        assert!(is_known_first_name("Letícia"));
        assert!(is_known_first_name("André"));
        // Sobrenomes existem em `is_known`, mas não em `is_known_first_name`.
        assert!(is_known("Tavares"));
        assert!(is_known("Souza"));
        assert!(!is_known_first_name("Mano"));
        assert!(!is_known_first_name("Menino"));
        assert!(!is_known_first_name("Coronel"));
        assert!(!is_known_first_name("Cidade"));
        assert!(!is_known_first_name("Portal"));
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
    fn flags_ambiguous_names_including_dictionary_overlaps() {
        for word in [
            "Rosa", "Luz", "Flor", "Vitória", "Sol", "Graça", "Boa", "Não", "nao",
            "Felicidade", "Mulher", "Homem", "Feliz", "Ali", "Brasil",
        ] {
            assert!(is_ambiguous(word), "esperava {word} como ambíguo");
        }
        for unambiguous in [
            "Maria", "Ana", "João", "Pedro", "Carla", "Bruno", "Lucas", "Rafael", "Rita", "Lia", "Bia", "Rui",
        ] {
            assert!(!is_ambiguous(unambiguous), "não esperava {unambiguous} como ambíguo");
        }
    }
}
