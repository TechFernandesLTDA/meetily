#!/bin/bash
# Teste de instalação no Mac: baixa o .dmg publicado, confere, instala e abre.
# É o mesmo teste do job "macos" de .github/workflows/teste-instalador.yml.
# Não compila o Meetily e não usa segredo.
#
# Variável opcional do fluxo: TAG (ex.: v1.9.5). Sem ela, usa o último release.
set -euo pipefail

REPO=TechFernandesLTDA/meetily
NOME="Meetily Live Plus"
ID=com.techfernandes.meetilylive
TRAB=$(mktemp -d)
trap 'hdiutil detach "$TRAB/dmg" -quiet 2>/dev/null || true' EXIT
cd "$TRAB"

passo() { printf '\n== %s\n' "$*"; }
falha() { printf 'FALHOU: %s\n' "$*"; exit 1; }

case "$(uname -m)" in
  arm64) VARIANTE=apple-silicon ARCH=arm64 ;;
  x86_64) VARIANTE=intel ARCH=x86_64 ;;
  *) falha "processador não reconhecido: $(uname -m)" ;;
esac

TAG=${TAG:-}
if [ -z "$TAG" ]; then
  TAG=$(curl -fsSL --retry 3 -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest")
  TAG=${TAG##*/}
fi
[[ "$TAG" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || falha "versão inesperada: $TAG"

passo "Máquina e versão"
echo "macOS $(sw_vers -productVersion), $(uname -m), release $TAG, variante $VARIANTE"
GATEKEEPER=$(spctl --status 2>&1 || true)
echo "Gatekeeper: $GATEKEEPER"

passo "Baixar e conferir o SHA-256"
DMG="Meetily-Live-Plus-macos-$VARIANTE.dmg"
for arquivo in "$DMG" SHA256SUMS.txt; do
  curl -fsSL --retry 3 -o "$arquivo" "https://github.com/$REPO/releases/download/$TAG/$arquivo"
done
grep " $DMG\$" SHA256SUMS.txt | shasum -a 256 -c -

passo "Marcar como vindo da internet e conferir o .dmg"
xattr -w com.apple.quarantine "0081;$(printf %x "$(date +%s)");Safari;" "$DMG"
spctl --assess --type open --context context:primary-signature -vv "$DMG"

passo "Instalar"
# Fora do Xcode Cloud nada é instalado nem aberto: a cópia fica numa pasta temporária.
PASTA="$TRAB/Applications"
if [ "${CI_XCODE_CLOUD:-}" = TRUE ]; then
  PASTA=/Applications
  [ -w "$PASTA" ] || PASTA="$HOME/Applications"
fi
mkdir -p "$PASTA"
APP="$PASTA/$NOME.app"
hdiutil attach -nobrowse -readonly -quiet -mountpoint "$TRAB/dmg" "$DMG"
ditto "$TRAB/dmg/$NOME.app" "$APP"
echo "instalado em $APP"

passo "Assinatura, notarização e versão"
codesign --verify --deep --strict "$APP"
spctl --assess --type execute -vv "$APP"
xcrun stapler validate "$APP"
VERSAO=$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$APP/Contents/Info.plist")
[ "v$VERSAO" = "$TAG" ] || falha "o app diz $VERSAO e o release é $TAG"
BINARIO="$APP/Contents/MacOS/$(/usr/libexec/PlistBuddy -c 'Print :CFBundleExecutable' "$APP/Contents/Info.plist")"
lipo -archs "$BINARIO" | grep -qw "$ARCH" || falha "o programa não tem a arquitetura $ARCH"
echo "versão $VERSAO, arquitetura $(lipo -archs "$BINARIO")"

case "$GATEKEEPER" in
  *disabled*) echo "AVISO: o Gatekeeper está desligado nesta máquina; o resultado do spctl não prova nada." ;;
esac

if [ "${CI_XCODE_CLOUD:-}" != TRUE ]; then
  passo "Fora do Xcode Cloud: conferi o pacote e não abri o app."
  exit 0
fi

passo "Controle: a máquina deixa abrir um app do sistema?"
if ! { open -a TextEdit && sleep 8 && pgrep -x TextEdit >/dev/null; }; then
  falha "esta máquina não deixa abrir aplicativos. Download, SHA-256, assinatura, notarização e versão passaram; a abertura NÃO foi testada."
fi
pkill -x TextEdit || true
echo "abriu"

passo "Abrir o $NOME"
# A pergunta "baixado da internet" pede um clique; o Gatekeeper já foi conferido acima.
xattr -dr com.apple.quarantine "$APP"
open "$APP"
sleep 40
if ! pgrep -f "$APP/Contents/MacOS/" >/dev/null; then
  ls -t "$HOME/Library/Logs/DiagnosticReports" 2>/dev/null | head -5 || true
  falha "o app fechou sozinho ou não abriu"
fi
echo "continua aberto depois de 40 s"
BANCO="$HOME/Library/Application Support/$ID/meeting_minutes.sqlite"
[ -f "$BANCO" ] || falha "o app está aberto, mas não criou o banco em $BANCO"
echo "criou o banco"

# Foto da tela no log, para conferir a janela. Se a máquina não deixar, segue sem ela.
if screencapture -x tela.png 2>/dev/null && sips -Z 1000 -s format jpeg tela.png --out tela.jpg >/dev/null 2>&1; then
  echo TELA_BASE64_INICIO
  base64 -i tela.jpg
  echo TELA_BASE64_FIM
fi
pkill -f "$APP/Contents/MacOS/" || true

passo "OK: $NOME $VERSAO ($VARIANTE) instalou e abriu."
