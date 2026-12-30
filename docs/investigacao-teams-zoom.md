# Investigação: ler participantes, quem fala e legendas no Teams e Zoom (macOS)

> **Status: Parte 4 continua aberta.** Nenhuma reunião de teste foi aberta neste Mac, então **nenhum item abaixo tem prova ao vivo ainda**. O próximo passo é rodar o roteiro da seção 3 numa reunião fictícia.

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
- Consulta somente à contagem de janelas de `MSTeams` via `System Events` → **`windows=0`** (não havia janela de reunião aberta no momento; esse resultado **não** testa como o Teams se comporta quando minimizado durante uma reunião).

## 2. Veredito por item (separando o que foi visto do que é relato de terceiros)

Como nenhuma reunião de teste estava aberta (com nomes inventados), **todos os itens abaixo estão não testados neste Mac**.

| App | Informação | Resultado neste Mac | Relato de terceiros (ainda sem prova aqui) |
| --- | --- | --- | --- |
| **Teams (novo)** | Lista de participantes | **Não testado** | Relatos indicam que, por rodar em WebView2 (`EBWebView`), a árvore `AXUIElement` é instável e costuma depender do painel *Pessoas* estar aberto (e às vezes de `AXEnhancedUserInterface`). |
| **Teams (novo)** | Quem está falando agora | **Não testado** | Relatos indicam que o destaque visual de quem fala costuma não aparecer como propriedade acessível estável para outro processo. |
| **Teams (novo)** | Legendas ao vivo (`"Nome: texto"`) | **Não testado** | Só aparecem quando ligadas pelo usuário; falta confirmar ao vivo se nome e texto ficam acessíveis e separados no `AXUIElement`. |
| **Zoom** | Lista de participantes | **Não testado** | O app não estava rodando nesta verificação; relatos indicam que a lista costuma depender do painel *Participantes* aberto. |
| **Zoom** | Quem está falando agora | **Não testado** | Relatos indicam que o destaque de locutor ativo no macOS varia por modo de exibição (Galeria vs. Locutor) e pode não ter rótulo acessível confiável. |

## 3. Como validar em 5 minutos numa reunião de teste

Quando houver uma reunião de teste (só você ou com nomes inventados), usando o `Accessibility Inspector.app`:
1. Abrir uma reunião de teste no **Teams novo** com o painel *Pessoas* e as *Legendas ao vivo* ligados.
2. Apontar o inspetor para: (a) um nome no painel *Pessoas*, (b) o contorno de quem está falando e (c) uma linha de legenda ao vivo.
3. Anotar se `AXRole`, `AXTitle` e `AXValue` aparecem com texto legível e se continuam visíveis ao trocar de janela ou minimizar.
4. Repetir no **Zoom** com o painel *Participantes* aberto.

## 4. Permissões e OCR (análise — sem implementar)

### Comparação honesta de permissões no macOS
- **Acessibilidade (`AXUIElement`):** é uma permissão **muito ampla** — ela permite **ler e controlar qualquer app aberto no Mac**, não apenas o Teams e o Zoom. O sistema não oferece permissão por aplicativo; quem garante que só a janela do Teams ou do Zoom será lida é o próprio código do Meetily. Isso pesa bastante na decisão de pedir ou não essa permissão.
- **Gravação de Tela (necessária para OCR):** também é uma permissão ampla (permite capturar pixels de janelas/tela), exigida se o app precisar ler texto diretamente da imagem.

### OCR resolveria? (sem implementar)

Em teoria, capturar a janela do Teams/Zoom e passar por OCR local (como `VNRecognizeTextRequest` da Apple):

| Item | OCR resolveria? | Limitações |
| --- | --- | --- |
| Lista de participantes | **Parcialmente** | Só funciona com o painel *Pessoas*/*Participantes* visível e sem outra janela na frente. Se a lista rolar, parte dos nomes fica escondida. |
| Quem está falando agora | **Fraco / não confiável** | Depende de detectar cor da borda ao redor do vídeo/avatar (muda entre tema claro/escuro e entre versões do Teams/Zoom). |
| Legendas ao vivo do Teams | **Parcialmente** | Funciona se as legendas estiverem ligadas e visíveis, mas pode gerar duplicatas, cortes de frase e custo alto de CPU/bateria se rodar continuamente. |

**Recomendação:** não implementar OCR agora. Primeiro validar ao vivo o que a árvore de Acessibilidade expõe em uma reunião de teste.

## 5. Por que não foi aberto protótipo de código neste PR

O pedido define: *"Só faça o protótipo do que der, DESLIGADO de fábrica, em PR separado com `PRECISA DO OK DO RENAN:` no topo"*. Como nenhum item foi testado ao vivo em reunião fictícia (e qualquer protótipo de Acessibilidade exige uma permissão ampla do macOS), **nenhum código de leitura de janela nem pedido de permissão foi adicionado**.

## 6. Proposta de texto de privacidade (apenas proposta)

Nenhum texto do app foi alterado. Caso um protótipo futuro seja aprovado:

> **Integração opcional com janela de reunião (desligada por padrão):** se você ativar esta opção, o Meetily pede a permissão de Acessibilidade do macOS. Essa permissão do sistema é ampla (não pode ser limitada a um app só pelo macOS), mas o próprio Meetily restringe a leitura às janelas do Microsoft Teams ou do Zoom: lista de participantes e, se as legendas ao vivo estiverem ligadas, o texto exibido nas legendas (**incluindo as falas**, não só os nomes). A leitura acontece somente no seu computador e nenhuma imagem da tela é gravada em disco. Se os nomes identificados entrarem na transcrição e você escolher um provedor de resumo na nuvem, eles irão junto no texto enviado ao provedor que você escolheu.
