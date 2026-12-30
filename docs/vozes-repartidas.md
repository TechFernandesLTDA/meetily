# Medição de vozes repartidas ("Pessoa N")

Este documento registra a medição do comportamento atual do `SpeakerBook` (`frontend/src-tauri/src/speakers/book.rs`) **sem alterar nenhuma regra de separação de vozes**. O objetivo é entender quando o app cria mais (ou menos) rótulos `"Pessoa N"` do que pessoas reais e propor um conserto para um PR futuro.

## Como o problema aparece nos dados

### 1. Dados já registrados no código (`book.rs`)
Nos comentários de `frontend/src-tauri/src/speakers/book.rs` (medição anterior com 71 reuniões e `NEURAL_MIN_NEW_SECONDS = 1.5s`):
- **490 de 677** vozes remotas tiveram **menos de 20 s** de fala na reunião inteira (turnos curtos que caíram abaixo do limiar e abriram outra `"Pessoa N"`).
- No microfone, a mediana foi de **14 vozes**, com apenas **2** passando de 20 s.

O código atual já aumentou `NEURAL_MIN_NEW_SECONDS` para `3.0s` (remoto) e `MIC_MIN_NEW_SECONDS` para `4.0s` (microfone), mas a decisão continua sendo **online** (fala por fala, sem revisão ao final da reunião).

### 2. Medição sintética reprodutível (neste PR)
O teste `speakers::book::tests::measure_voice_splitting_on_synthetic_meetings` simula reuniões com 2, 3 e 4 pessoas e conta quantas chaves `"system:N"` são criadas.

Comando:
```bash
cd frontend/src-tauri && cargo test --lib -- --nocapture measure_voice_splitting_on_synthetic_meetings
```

Resultado obtido:

| Cenário sintético | Modo | Participantes | Vozes criadas | Efeito |
| --- | --- | ---: | ---: | --- |
| `2p_limpo_espectro` | Espectro | 2 | 2 | Correto (mesmo timbre fixo) |
| `3p_variacao_espectro` | Espectro | 3 | **5** | Repartiu 2 vozes em duas `"Pessoa N"` |
| `4p_variacao_campplus` | Neural CAM++ | 4 | **8** | Cada variação acima do limiar criou outra `"Pessoa N"` |
| `4p_turnos_curtos_campplus` | Neural CAM++ | 4 | **1** | Turnos de 2 s nunca abriram voz nova (colapsou tudo em 1) |
| `3p_variacao_redimnet` | Neural ReDimNet2 | 3 | **6** | Cada variação abaixo de `0.60` criou outra `"Pessoa N"` |

## Por que isso atrapalha a sugestão de nomes

1. **Espalha as pistas:** se a mesma pessoa vira `"Pessoa 2"` no começo e `"Pessoa 5"` depois, uma apresentação na `"Pessoa 2"` e dois agradecimentos na `"Pessoa 5"` não se somam no mesmo par `(voz, nome)`.
2. **Enfraquece a eliminação:** quando há mais vozes ativas do que participantes conhecidos, a regra "só sobrou uma voz e um participante" não consegue disparar.
3. **Aumenta o ruído no microfone:** pequenos desvios ou ruídos de fundo longos abrem chaves separadas mesmo havendo uma única pessoa na sala.

## Proposta de conserto (para um PR futuro)

Não alteramos o `SpeakerBook` neste PR para manter a mudança pequena e medir primeiro. A proposta recomendada é em três passos:

1. **Fusão pós-reunião (hierárquica):** ao terminar a gravação, comparar os centróides finais de todas as vozes do mesmo canal. Se duas vozes tiverem similaridade próxima do limiar (por exemplo, `0.48–0.57` no CAM++ ou `0.52–0.59` no ReDimNet2) e uma delas for curta, fundir no grupo maior.
2. **Reatribuir clusters curtos:** qualquer voz remota com menos de 3 falas ou menos de 20 s de áudio total deve ser atribuída ao centróide mais próximo (em vez de ficar como `"Pessoa N"` separada).
3. **Dica opcional pelo número de participantes:** quando a reunião tem lista de participantes confirmada (por exemplo, 3 pessoas além do usuário), evitar criar mais grupos principais do que o número esperado — usando a fusão acima para juntar os dois mais parecidos até convergir, sem forçar junção quando a distância for muito alta.
