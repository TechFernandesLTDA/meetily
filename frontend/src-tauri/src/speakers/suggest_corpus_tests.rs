// Conjunto de 48 conversas inventadas em português para medir a precisão das
// sugestões de nome (PR 1: banco IBGE + regra da porta; PR 2: nota por conversa inteira).
//
// Todos os nomes, falas e cenários são 100% fictícios.

struct Case {
    id: &'static str,
    turns: Vec<Turn>,
    participants: Vec<&'static str>,
    saved_voices: Vec<&'static str>,
    glossary: Vec<&'static str>,
    /// `(speaker_key, nome)` esperado. Vazio quando nenhuma sugestão deve aparecer.
    expected: Vec<(&'static str, &'static str)>,
}

fn t(key: &str, label: &str, text: &str) -> Turn {
    Turn {
        speaker_key: key.into(),
        label: label.into(),
        text: text.into(),
        start_time: None,
    }
}

fn ta(key: &str, label: &str, text: &str, seconds: f64) -> Turn {
    Turn {
        speaker_key: key.into(),
        label: label.into(),
        text: text.into(),
        start_time: Some(seconds),
    }
}

fn no_named(_: &str) -> bool {
    false
}

fn build_corpus() -> Vec<Case> {
    vec![
        // --- 1..10: Armadilhas de vocativo falso no início da frase ---
        Case {
            id: "armadilha_consegue",
            turns: vec![
                t("system:1", "Pessoa 1", "Consegue, você me ouve bem?"),
                t("system:2", "Pessoa 2", "Ouço sim, pode continuar."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_ai",
            turns: vec![
                t("system:1", "Pessoa 1", "Aí, como ficou o prazo da entrega?"),
                t("system:2", "Pessoa 2", "Ficou para quarta-feira."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_acho",
            turns: vec![
                t("system:1", "Pessoa 1", "Acho, tem que ver esse ponto com calma."),
                t("system:2", "Pessoa 2", "Concordo, vou revisar hoje."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_sabe",
            turns: vec![
                t("system:1", "Pessoa 1", "Sabe, você viu o resumo da semana?"),
                t("system:2", "Pessoa 2", "Vi sim, está tudo certo."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_pensa",
            turns: vec![
                t("system:1", "Pessoa 1", "Pensa, o que acha dessa proposta?"),
                t("system:2", "Pessoa 2", "Parece viável."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_espera",
            turns: vec![
                t("system:1", "Pessoa 1", "Espera, você pode voltar no slide anterior?"),
                t("system:2", "Pessoa 2", "Claro, voltei."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_entao_como",
            turns: vec![
                t("system:1", "Pessoa 1", "Percebe, como isso impacta o cronograma?"),
                t("system:2", "Pessoa 2", "Aumenta em dois dias."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_lembra",
            turns: vec![
                t("system:1", "Pessoa 1", "Lembra, você prometeu validar a planilha?"),
                t("system:2", "Pessoa 2", "Lembro sim, mando até as cinco."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_ouve",
            turns: vec![
                t("system:1", "Pessoa 1", "Ouve, consegue compartilhar a tela?"),
                t("system:2", "Pessoa 2", "Vou compartilhar agora."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "armadilha_palavra_desconhecida",
            turns: vec![
                t("system:1", "Pessoa 1", "Zorblax, você pode confirmar o horário?"),
                t("system:2", "Pessoa 2", "Confirmado para as dez."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        // --- 11..18: Nomes ambíguos (existem no IBGE) usados como palavra comum ---
        Case {
            id: "ambiguo_rosa_cor",
            turns: vec![
                t("system:1", "Pessoa 1", "Rosa, você prefere esse tom na capa?"),
                t("system:2", "Pessoa 2", "Prefiro azul mais claro."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_luz_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Luz, como está o brilho da sua câmera?"),
                t("system:2", "Pessoa 2", "Acho que ficou melhor agora."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_flor_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Flor, tem que regar toda manhã?"),
                t("system:2", "Pessoa 2", "Sim, duas vezes na semana basta."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_vitoria_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Vitória, como foi o jogo de ontem?"),
                t("system:2", "Pessoa 2", "Foi dois a um."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_sol_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Sol, você conseguiu sair antes da chuva?"),
                t("system:2", "Pessoa 2", "Consegui por pouco."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_graca_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Graça, tem que rir para não chorar."),
                t("system:2", "Pessoa 2", "Verdade, faz parte."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_boa_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Boa, você resolveu rápido esse erro."),
                t("system:2", "Pessoa 2", "Foi tranquilo, valeu."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_nao_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Não, você não precisa enviar hoje."),
                t("system:2", "Pessoa 2", "Ótimo, mando amanhã cedo."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        // --- 19..22: Outras palavras comuns que constam no IBGE ---
        Case {
            id: "ambiguo_claro_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Claro, pode seguir para o próximo tópico."),
                t("system:2", "Pessoa 2", "Seguindo então."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_faria_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Faria, como você sugere organizar isso?"),
                t("system:2", "Pessoa 2", "Eu separaria por etapa."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_vale_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Vale, qual é o saldo do projeto?"),
                t("system:2", "Pessoa 2", "Ainda temos margem."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "ambiguo_passo_comum",
            turns: vec![
                t("system:1", "Pessoa 1", "Passo, pode continuar com a apresentação."),
                t("system:2", "Pessoa 2", "Certo, vou avançar."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        // --- 23..26: Nomes ambíguos usados legitimamente ---
        Case {
            id: "ambiguo_rosa_apresentacao",
            turns: vec![
                t("system:1", "Pessoa 1", "Olá pessoal, meu nome é Rosa e cuido do atendimento."),
                t("system:2", "Pessoa 2", "Prazer em conhecer."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Rosa")],
        },
        Case {
            id: "ambiguo_vitoria_participante_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "Vitória, o que você achou do relatório?"),
                t("system:2", "Pessoa 2", "Ficou bem completo."),
                t("system:1", "Pessoa 1", "Vou compartilhar a planilha."),
                t("system:2", "Pessoa 2", "Aqui estão os ajustes finais."),
                t("system:1", "Pessoa 1", "Obrigada, Vitória."),
            ],
            participants: vec!["Vitória Lima"],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "Vitória Lima")],
        },
        Case {
            id: "ambiguo_sol_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "Terminei o levantamento dos custos."),
                t("system:2", "Pessoa 2", "Obrigada, Sol."),
                t("system:2", "Pessoa 2", "Sol, você pode comentar o prazo?"),
                t("system:1", "Pessoa 1", "Consigo entregar na sexta."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Sol")],
        },
        Case {
            id: "ambiguo_flor_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "Passo a palavra para a Flor."),
                t("system:2", "Pessoa 2", "Vou apresentar os resultados."),
                t("system:1", "Pessoa 1", "Ótimo, pode seguir."),
                t("system:2", "Pessoa 2", "Fechei a análise de custos."),
                t("system:1", "Pessoa 1", "Obrigada, Flor."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "Flor")],
        },
        // --- 27..30: Nomes raros/estrangeiros ---
        Case {
            id: "estrangeiro_keiko_apresentacao",
            turns: vec![
                t("system:1", "Pessoa 1", "Bom dia, me chamo Keiko e estou no time de produto."),
                t("system:2", "Pessoa 2", "Bem-vinda!"),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Keiko")],
        },
        Case {
            id: "estrangeiro_yannick_apresentacao",
            turns: vec![
                t("system:1", "Pessoa 1", "Oi, meu nome é Yannick."),
                t("system:2", "Pessoa 2", "Tudo certo, vamos começar."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Yannick")],
        },
        Case {
            id: "estrangeiro_sem_apresentacao_sem_lista",
            turns: vec![
                t("system:1", "Pessoa 1", "Enviei o rascunho ontem."),
                t("system:2", "Pessoa 2", "Obrigado, Xyzqwert."),
                t("system:2", "Pessoa 2", "Xyzqwert, pode revisar?"),
                t("system:1", "Pessoa 1", "Posso sim."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "estrangeiro_aylin_participante_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "Fiz os ajustes na tela."),
                t("system:2", "Pessoa 2", "Obrigada, Aylin."),
                t("system:2", "Pessoa 2", "Aylin, consegue validar hoje?"),
                t("system:1", "Pessoa 1", "Consigo sim."),
            ],
            participants: vec!["Aylin Demir"],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Aylin Demir")],
        },
        // --- 31..32: Voz salva e glossário passando pela regra da porta ---
        Case {
            id: "voz_salva_libera_nome_raro_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "Já subi a atualização."),
                t("system:2", "Pessoa 2", "Obrigado, Thorsten."),
                t("system:2", "Pessoa 2", "Thorsten, pode abrir a próxima tela?"),
                t("system:1", "Pessoa 1", "Abrindo agora."),
            ],
            participants: vec![],
            saved_voices: vec!["Thorsten"],
            glossary: vec![],
            expected: vec![("system:1", "Thorsten")],
        },
        Case {
            id: "glossario_libera_nome_raro_duas_pistas",
            turns: vec![
                t("system:1", "Pessoa 1", "A documentação está atualizada."),
                t("system:2", "Pessoa 2", "Valeu, Mirella."),
                t("system:2", "Pessoa 2", "Mirella, o que você acha do cronograma?"),
                t("system:1", "Pessoa 1", "Parece bem realista."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec!["Mirella"],
            expected: vec![("system:1", "Mirella")],
        },
        // --- 33..42: Conversas normais em português (com e sem acento) ---
        Case {
            id: "normal_joao_apresentacao",
            turns: vec![
                t("system:1", "Pessoa 1", "Bom dia a todos, meu nome é João e vou conduzir a pauta."),
                t("system:2", "Pessoa 2", "Bom dia!"),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "João")],
        },
        Case {
            id: "normal_jose_agradecido_uma_vez_nao_basta",
            turns: vec![
                t("system:1", "Pessoa 1", "Fechei os números do mês."),
                t("system:2", "Pessoa 2", "Obrigado, José."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "normal_andre_passagem_mais_agradecimento",
            turns: vec![
                t("system:1", "Pessoa 1", "Passo a palavra para o André."),
                t("system:2", "Pessoa 2", "Obrigado, vou compartilhar o gráfico."),
                t("system:1", "Pessoa 1", "Estou vendo aqui."),
                t("system:2", "Pessoa 2", "Os dados estão atualizados."),
                t("system:1", "Pessoa 1", "Valeu, André."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "André")],
        },
        Case {
            id: "normal_monica_duas_perguntas",
            turns: vec![
                t("system:1", "Pessoa 1", "Mônica, o que você acha desse prazo?"),
                t("system:2", "Pessoa 2", "Dá para cumprir tranquilo."),
                t("system:1", "Pessoa 1", "Mônica, consegue enviar o resumo?"),
                t("system:2", "Pessoa 2", "Consigo sim."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "Mônica")],
        },
        Case {
            id: "normal_leticia_saudacao_unica_nao_basta",
            turns: vec![
                t("system:1", "Pessoa 1", "Bom dia, Letícia! Tudo certo por aí?"),
                t("system:2", "Pessoa 2", "Tudo ótimo, obrigada."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "normal_tania_passagem_mais_pergunta",
            turns: vec![
                t("system:1", "Pessoa 1", "Tânia, sua vez de mostrar o plano."),
                t("system:2", "Pessoa 2", "Perfeito, já estou abrindo aqui."),
                t("system:1", "Pessoa 1", "Tânia, pode confirmar a data?"),
                t("system:2", "Pessoa 2", "Dia quinze."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "Tânia")],
        },
        Case {
            id: "normal_carla_apresentacao_clara",
            turns: vec![
                t("system:1", "Pessoa 1", "Aqui quem fala é Carla, do setor financeiro."),
                t("system:2", "Pessoa 2", "Ótimo, pode seguir."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Carla")],
        },
        Case {
            id: "normal_bruno_agradecido_duas_vezes",
            turns: vec![
                t("system:1", "Pessoa 1", "A lista de compras já está pronta."),
                t("system:2", "Pessoa 2", "Valeu, Bruno."),
                t("system:1", "Pessoa 1", "Também revisei os valores."),
                t("system:2", "Pessoa 2", "Obrigado, Bruno."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:1", "Bruno")],
        },
        Case {
            id: "normal_rafael_pergunta_unica_nao_basta",
            turns: vec![
                t("system:1", "Pessoa 1", "Rafael, consegue validar isso até sexta?"),
                t("system:2", "Pessoa 2", "Consigo sim."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "normal_camila_saudacao_mais_obrigada",
            turns: vec![
                t("system:1", "Pessoa 1", "Olá, Camila, bom te ver na chamada."),
                t("system:2", "Pessoa 2", "Olá pessoal, já atualizei a planilha."),
                t("system:1", "Pessoa 1", "Ficou ótimo."),
                t("system:2", "Pessoa 2", "Também revisei as metas."),
                t("system:1", "Pessoa 1", "Obrigada, Camila."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![("system:2", "Camila")],
        },
        // --- 43..44: Terceira pessoa (menção indireta) ---
        Case {
            id: "terceira_pessoa_mencao_indireta_1",
            turns: vec![
                t("system:1", "Pessoa 1", "Eu falei com a Mariana ontem sobre o contrato."),
                t("system:2", "Pessoa 2", "E o que ela respondeu?"),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        Case {
            id: "terceira_pessoa_mencao_indireta_2",
            turns: vec![
                t("system:1", "Pessoa 1", "O Lucas vai entrar mais tarde na reunião."),
                t("system:2", "Pessoa 2", "Combinado, vamos começar sem ele."),
            ],
            participants: vec![],
            saved_voices: vec![],
            glossary: vec![],
            expected: vec![],
        },
        // --- 45..63: Armadilhas apontadas na validação do PR #89 ---
        Case { id: "claude_mano", turns: vec![t("system:1", "Pessoa 1", "Mano, você viu o relatório novo?"), t("system:2", "Pessoa 2", "Vi sim."), t("system:1", "Pessoa 1", "Mano, pode mandar?"), t("system:2", "Pessoa 2", "Mando.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_menino", turns: vec![t("system:1", "Pessoa 1", "Menino, como você conseguiu isso?"), t("system:2", "Pessoa 2", "Foi rápido.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_moco", turns: vec![t("system:1", "Pessoa 1", "Bom dia, Moço. Tudo bem?"), t("system:2", "Pessoa 2", "Tudo ótimo.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_coronel", turns: vec![t("system:1", "Pessoa 1", "Passo a palavra para o Coronel."), t("system:2", "Pessoa 2", "Certo, vou falar.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_fim", turns: vec![t("system:1", "Pessoa 1", "Fim, como ficou a última parte?"), t("system:2", "Pessoa 2", "Ficou pronta.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_felicidade", turns: vec![t("system:1", "Pessoa 1", "Felicidade, como é que se mede?"), t("system:2", "Pessoa 2", "Boa pergunta.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_mulher", turns: vec![t("system:1", "Pessoa 1", "Mulher, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi agora."), t("system:1", "Pessoa 1", "Mulher, pode revisar?"), t("system:2", "Pessoa 2", "Posso.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_homem", turns: vec![t("system:1", "Pessoa 1", "Homem, você viu isso hoje?"), t("system:2", "Pessoa 2", "Ainda não.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_cidade", turns: vec![t("system:1", "Pessoa 1", "Cidade, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_portal", turns: vec![t("system:1", "Pessoa 1", "Portal, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_campanha", turns: vec![t("system:1", "Pessoa 1", "Campanha, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_alegre", turns: vec![t("system:1", "Pessoa 1", "Alegre, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_feliz", turns: vec![t("system:1", "Pessoa 1", "Feliz, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_ali", turns: vec![t("system:1", "Pessoa 1", "Ali, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_firme", turns: vec![t("system:1", "Pessoa 1", "Firme, você viu isso hoje?"), t("system:2", "Pessoa 2", "Vi sim.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_aqui_e_dashboard", turns: vec![t("system:1", "Pessoa 1", "Aqui é o Dashboard da equipe, como vocês veem."), t("system:2", "Pessoa 2", "Beleza.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_aqui_e_teams", turns: vec![t("system:1", "Pessoa 1", "E aqui é o Teams que travou de novo."), t("system:2", "Pessoa 2", "Complicado.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_aqui_e_financeiro", turns: vec![t("system:1", "Pessoa 1", "Aqui é o Financeiro falando sobre os custos."), t("system:2", "Pessoa 2", "Certo.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        Case { id: "claude_aqui_e_brasil", turns: vec![t("system:1", "Pessoa 1", "No mapa, aqui é o Brasil."), t("system:2", "Pessoa 2", "Entendi.")], participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![] },
        // --- 64..70: Novos casos e regressões do PR #92 ---
        Case {
            id: "pr2_chamado_tres_vezes_com_tempo",
            turns: vec![
                ta("system:1", "Pessoa 1", "Paulo, o que você acha da meta?", 0.0),
                ta("system:2", "Pessoa 2", "Acho boa.", 4.0),
                ta("system:1", "Pessoa 1", "Boa tarde, Paulo.", 35.0),
                ta("system:2", "Pessoa 2", "Boa tarde.", 38.0),
                ta("system:1", "Pessoa 1", "Paulo, consegue fechar hoje?", 70.0),
                ta("system:2", "Pessoa 2", "Consigo sim.", 74.0),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![],
            expected: vec![("system:2", "Paulo")],
        },
        Case {
            id: "pr2_quem_chama_nao_e_o_nome",
            turns: vec![
                t("system:1", "Pessoa 1", "O Marcos não conseguiu entrar agora."),
                t("system:2", "Pessoa 2", "Obrigado, Marcos."),
                t("system:1", "Pessoa 1", "Marcos, pode esperar um minuto?"),
                t("system:2", "Pessoa 2", "Posso sim."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "pr2_empate_proximo_nao_sugere",
            turns: vec![
                t("system:2", "Pessoa 2", "Diego, o que acha?"),
                t("system:1", "Pessoa 1", "Acho bom."),
                t("system:2", "Pessoa 2", "Obrigado, Diego."),
                t("system:1", "Pessoa 1", "De nada."),
                t("system:3", "Pessoa 3", "Felipe, como ficou?"),
                t("system:1", "Pessoa 1", "Ficou certo."),
                t("system:3", "Pessoa 3", "Valeu, Felipe."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "pr2_pistas_muito_longe_no_tempo",
            turns: vec![
                ta("system:1", "Pessoa 1", "Gabriel, consegue enviar?", 0.0),
                ta("system:2", "Pessoa 2", "Envio sim.", 90.0),
                ta("system:1", "Pessoa 1", "Gabriel, obrigado pelo retorno.", 150.0),
                ta("system:2", "Pessoa 2", "Imagina.", 240.0),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "pr2_claude_duas_chamadas_uma_resposta",
            turns: vec![
                t("system:1", "Pessoa 1", "Oi, Otávio, tudo bem?"),
                t("system:1", "Pessoa 1", "Otávio, você me ouve?"),
                t("system:2", "Pessoa 2", "Estou ouvindo mal, quem está aí?"),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "pr2_claude_ela_caiu",
            turns: vec![
                t("system:1", "Pessoa 1", "Renata, você está me ouvindo?"),
                t("system:2", "Pessoa 2", "Acho que ela caiu."),
                t("system:1", "Pessoa 1", "Renata, consegue voltar?"),
                t("system:2", "Pessoa 2", "Ainda não apareceu."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "pr2_claude_empate_entre_duas_vozes",
            turns: vec![
                t("system:1", "Pessoa 1", "Bruno, o que acha?"),
                t("system:2", "Pessoa 2", "Acho bom."),
                t("system:1", "Pessoa 1", "Bruno, consegue mandar?"),
                t("system:2", "Pessoa 2", "Consigo sim."),
                t("system:1", "Pessoa 1", "Bruno, pode seguir?"),
                t("system:3", "Pessoa 3", "Seguindo."),
                t("system:1", "Pessoa 1", "Bruno, qual é o prazo?"),
                t("system:3", "Pessoa 3", "Sexta-feira."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "followup_aqui_quem_fala_o_suporte",
            turns: vec![
                t("system:1", "Pessoa 1", "Aqui quem fala é o Suporte."),
                t("system:2", "Pessoa 2", "Bom dia."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "followup_bruno_uma_resposta_dois_tipos",
            turns: vec![
                t("system:1", "Pessoa 1", "Passo a palavra para o Bruno."),
                t("system:1", "Pessoa 1", "Bruno, você está aí?"),
                t("system:2", "Pessoa 2", "Estou aqui."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
        Case {
            id: "followup_bruno_pergunta_e_obrigado_mesma_resposta",
            turns: vec![
                t("system:1", "Pessoa 1", "Bruno, você consegue abrir?"),
                t("system:2", "Pessoa 2", "Consigo."),
                t("system:1", "Pessoa 1", "Obrigado, Bruno."),
            ],
            participants: vec![], saved_voices: vec![], glossary: vec![], expected: vec![],
        },
    ]
}

#[test]
fn corpus_has_at_least_40_cases_and_zero_wrong_names() {
    let cases = build_corpus();
    assert!(cases.len() >= 40, "esperava >= 40 conversas, achou {}", cases.len());

    let mut right = 0usize;
    let mut wrong = 0usize;
    let mut missed = 0usize;
    let mut wrong_details = Vec::new();
    let mut missed_details = Vec::new();

    for case in &cases {
        let participants: Vec<String> = case.participants.iter().map(|s| s.to_string()).collect();
        let saved: Vec<String> = case.saved_voices.iter().map(|s| s.to_string()).collect();
        let glossary: Vec<String> = case.glossary.iter().map(|s| s.to_string()).collect();
        let gate = NameGate::from_context(&participants, &saved, &glossary);
        let found = suggest_with_gate(&case.turns, &no_named, &gate);
        let out = with_participants(found, &case.turns, &participants, &[], &no_named);
        let actual: Vec<(&str, &str)> = out
            .iter()
            .map(|s| (s.speaker_key.as_str(), s.name.as_str()))
            .collect();

        if actual == case.expected {
            if !case.expected.is_empty() {
                right += actual.len();
            }
        } else if actual.is_empty() && !case.expected.is_empty() {
            missed += case.expected.len();
            missed_details.push(format!("{}: esperado {:?}, veio []", case.id, case.expected));
        } else {
            wrong += 1;
            wrong_details.push(format!("{}: esperado {:?}, veio {:?}", case.id, case.expected, actual));
        }
    }

    eprintln!(
        "CORPUS ({} conversas): certos={}, errados={}, sem_sugestao={}",
        cases.len(),
        right,
        wrong,
        missed
    );
    for line in &wrong_details {
        eprintln!("  ERRADO: {line}");
    }
    for line in &missed_details {
        eprintln!("  SEM SUGESTAO: {line}");
    }
    assert_eq!(wrong, 0, "meta é ZERO nome errado: {:?}", wrong_details);
    assert_eq!(missed, 0, "esperava acertar os casos válidos: {:?}", missed_details);
}
