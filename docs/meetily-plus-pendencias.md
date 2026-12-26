# Meetily Plus: o que falta antes de religar

O serviço está escondido (`MEETILY_PLUS_AVAILABLE = false` em `frontend/src/lib/meetilyPlus.ts`). Religar só com o OK do Renan, por escrito, no PR.

| Pendência | Situação |
|---|---|
| Provedor de IA | A decidir. O atual (DeepSeek) guarda dados na China, sem prazo fixo, e pode usá-los para melhorar os modelos. |
| Pedido de consentimento antes do primeiro envio | A fazer no app. |
| Prazo de guarda do teste grátis | Decidido em 26/12/2026 (abaixo). |
| Política de privacidade | Revisar a parte do Meetily Plus em `PRIVACY_POLICY.md` antes de oferecer o serviço. |
| Pedido real ao servidor | Nunca foi feito pelo app. |

## Prazo de guarda do teste grátis

Decidido em 26/12/2026 e confirmado pelo Renan.

- **Código do computador, licença de teste, uso e códigos das reuniões:** 12 meses, contados do início do teste. Serve para não repetir o teste, que dura 30 dias. Depois disso, um teste novo no mesmo computador é aceitável. Falta implementar no servidor, e o teste não é oferecido antes.
- **Código do endereço de rede:** até 2 dias. Só é usado no limite de testes por dia.
- **Cópias de segurança:** até 12 meses, como na política do site.
