# Investigação: ler participantes, quem fala e legendas no Teams e Zoom (macOS)

Data da investigação: **30/12/2026**
Ambiente: **macOS 27.3.1** (build `26C91`), com `Accessibility Inspector.app` disponível em `/Applications/Xcode.app/Contents/Applications/Accessibility Inspector.app`.

> **Aviso de escopo e privacidade:** nenhum dado real, nome de pessoa ou conteúdo de reunião foi lido, exibido ou salvo. Nenhuma conta, app ou robô foi criado na Microsoft ou no Zoom. Nenhum texto de privacidade do app foi alterado — há apenas uma proposta ao final.

## 1. O que foi encontrado neste Mac (provas objetivas)

| App | Caminho | Bundle ID | Versão | Estado durante a checagem |
| --- | --- | --- | --- | --- |
| Microsoft Teams (novo) | `/Applications/Microsoft Teams.app` | `com.microsoft.teams2` | `26334.2006.5488.1498` | Rodando (`MSTeams` + `Microsoft Teams WebView.app` baseado em Edge/Chromium `158.0.4370.61`) |
| Zoom | `/Applications/zoom.us.app` | `us.zoom.xos` | `7.2.5 (90525)` | Instalado, não estava rodando |

Checagem estrutural de Acessibilidade (sem ler nenhum texto, título ou nome):
- `osascript -e 'tell application "System Events" to return UI elements enabled'` → **`true`**
- Consulta somente à contagem de janelas de `MSTeams` via `System Events` → **`windows=0`** (nenhuma janela de reunião de teste estava aberta no momento).

## 2. Veredito por item

Como nenhuma reunião de teste estava aberta (com nomes inventados), os itens ao vivo ficam marcados com **o que é possível confirmar sem reunião aberta** e **o que ainda precisa de validação ao vivo no Inspetor de Acessibilidade**:

| App | Informação | Resultado | Detalhe |
| --- | --- | --- | --- |
| **Teams (novo)** | Lista de participantes | **Incerto / instável (precisa testar em reunião fictícia)** | O Teams novo roda em `Microsoft Edge WebView2` (`EBWebView`). Sem `AXEnhancedUserInterface` ativado, a árvore `AXUIElement` costuma ficar enxuta ou só aparecer com o painel *Pessoas* aberto; com a janela fechada/minimizada retornou `windows=0`. |
| **Teams (novo)** | Quem está falando agora | **Não dá (relatado) — confirmar ao vivo** | O WebView2 do Teams novo normalmente não expõe o destaque visual (anel azul/roxo) como propriedade acessível estável para outro processo ler continuamente. |
| **Teams (novo)** | Legendas ao vivo (`"Nome: texto"`) | **Incerto (precisa testar em reunião fictícia)** | As legendas só aparecem na tela quando ligadas pelo usuário. No DOM/WebView elas mudam com frequência; falta confirmar no Inspetor de Acessibilidade se os nós de texto ficam acessíveis com nome e frase separados e sem travar a UI. |
| **Zoom** | Lista de participantes | **Incerto (precisa testar com Zoom aberto)** | No Zoom nativo do macOS, a lista costuma ficar exposta apenas quando o painel *Participantes* está visível. O app não estava rodando nesta verificação. |
| **Zoom** | Quem está falando agora | **Incerto / limitado** | Mesmo com o app aberto, a indicação de locutor ativo no macOS costuma ser um ícone/borda visual sem rótulo acessível confiável em todos os modos de exibição (Galeria vs. Locutor). |

## 3. Como validar em 5 minutos numa reunião de teste

Quando houver uma reunião de teste (só você ou com nomes inventados), usando o `Accessibility Inspector.app`:
1. Abrir uma reunião de teste no **Teams novo** com o painel *Pessoas* e as *Legendas ao vivo* ligados.
2. Apontar o inspetor para: (a) um nome no painel *Pessoas*, (b) o contorno de quem está falando e (c) uma linha de legenda ao vivo.
3. Anotar se `AXRole`, `AXTitle` e `AXValue` aparecem com texto legível e se continuam visíveis ao trocar de janela.
4. Repetir no **Zoom** com o painel *Participantes* aberto.

## 4. Ler o texto da tela (OCR) resolveria? (análise — sem implementar)

Em teoria, capturar a janela do Teams/Zoom e passar por OCR local (como `VNRecognizeTextRequest` da Apple):

| Item | OCR resolveria? | Limitações |
| --- | --- | --- |
| Lista de participantes | **Parcialmente** | Só funciona com o painel *Pessoas*/*Participantes* visível e sem outra janela na frente. Se a lista rolar, parte dos nomes fica escondida. |
| Quem está falando agora | **Fraco / não confiável** | Depende de detectar cor da borda ao redor do vídeo/avatar (muda entre tema claro/escuro e entre versões do Teams/Zoom). |
| Legendas ao vivo do Teams | **Parcialmente** | Funciona se as legendas estiverem ligadas e visíveis, mas pode gerar duplicatas, cortes de frase e custo alto de CPU/bateria se rodar continuamente. |

**Riscos e desvantagens do OCR:**
- Exige a permissão de **Gravação de Tela** do macOS (muito mais sensível que Acessibilidade).
- Captura frames da janela (mesmo descartados da memória logo em seguida, exige comunicação transparente de privacidade).
- Muito mais frágil a redimensionamento, tema escuro, janelas sobrepostas e uso de múltiplos monitores.

**Recomendação:** não implementar OCR agora. Primeiro validar o que a árvore de Acessibilidade expõe de fato em uma reunião de teste.

## 5. Por que não foi aberto protótipo de código neste PR

O pedido define: *"Só faça o protótipo do que der, DESLIGADO de fábrica, em PR separado com `PRECISA DO OK DO RENAN:` no topo"*. Como não foi possível confirmar ao vivo com reunião fictícia aberta quais campos `AXUIElement` o Teams novo (`26334.2006.5488.1498`) e o Zoom (`7.2.5`) expõem de forma estável, **nenhum código de leitura de janela nem pedido de permissão de Acessibilidade foi adicionado**.

## 6. Proposta de texto de privacidade (apenas proposta)

Nenhum texto do app foi alterado. Caso um protótipo futuro seja aprovado:

> **Integração opcional com janela de reunião (desligada por padrão):** se você ativar esta opção, o Meetily pede permissão de Acessibilidade do macOS apenas para ler os nomes visíveis na janela do Microsoft Teams ou do Zoom (lista de participantes e, quando ligadas, legendas ao vivo) e usá-los como pista para identificar quem fala. A leitura acontece somente no seu computador: nenhuma imagem da tela é gravada em disco e nenhum dado é enviado para fora.
