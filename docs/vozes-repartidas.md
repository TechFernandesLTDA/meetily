# Medição de vozes repartidas ("Pessoa N")

Este documento registra a análise do comportamento atual do `SpeakerBook` (`frontend/src-tauri/src/speakers/book.rs`) **sem alterar nenhuma regra de separação de vozes**.

> **Importante:** a medição em **reuniões de teste com áudio real** fica registrada como **não medida neste PR** (não há áudio de reunião de teste no repositório nem foram abertas gravações privadas).

## 1. Dados reais já registrados no código (`book.rs`)
Nos comentários de `frontend/src-tauri/src/speakers/book.rs` (medição anterior com 71 reuniões e `NEURAL_MIN_NEW_SECONDS = 1.5s`):
- **490 de 677** vozes remotas tiveram **menos de 20 s** de fala na reunião inteira (turnos curtos que caíram abaixo do limiar e abriram outra `"Pessoa N"`).
- No microfone, a mediana foi de **14 vozes**, com apenas **2** passando de 20 s.

O código atual já aumentou `NEURAL_MIN_NEW_SECONDS` para `3.0s` (remoto) e `MIC_MIN_NEW_SECONDS` para `4.0s` (microfone), mas a decisão continua sendo **online** (fala por fala, sem revisão ao final da reunião).

## 2. Demonstração sintética dos limiares (não é frequência em reuniões reais)
O teste `speakers::book::tests::measure_voice_splitting_on_synthetic_meetings` cria vetores e tons sintéticos **escolhidos de propósito para cruzar os limiares** do `SpeakerBook` (por exemplo, `tilt = 1.5`, que gera `cos ~0.55 < 0.58` no CAM++).

Ele serve para confirmar **como o limiar age quando há variação**, e **não** mede com que frequência vozes são repartidas em reuniões reais.

Comando:
```bash
cd frontend/src-tauri && cargo test --lib -- --nocapture measure_voice_splitting_on_synthetic_meetings
```

| Cenário sintético (montado para cruzar limiar) | Modo | Pessoas simuladas | Vozes criadas | Comportamento demonstrado |
| --- | --- | ---: | ---: | --- |
| `2p_limpo_espectro` | Espectro | 2 | 2 | Timbre fixo mantém 1 grupo por pessoa |
| `3p_variacao_espectro` | Espectro | 3 | 5 | Variação acima do limiar abre grupo novo |
| `4p_variacao_campplus` | Neural CAM++ | 4 | 8 | Vetores com `cos ~0.55 < 0.58` dobram os grupos |
| `4p_turnos_curtos_campplus` | Neural CAM++ | 4 | 1 | Turnos de 2 s ficam abaixo de `3.0s` e colapsam em 1 grupo |
| `3p_variacao_redimnet` | Neural ReDimNet2 | 3 | 6 | Vetores com `cos ~0.58 < 0.60` dobram os grupos |

## 3. Por que isso atrapalha a sugestão de nomes

1. **Espalha as pistas:** se a mesma pessoa vira `"Pessoa 2"` no começo e `"Pessoa 5"` depois, uma apresentação na `"Pessoa 2"` e agradecimentos na `"Pessoa 5"` não se somam no mesmo par `(voz, nome)`.
2. **Enfraquece a eliminação:** quando há mais vozes ativas do que participantes conhecidos, a regra "só sobrou uma voz e um participante" não consegue disparar.
3. **Aumenta o ruído no microfone:** pequenos desvios ou ruídos de fundo longos abrem chaves separadas mesmo havendo uma única pessoa na sala.

## 4. Proposta de conserto (para um PR futuro)

Não alteramos o `SpeakerBook` neste PR para manter a mudança pequena e medir primeiro. A proposta recomendada é:

1. **Medir em reuniões de teste com áudio real** (com o número conhecido de participantes) antes de mudar qualquer limiar.
2. **Fusão pós-reunião (hierárquica):** ao terminar a gravação, comparar os centróides finais de todas as vozes do mesmo canal e fundir pares próximos do limiar quando um deles for curto.
3. **Reatribuir clusters curtos:** vozes remotas com menos de 3 falas ou menos de 20 s de áudio total vão para o centróide mais próximo (em vez de ficarem como `"Pessoa N"` separada).
4. **Dica opcional pelo número de participantes:** quando houver lista confirmada de participantes, usar a fusão acima para aproximar a contagem de grupos, sem forçar junção quando a distância for muito alta.
