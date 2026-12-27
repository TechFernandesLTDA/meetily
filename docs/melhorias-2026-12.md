# Rodada de melhorias de dezembro de 2026

Registro do que foi **entregue e verificado**. Meta pedida: 10 complexas, 200 nos modelos e 500 micromelhorias.

Regra de contagem:
- só entra o que mudou o app e tem prova (teste, medição ou conferência no código);
- uma tentativa de parâmetro na GPU não é melhoria: conta só o valor que ganhou no conjunto de confirmação;
- repetições do mesmo conserto aparecem com o tipo e o número de lugares, para o total não enganar.

## Complexas (10 de 10)

| # | O que muda | Prova |
| --- | --- | --- |
| C1 | **Nomes certos na transcrição.** Os termos do glossário e os clientes conhecidos são escritos do jeito certo ("cronoflou" e "crono flow" viram "KronoFlow"), ao vivo, na importação e na nova transcrição, com Whisper ou Parakeet. Compara pelo som em português. Um nome que também é palavra comum ("Vale") só muda quando a transcrição já o trata como nome. | 4 testes em `vocabulary.rs`; nenhuma alteração em 386 frases públicas (FLEURS pt_br) com 37 nomes sem relação. Falta medir o acerto em fala real com nomes. |
| C2 | **Segunda escuta.** Quando o Parakeet não tem certeza de um trecho (confiança abaixo de 0,85), o Whisper large-v3-turbo refaz, ao vivo, na importação e na nova transcrição. Só em computador do nível mais alto (16 GB ou mais, Metal ou CUDA), com um modelo turbo já instalado, idioma conhecido e memória livre; ao vivo, cede a vez quando a fila cresce. Nada é baixado. | Áudios fora da escolha do limite, FLEURS pt_br. Vozes ao fundo (110): Parakeet v3 de 32,8% para 20,7% de erro, TAGARELA de 42,0% para 21,6%. Ruído (70): v3 de 13,3% para 8,3%, TAGARELA de 13,3% para 9,9%. Fala limpa (50): igual. Sem fala (100): 4 textos inventados antes e depois no v3; 30 e 31 no TAGARELA. No código do app, com os modelos reais e o v3 (`real_models_second_pass`): vozes 37,9% → 21,7% (30), ruído 15,7% → 7,3% (25), sem fala 0 → 1 texto (25). |
| C3 | **Chaves de API no cofre do sistema** (Keychain, Gerenciador de Credenciais, Secret Service), inclusive a do Jev e as já salvas, que mudam sozinhas. Cada chave só sai do banco depois de relida no cofre; sem cofre, continua no banco. | `keys_of_earlier_versions_move_to_the_vault_and_leave_the_file` (procura os bytes no arquivo), `a_vault_that_refuses_leaves_the_key_in_the_database`, ida e volta no Keychain real. Windows e Linux não foram testados. |
| C4 | **Meetily Plus como provedor próprio**, escondido na 1.9.0 (`MEETILY_PLUS_AVAILABLE`) até haver provedor de IA escolhido e pedido de consentimento: o Rust fala com o servidor e a tela não vê a chave; o servidor do usuário não é mais apagado; o teste grátis usa o hash do identificador do computador; cada pedido leva uma referência anônima da reunião, porque sem ela o servidor contava por hora do relógio. | Testes em `meetily_plus.rs` e `meetily-plus-card.test.tsx`; cartão conferido na interface compilada com respostas simuladas. Nenhum pedido real foi feito ao servidor. |
| C5 | **Resumo escrito direto em português.** Antes, a reunião em português era resumida em inglês e traduzida de volta, em duas gerações, e isso mudava sentidos ("fechar o contrato" virou "encerrar o contrato"). Vale para a IA local Qwen 3.5 4B, o único modelo medido; os outros seguem o caminho antigo. | 14 reuniões sintéticas com gabarito, 6 na escolha e 8 novas na confirmação (`scripts/qualidade/resumo_grade.py`). Nas 8 novas: tarefas certas de 23 para 29 em 32, decisões de 13 para 16 em 16, valores de 14 para 16 em 16, trocas de sentido de 3 para 0, nada inventado e 36,2 → 17,8 s por reunião (M5 Pro). A temperatura 0,1 entrou porque com 0,5 apareceram 2 detalhes inventados. Falta medir em reunião real. |
| C6 | **Tarefas com o prazo certo e reunião longa lida inteira.** O modelo diz o prazo como foi falado e o app faz a conta, a partir do dia da reunião (antes, do dia em que o piloto rodava). O conversor passou a entender "dia 12", "5 de janeiro" e "daqui a duas semanas". Reunião longa é lida em partes; antes, só o começo e o fim. A mesma tarefa em duas partes vira uma, com o último prazo. Vale no piloto automático e na lista de tarefas. | `scripts/qualidade/autopiloto_grade.py`, Qwen 3.5 4B, na confirmação. Curtas (8 reuniões): data certa de 9 para 32 em 32 tarefas. Longas, de cerca de uma hora (5): tarefas achadas de 12 para 17 em 20, com data certa de 3 para 17, decisões de 5 para 10 em 10; 24,9 → 39,3 s por reunião. Medido no pedido do piloto. A lista de tarefas usa as mesmas regras e foi conferida com o modelo real em uma reunião inventada (`real_builtin_model_lists_tasks_with_the_right_dates`). Com provedor pago, a reunião longa passa a gastar mais, porque o meio também é enviado. |
| C7 | **IA embutida nas tarefas, na classificação e no "Perguntar às reuniões".** Quem usava a IA do próprio app, que é o padrão, e não tinha Ollama ficava sem IA nas três; a tela de perguntas dizia usar a IA embutida e falhava. Agora ela responde, e o Ollama fica de reserva. | `the_built_in_model_of_the_summary_also_answers_tasks_and_questions` e o mesmo teste com o modelo real. Classificação e perguntas não tiveram medição de qualidade própria. |
| C8 | **Identidade Duas vozes.** Ícones de todos os tamanhos a partir de um desenho só, nome, cores e as duas vozes na Conversa e na Transcrição, no claro e no escuro. | `speaker-colors.test.ts` e `logo-doodle.test.tsx`; interface compilada com reunião de exemplo; tela inicial vista no app aberto no Mac. Ícone na barra de tarefas do Windows e no Linux não foi visto. |
| C9 | **Ajuda ao vivo que responde o que perguntam a você, com a IA do próprio app.** Antes ela só funcionava com o Ollama, e quase nunca sugeria resposta a uma pergunta. Agora o app diz ao modelo quem perguntou e o quê, aponta a sigla do glossário que acabou de ser dita e esconde o "vou confirmar e te retorno", que é o modelo dizendo que não sabe. "O que eu perdi?" e "Sugerir resposta" também usam a IA do app. | `scripts/qualidade/aovivo_grade.py`, 48 trechos inventados novos (8 de cada tipo: pergunta que o perfil responde, pergunta que ele não responde, sigla, pendência antiga, papo social, conversa solta). `llama3.2` do Ollama: de 16 para 24 certos. IA do app (Qwen 3.5 4B): 43, com 2,4 s por sugestão (M5 Pro). **Limite conhecido:** em papo social ("como foi o fim de semana?") ela ainda inventa resposta em metade dos casos. Provedores na nuvem recebem a mesma instrução e não foram medidos. Falta testar numa gravação real e em computador mais fraco, onde o limite de 20 s pode estourar. |
| C10 | **Piloto automático cujo e-mail diz o mesmo que as tarefas.** Na IA local, as tarefas saem primeiro, e o título e o e-mail são escritos a partir delas e do resumo. Antes, tudo saía junto (ou de uma segunda leitura, nas reuniões longas), e o e-mail dava tarefas à pessoa errada. | Piloto do app com a IA embutida (`real_autopilot_on_a_made_up_meeting` e `scripts/qualidade/piloto_app.py`). Antes, 6 reuniões: responsável trocado no e-mail em 2 de 22 tarefas, e em 3 de 3 numa reunião longa à parte. Depois, 6 reuniões novas: 0 de 24, com 23 de 24 tarefas de dono e data certos. Provedor pago continua com uma chamada só, para não custar mais, e não foi medido. Falta testar em reunião real. |

### Em confirmação

- **Modelo de resumo Tech Fernandes.** Dados e treino em `scripts/treino`: a ficha de fatos vem antes da conversa, então o gabarito é verificável; a prova usa assuntos, nomes e clientes que o treino não vê. Falta GPU livre.

## Modelos (14 de 200)

| # | Mudança | Antes | Depois | Prova |
| --- | --- | --- | --- | --- |
| M1 | Confiança do Whisper | calculada pelo tamanho do texto | média geométrica das probabilidades dos tokens | `confidence_comes_from_the_model_and_not_from_the_text_length` |
| M2 | Confiança do Parakeet | sempre 85% (ao vivo) ou 90% (importação) | probabilidade real dos tokens emitidos | `log_softmax_reads_raw_logits_and_log_probabilities_alike` |
| M3 | Junção dos segmentos do Whisper | espaço a mais: "1970 , a" | espaçamento que o modelo deu | teste `segments_keep_the_spacing_the_model_gave`; em 227 trechos longos (T4, turbo q5_0) a junção antiga alterava 40 textos e o WER cai de 4,69% para 3,84% |
| M4 | `max_len = 200` | cortava entre dois tokens, até dentro de palavra ou letra acentuada | sem corte | leitura do whisper.cpp 1.7.1 e medição local |
| M5 | Repetição legítima | "não, não" e "tá bom, tá bom" perdiam uma parte | só laços são cortados (4 vezes uma palavra, 3 vezes uma frase) | `what_people_repeat_is_kept_and_loops_are_not` |
| M6 | Frases inventadas em inglês | o trecho inteiro sumia se alguém dissesse "applause" | só some quando é o texto todo | mesmo teste |
| M7 | Whisper no nível mais alto (16 GB ou mais, Metal ou CUDA) | o app pedia 3 candidatos e o whisper.cpp usava 1, por causa da temperatura | 5 candidatos, temperatura 0 | vozes ao fundo, turbo q5_0: WER de 24,7% para 21,9% na escolha (120 áudios, T4) e de 21,7% para 18,6% na confirmação (110 áudios novos; IC95 da diferença de -5,4 a -1,1). Sem perda com ruído e em trechos longos. Custo no M5 Pro, trecho de 28 s: turbo 0,8 → 1,0 s; large-v3 1,2 → 2,2 s. *small* (contra a busca gulosa): ruído de 17,5% para 15,5% (IC95 de -3,6 a -0,6), vozes ao fundo sem diferença. **O *medium* fica de fora**: vozes ao fundo sem ganho (19,0% contra 24,1%, com um áudio em repetição) e 50% mais lento. *large-v3* q5_0: vozes de 17,4% para 15,8% (IC95 de -3,5 a +0,3) e ruído de 6,5% para 6,2%, sem diferença significativa. |
| M8 | Whisper fora do nível mais alto | temperatura de 0,2 a 0,4, com sorteio | busca gulosa, temperatura 0 | turbo, trechos longos (227, só na escolha): 4,40% → 3,84% contra o ajuste antigo do nível mais baixo. *small*, ruído (70): 17,5%, igual ao melhor ajuste antigo (17,5%) e melhor que o do nível mais baixo (19,6%). *small*, vozes ao fundo (110): 27,2%, contra 28,3% do melhor ajuste antigo e 31,1% do nível mais baixo. *small*, trechos longos (40): 7,6%, contra 8,0% e 8,3%; a primeira versão dava 15,1%. *base*, ruído (70): sem diferença significativa. **A primeira versão deste item (commit 4737dd5) piorou o *small* para 20,6%**, porque usava busca em feixe com 1 candidato, que não é o mesmo que busca gulosa; só o turbo tinha sido medido |
| M10 | Memória e tempo da IA local de resumo | todo pedido reservava 32 mil tokens de contexto | reserva só o necessário | um título: pico de 1,32 → 0,39 GB e 1,04 → 0,29 s (Qwen 3.5 4B, M5 Pro) |
| M11 | Resumo que passava do fim do contexto | o texto inteiro se perdia ("failed to eval") | volta o que foi escrito; uma transcrição maior que o limite dá um erro claro | medido com contexto de 512 e `the_context_fits_the_request_and_never_passes_the_limit` |
| M12 | Penalidade de repetição da IA local | cada token contava duas vezes | conta uma; alcance ajustado para manter o texto como era | documentação e código do llama.cpp |
| M9 | Texto inventado pelo Whisper sem ninguém falando | o filtro só conhecia frases em inglês; em 100 áudios sem fala, 99 tinham texto ("E aí", "Legenda por Sônia Ruberti") | créditos de legenda em português e trechos de 3 s ou mais com menos de meia palavra por segundo são descartados | sobra texto em 12 de 100; das 220 falas medidas, 2 seriam apagadas, e as duas já estavam erradas |
| M13 | Formato das respostas da IA do app na ajuda ao vivo | JSON aberto em 1 a 2 de cada 30 a 40 respostas (colchete esquecido), e a sugestão se perdia | o motor só aceita palavras que cabem no formato | 0 inválido em 176 respostas de 4 rodadas. Conferir a palavra escolhida, e não o vocabulário inteiro, evitou que uma resposta fosse de 2 para até 21 s |
| M14 | Resposta abandonada | quando um pedido passava do tempo, o motor seguia escrevendo e o pedido seguinte lia a resposta dele: tarefas de uma reunião podiam cair em outra | cada resposta leva o número do pedido, o motor para na hora e o modelo continua carregado | `real_engine_never_hands_an_abandoned_answer_to_the_next_request`, com o modelo real: resposta certa em 0,4 a 0,6 s depois do abandono |

Modelos Whisper sem medição própria: *tiny* e as versões sem compressão. Eles seguem o ajuste do modelo medido mais próximo.

## Micromelhorias (289 lugares, 19 tipos)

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
| Conselho de instalar dispositivo de áudio virtual (BlackHole), que o app não usa desde o macOS 14.2 | 2 | padrão de captura em `backend_config.rs` |
| Boas-vindas que prometiam que nada sai do computador, mesmo com IA na nuvem | 3 | leitura; tela vista no app |
| Alerta da ajuda ao vivo sem versão para o tema escuro | 1 | leitura do CSS |
| Vozes salvas que não podiam ser vistas nem apagadas | 1 | `a_saved_voice_can_be_erased_alone_or_with_all_the_others` e `saved-voices.test.tsx` |
| Botão de "dados de uso" que não fazia nada, porque o app não tem telemetria | 2 | leitura do código |
| Política de privacidade do Meetily original (telemetria inexistente, contato de outra empresa, pesquisa na internet omitida), reescrita com o que o app faz; e "Você" no e-mail para outras pessoas | 2 | código conferido, sem captura de rede; `the_owner_is_not_called_voce_in_the_email` |
| Nome técnico do provedor ("builtin-ai") na tela de perguntas | 1 | leitura |
| Trava que derrubava as ações seguintes depois de uma falha, inclusive parar e salvar a gravação | 152 | `a_panic_while_holding_the_lock_does_not_block_the_next_user` |

## Refinamentos de 27/12/2026 (656 lugares)

Pedido: 1.000. O total é o que mudou e tem prova; esta passada não achou 1.000 pontos que merecessem mudança. Ficaram de fora, para não inflar: cerca de 290 `console.log`, que o app publicado já não executa, e 71 avisos de estilo do Rust. Ramo `feat/refinamentos`, separado da 1.9.0.

| Tipo | Lugares | Prova |
| --- | --- | --- |
| Cor fixa trocada pela cor do tema (a ajuda ao vivo ignorava o tema escuro) | 71 | auditoria de contraste: nenhum texto medido abaixo de 4,5 |
| Texto apagado, vermelho de erro ou cor da marca com contraste baixo | 47 | mesma auditoria: de 11 tipos de falha para 0 |
| Letra menor que 11 px, e sugestão antiga que sumia até 40% | 4 | leitura; tela vista |
| Reticências no padrão do sistema (…) | 57 | leitura |
| Emoji trocado por ícone do app (o leitor de tela lia "foguete", "fogo") | 26 | leitura |
| Animação só do que muda, em vez de todas as propriedades | 24 | leitura |
| Texto em inglês: títulos padrão, nomes de modelo e rótulos | 15 | `device-selection.test.tsx`; leitura |
| Campo ou botão sem nome para leitor de tela | 15 | leitura do código |
| Botão pequeno com área de clique de 24 px ou mais | 15 | auditoria de tamanho |
| Alerta e confirmação do navegador, alguns mandando "ver o console" | 7 | leitura |
| Erro sem a causa em português, e data fora do formato brasileiro | 6 | leitura |
| Janela feita à mão, sem Esc nem foco preso, trocada pela padrão | 3 | leitura |
| Página de demonstração com dados falsos em inglês dentro do app | 1 | a rota não existe mais |
| **Privacidade:** nome da reunião, caminho, trecho da conversa ou pasta pessoal nos registros | 24 | `the_log_does_not_carry_the_user_folder`; nenhum caminho pessoal no registro do app aberto |
| **Segurança:** permissão de ler e gravar arquivos, de um componente que o app nem carregava | 10 | o app abre sem ela |
| **Segurança:** comando interno que ninguém chamava (um gravava em qualquer pasta) | 65 | todo comando que a interface chama continua registrado |
| Aviso do verificador do Rust corrigido em código que continua no app | 104 | `cargo clippy`: de 195 para 71 avisos, contando os que saíram com código apagado |
| Função, tipo ou exportação sem uso | 86 | compila no Mac, no Windows e no Linux |
| Arquivo sem uso | 47 | mesma compilação; cerca de 9.800 linhas de código a menos |
| Pacote instalado sem uso | 29 | compila no Mac, no Windows e no Linux; abre no Mac |

Limites: medido na interface compilada com dados inventados e numa cópia do app aberta no Mac. Depois da retirada dos pacotes, o núcleo do app foi conferido de novo pelo compilador para Windows e Linux, sem erro; o app não foi aberto nesses dois sistemas. Falta gravar uma reunião com este ramo. Oito testes saíram junto com o código que eles testavam.

## Defeitos achados na revisão da 1.9.0

Duas revisões independentes do código da versão, antes de publicar. Não contam como melhoria: a maioria nasceu nesta rodada.

| Defeito | Correção |
| --- | --- |
| Fala em chinês, japonês e tailandês era descartada como texto inventado, porque não tem espaço entre palavras. Em português, "Não. Não. Não." também sumia. | Conta caracteres nessas escritas, e só descarta quando o Whisper tem confiança abaixo de 0,8. Custo medido: 5 dos 75 textos inventados em áudio sem fala voltam a passar. |
| Tarefas diferentes viravam uma só ("Ligar para a Ana" e "Ligar para o Leo"), e "Aprovar" se juntava com "Não aprovar". | Só junta itens de partes diferentes da reunião, um precisa conter tudo o que o outro diz, e nomes próprios são comparados inteiros. |
| "Dia 10 do mês que vem" caía no mês atual. | Regra própria para "mês que vem" e "próximo mês". |
| Uma lista de tarefas pela metade tomava o lugar da completa, sem aviso. | A lista de antes fica, com aviso; sem lista anterior, a parcial aparece como parcial. |
| Um cliente "Kasa" trocava toda "casa" da transcrição. | Só nomes com maiúscula no meio ou número dispensam a maiúscula na transcrição. |
| Depois de cancelar um pedido longo, a IA do app falhava por até 30 s. | O cancelamento conta como atividade, e o app reabre o motor quando ele fecha. |
| Ajuda ao vivo parava para quem usa Ollama e não baixou o modelo do app. | Volta ao Ollama. |
| Chave do servidor próprio podia ser apagada se o cofre não respondesse. | Só apaga quando a tela conseguiu consultar o cofre. |
| Excluir uma reunião deixava áudio e transcrição no disco, e o aviso dizia que tudo tinha saído. | O aviso diz a verdade e oferece apagar os arquivos. |
| A lista inteira de clientes ia para a IA na nuvem. | Vão só os nomes que começam com o som de alguma palavra da conversa. Com 30 nomes inventados e 386 frases públicas sem relação, 5 letras iguais deixam passar 5 nomes; com 3 letras, passavam 20. |

Piloto do app medido de novo durante as correções, com 9 reuniões inventadas novas: 16 de 16 tarefas com o dono certo nas 4 curtas e 15 de 20 nas 5 longas. Entre as encontradas, 3 datas de 31 saíram diferentes do gabarito, uma delas discutível ("até dia 18", dito no dia 18). Nenhum responsável trocado no e-mail, mas 2 dos 9 vieram assinados "Você"; agora a assinatura usa o nome das Configurações, ou fica em branco. Não investiguei se as tarefas que faltaram nas longas foram omitidas pela IA ou perdidas depois.

Piloto medido outra vez no código corrigido, com 5 reuniões novas: 10 de 12 tarefas com o dono certo nas 3 curtas e 7 de 8 nas 2 longas. Um e-mail trouxe o responsável errado, porque a própria lista de tarefas já estava errada. Somando as 14 reuniões desta revisão: 26 de 28 nas curtas e 22 de 28 nas longas.

## Hipóteses que a medição derrubou

- **"O que vale para o turbo vale para os outros."** Errado duas vezes: a busca em feixe com 1 candidato piorou o *small*, e a de 5 não ajuda o *medium*. Agora o ajuste é por modelo, e o resumo direto só vale no modelo medido.
- **"A penalidade de repetição quebra o JSON."** Sem ela, o colchete continuou faltando (2 em 40, contra 1 em 40 com ela). O que resolveu foi o formato garantido.
- **"Reescrever o pedido inteiro da ajuda ao vivo."** Ficou pior: calou quase tudo. Mudar só a última linha resolveu.
- **"Dar um calendário ao modelo resolve as datas."** Acertou 12 de 16; a conta no app acertou as 16.
- **"O feixe não ajuda."** Foi o que 120 áudios limpos indicaram (4,37% contra 4,05%). Em áudio difícil o resultado se inverteu e virou o item M7.
- **3 candidatos no Whisper.** Foi o melhor na escolha (21,1%), mas não se confirmou nos áudios novos (diferença de -1,1, IC95 de -3,5 a +1,3). Não entrou.
- **Decodificação do Parakeet pt-BR.** Em 40 áudios por condição (ruído, vozes ao fundo, fala baixa), mais emissões por quadro e penalidade do vazio não ajudaram, e a penalidade piorou. Os valores atuais ficam. Meio segundo de silêncio no fim reduziu o WER com ruído de 24,2% para 22,8% (IC95 de -2,87 a 0,00), mas não nas outras duas: precisa de mais áudio.
- **"A detecção de hardware roda a cada trecho."** Errado: ela já fica em cache.
- **O Parakeet ajustado para português (TAGARELA) é melhor em português.** Nestes áudios, não: em fala limpa errou 7,0% contra 4,1% do v3 padrão, e com vozes ao fundo 42,0% contra 32,8%. São frases lidas; falta medir em conversa antes de mudar qualquer recomendação.
