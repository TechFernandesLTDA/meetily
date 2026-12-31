# Teste de instalação no Mac pelo Xcode Cloud

Baixa o `.dmg` publicado, confere o SHA-256, a quarentena, a assinatura e a
notarização, instala, abre e confere que o app continua aberto. É o mesmo teste
do job `macos` de `.github/workflows/teste-instalador.yml`, para quando o GitHub
não entrega máquina de Mac.

- O teste é o `ci_scripts/ci_post_clone.sh`. O projeto do Xcode é vazio e existe
  só porque o Xcode Cloud roda scripts dentro de um projeto.
- Testa a variante do processador da máquina que rodar.
- Fora do Xcode Cloud o script confere o pacote e **não instala nem abre** o app.
- Variável opcional do fluxo: `TAG` (ex.: `v1.9.5`). Sem ela, o último release.

Fluxo no Xcode Cloud: "Meetily | Teste de instalação (manual)", início só
manual, ação Build (macOS), macOS 27 (processador Apple), sem distribuição.
O alvo é um framework vazio, sem app.
