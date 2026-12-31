# Teste de gravação da 1.9.0 (5 minutos)

Confere o caminho inteiro num Mac de verdade: microfone, áudio do computador, transcrição, resumo, tarefas e e-mail. Tem de passar antes de publicar.

**Onde:** na cópia de teste do app, com pasta de dados própria, e nunca no Meetily de uso diário. Gravação automática e pesquisa na internet desligadas; piloto automático ligado.

**Cuidado:** nada confidencial. O áudio e a transcrição do teste não vão para o repositório.

## O que fazer

1. Clique no botão vermelho. Se o macOS pedir, permita o microfone e o áudio do sistema.
2. Leia, no seu ritmo:
   1. "Bom dia. Vamos falar do projeto Aurora."
   2. "Eu envio a proposta revisada até sexta-feira."
   3. "O Bruno testa o backup até o dia 10 do mês que vem."
   4. "A Ana liga para a Fernanda, e o Caio liga para o Fernando."
   5. "Decidimos manter o preço atual até junho."
   6. "Decidimos não trocar de fornecedor."
3. Fique 20 segundos em silêncio.
4. Toque 2 minutos de um vídeo em português com alguém falando, sem fone.
5. Fale livremente por 1 minuto com o app escondido atrás de outra janela.
6. Pare no botão e espere uns 2 minutos.

## Como saber se passou

| O que conferir | Passa se | Peso |
| --- | --- | --- |
| Gravação | O áudio toca do começo ao fim, com a sua voz e a do vídeo | Obrigatório |
| Transcrição | As seis frases aparecem com o sentido certo, e o trecho com o app escondido também | Obrigatório |
| Quem fala | A sua fala e a do vídeo ficam separadas | Obrigatório |
| Fim da gravação | A reunião aparece na lista sozinha, sem reabrir o app | Obrigatório |
| Prazos | "Sexta-feira" é a sexta seguinte ao teste; "dia 10 do mês que vem" é dia 10 do outro mês | Obrigatório |
| Decisões | "Não trocar de fornecedor" continua com o "não" | Obrigatório |
| E-mail | Responsáveis e prazos iguais aos da lista de tarefas, sem assinatura "Você" ou "Eu" | Obrigatório |
| Tarefas | As quatro aparecem: proposta, backup, ligar para a Fernanda, ligar para o Fernando | Pode faltar uma |
| Silêncio | Nenhum texto inventado | Até um trecho curto |

- **Passou:** todos os obrigatórios certos.
- **Exceção na 1.9.0** (Renan, 27/12/2026): "Fernando" transcrito como "Fernanda" não reprova. É limite do modelo de transcrição.
- **Não passou:** um obrigatório errado. Registre a frase, o que saiu e a versão, corrija e repita o teste inteiro.
- As tarefas têm tolerância porque a IA local ainda perde algumas; as medições estão em [melhorias-2026-12.md](melhorias-2026-12.md).

## O que este teste não cobre

Windows, Linux, reuniões longas, Teams, Zoom ou Meet de verdade, e a troca de microfone no meio.

## Teste automático, sem pessoa

Confere o caminho do botão até a reunião salva: gravação, transcrição e quem fala. O app lê dois arquivos com vozes do computador no lugar do microfone e do som do sistema. Só existe em builds com `--features teste-gravacao`, que nunca vão para publicação.

1. Compile uma cópia de teste, com identificador e pasta de dados próprios:
   `pnpm exec tauri build --debug --no-bundle --features teste-gravacao`
2. Na primeira vez, abra essa cópia, conclua a configuração inicial e baixe o modelo de transcrição.
3. Rode `python3 scripts/teste-gravacao/teste.py <pasta> <executável da cópia>`. Sai `PASSOU` ou o que faltou.

Não cobre os aparelhos de verdade (microfone, som do computador, permissões), o resumo, as tarefas nem o e-mail. Para isso continua valendo o teste acima.

## Resultado

| Data | Versão (commit) | Mac | Resultado | Observações |
| --- | --- | --- | --- | --- |
| 27/12/2026 | 1.9.0 (80f499e) | Apple Silicon | Não passou | Cerca de 2min40. O vídeo foi captado só pelo microfone. Faltaram as frases 1 e 2; "Fernando" saiu "Fernanda" e "junho" saiu "julho". Duas de quatro tarefas. Resumo em inglês e tarefas de donos diferentes apagadas: corrigidos depois deste teste. |

Para conferir o fechamento no meio da gravação, rode com `MEETILY_TESTE_FECHAR=70`: o app fecha sozinho depois de 70 s, sem escrever `resultado.json`; confira a reunião salva, o `metadata.json` e o `audio.mp4` na pasta dela.
