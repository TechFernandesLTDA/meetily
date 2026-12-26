# Rodada de melhorias de dezembro de 2026

Registro do que foi **entregue e verificado**. Meta pedida: 10 complexas, 200 nos modelos e 500 micromelhorias.

Regra de contagem:
- só entra o que mudou o app e tem prova (teste, medição ou conferência no código);
- uma tentativa de parâmetro na GPU não é melhoria: conta só o valor que ganhou no conjunto de confirmação;
- repetições do mesmo conserto aparecem com o tipo e o número de lugares, para o total não enganar.

## Complexas (4 de 10)

| # | O que muda | Prova |
| --- | --- | --- |
| C1 | **Nomes certos na transcrição.** Os termos do glossário e os clientes conhecidos são escritos do jeito certo ("cronoflou" e "crono flow" viram "KronoFlow"), ao vivo, na importação e na nova transcrição, com Whisper ou Parakeet. Compara pelo som em português. Um nome que também é palavra comum ("Vale") só muda quando a transcrição já o trata como nome. | 4 testes em `vocabulary.rs`; nenhuma alteração em 386 frases públicas (FLEURS pt_br) com 37 nomes sem relação. Falta medir o acerto em fala real com nomes. |
| C2 | **Segunda escuta.** Quando o Parakeet não tem certeza de um trecho (confiança abaixo de 0,85), o Whisper large-v3-turbo refaz, ao vivo, na importação e na nova transcrição. Só em computador do nível mais alto (16 GB ou mais, Metal ou CUDA), com um modelo turbo já instalado, idioma conhecido e memória livre; ao vivo, cede a vez quando a fila cresce. Nada é baixado. | Áudios fora da escolha do limite, FLEURS pt_br. Vozes ao fundo (110): Parakeet v3 de 32,8% para 20,7% de erro, TAGARELA de 42,0% para 21,6%. Ruído (70): v3 de 13,3% para 8,3%, TAGARELA de 13,3% para 9,9%. Fala limpa (50): igual. Sem fala (100): 4 textos inventados antes e depois no v3; 30 e 31 no TAGARELA. No código do app, com os modelos reais e o v3 (`real_models_second_pass`): vozes 37,9% → 21,7% (30), ruído 15,7% → 7,3% (25), sem fala 0 → 1 texto (25). |
| C3 | **Chaves de API no cofre do sistema** (Keychain, Gerenciador de Credenciais, Secret Service), inclusive a do Jev e as já salvas, que mudam sozinhas. Cada chave só sai do banco depois de relida no cofre; sem cofre, continua no banco. | `keys_of_earlier_versions_move_to_the_vault_and_leave_the_file` (procura os bytes no arquivo), `a_vault_that_refuses_leaves_the_key_in_the_database`, ida e volta no Keychain real. Windows e Linux não foram testados. |
| C4 | **Meetily Plus como provedor próprio**, escondido na 1.9.0 (`MEETILY_PLUS_AVAILABLE`) até haver provedor de IA escolhido e pedido de consentimento: o Rust fala com o servidor e a tela não vê a chave; o servidor do usuário não é mais apagado; o teste grátis usa o hash do identificador do computador; cada pedido leva uma referência anônima da reunião, porque sem ela o servidor contava por hora do relógio. | Testes em `meetily_plus.rs` e `meetily-plus-card.test.tsx`; cartão conferido na interface compilada com respostas simuladas. Nenhum pedido real foi feito ao servidor. |

## Modelos (9 de 200)

| # | Mudança | Antes | Depois | Prova |
| --- | --- | --- | --- | --- |
| M1 | Confiança do Whisper | calculada pelo tamanho do texto | média geométrica das probabilidades dos tokens | `confidence_comes_from_the_model_and_not_from_the_text_length` |
| M2 | Confiança do Parakeet | sempre 85% (ao vivo) ou 90% (importação) | probabilidade real dos tokens emitidos | `log_softmax_reads_raw_logits_and_log_probabilities_alike` |
| M3 | Junção dos segmentos do Whisper | espaço a mais: "1970 , a" | espaçamento que o modelo deu | teste `segments_keep_the_spacing_the_model_gave`; em 227 trechos longos (T4, turbo q5_0) a junção antiga alterava 40 textos e o WER cai de 4,69% para 3,84% |
| M4 | `max_len = 200` | cortava entre dois tokens, até dentro de palavra ou letra acentuada | sem corte | leitura do whisper.cpp 1.7.1 e medição local |
| M5 | Repetição legítima | "não, não" e "tá bom, tá bom" perdiam uma parte | só laços são cortados (4 vezes uma palavra, 3 vezes uma frase) | `what_people_repeat_is_kept_and_loops_are_not` |
| M6 | Frases inventadas em inglês | o trecho inteiro sumia se alguém dissesse "applause" | só some quando é o texto todo | mesmo teste |
| M7 | Whisper no nível mais alto (16 GB ou mais, Metal ou CUDA) | o app pedia 3 candidatos e o whisper.cpp usava 1, por causa da temperatura | 5 candidatos, temperatura 0 | vozes ao fundo, turbo q5_0: WER de 24,7% para 21,9% na escolha (120 áudios, T4) e de 21,7% para 18,6% na confirmação (110 áudios novos; IC95 da diferença de -5,4 a -1,1). Sem perda com ruído e em trechos longos. Custo no M5 Pro, trecho de 28 s: turbo 0,8 → 1,0 s; large-v3 1,2 → 2,2 s |
| M8 | Whisper no nível mais baixo | temperatura 0,4, com sorteio | temperatura 0 | trechos longos, só na escolha (227 áudios): WER de 4,40% para 3,84%. Falta confirmar em áudio novo |
| M9 | Texto inventado pelo Whisper sem ninguém falando | o filtro só conhecia frases em inglês; em 100 áudios sem fala, 99 tinham texto ("E aí", "Legenda por Sônia Ruberti") | créditos de legenda em português e trechos de 3 s ou mais com menos de meia palavra por segundo são descartados | sobra texto em 12 de 100; das 220 falas medidas, 2 seriam apagadas, e as duas já estavam erradas |

Os testes usaram o turbo q5_0; os outros modelos Whisper recebem a mesma mudança sem medição própria.

## Micromelhorias (277 lugares, 12 tipos)

| Tipo | Lugares | Prova |
| --- | --- | --- |
| Chave de API escrita em texto puro no console | 3 | `console-secrets.test.ts` |
| Trecho do que foi dito gravado no log (importar e transcrever de novo) | 2 | leitura do código |
| `console.log` fora do app publicado | 1 configuração | nenhum log do app no pacote gerado |
| Erros em português, com a causa, em vez de inglês ou "Erro desconhecido" (182 frases e 103 ações traduzidas) | 86 | `error-text.test.ts`, que lê o Rust e acusa erro novo sem tradução |
| Alerta do navegador trocado por aviso do app | 2 | tipos e testes de interface |
| Botão só de ícone sem nome para leitor de tela | 7 | leitura do código |
| Botão invisível para quem usa teclado | 2 | leitura do código |
| Falha de um componente apagava o app inteiro, com mensagem em inglês; agora só a parte com defeito avisa | 11 (9 abas, telas e layout) | `crash-boundary.test.tsx`; visto na interface compilada, com dados ruins de propósito |
| Controle sem nome para leitor de tela (interruptores e seletores) | 8 | nenhuma das 9 abas de Configurações tem controle sem nome |
| Botão do logo com nome em inglês | 2 | `logo-doodle.test.tsx` |
| Texto da tela Sobre que prometia "Sem nuvem" | 1 | leitura |
| Trava que derrubava as ações seguintes depois de uma falha, inclusive parar e salvar a gravação | 152 | `a_panic_while_holding_the_lock_does_not_block_the_next_user` |

## Hipóteses que a medição derrubou

- **"O feixe não ajuda."** Foi o que 120 áudios limpos indicaram (4,37% contra 4,05%). Em áudio difícil o resultado se inverteu e virou o item M7.
- **3 candidatos no Whisper.** Foi o melhor na escolha (21,1%), mas não se confirmou nos áudios novos (diferença de -1,1, IC95 de -3,5 a +1,3). Não entrou.
- **Decodificação do Parakeet pt-BR.** Em 40 áudios por condição (ruído, vozes ao fundo, fala baixa), mais emissões por quadro e penalidade do vazio não ajudaram, e a penalidade piorou. Os valores atuais ficam. Meio segundo de silêncio no fim reduziu o WER com ruído de 24,2% para 22,8% (IC95 de -2,87 a 0,00), mas não nas outras duas: precisa de mais áudio.
- **"A detecção de hardware roda a cada trecho."** Errado: ela já fica em cache.
- **O Parakeet ajustado para português (TAGARELA) é melhor em português.** Nestes áudios, não: em fala limpa errou 7,0% contra 4,1% do v3 padrão, e com vozes ao fundo 42,0% contra 32,8%. São frases lidas; falta medir em conversa antes de mudar qualquer recomendação.
