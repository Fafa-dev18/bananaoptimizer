#!/bin/sh
# BananaOptimizer para Linux (x86_64)
#
# Instalação sem sudo, na pasta do usuário:
#   curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh
#
# O script baixa o pacote Linux mais recente, confere o SHA-256 antes de
# extrair e instala:
#   ~/.local/bin/bananaoptimizer
#   ~/.local/share/applications/bananaoptimizer.desktop
#   ~/.local/share/icons/hicolor/scalable/apps/bananaoptimizer.svg
#
# Para remover o programa (o backup de desfazer é preservado):
#   curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh -s -- --uninstall

set -eu

PROGRAM="bananaoptimizer"
PACKAGE_NAME="BananaOptimizer-linux-x86_64.tar.gz"
GITHUB_PACKAGE_URL="https://github.com/Fafa-dev18/bananaoptimizer/releases/latest/download/${PACKAGE_NAME}"
GITHUB_CHECKSUM_URL="https://github.com/Fafa-dev18/bananaoptimizer/releases/latest/download/SHA256SUMS.txt"

# Pacote atual hospedado no site. Ele é o caminho de reserva enquanto a
# release do GitHub ainda não traz o arquivo Linux com nome estável.
SITE_VERSION="v3.4.0"
SITE_PACKAGE_NAME="BananaOptimizer-linux-x86_64-${SITE_VERSION}.tar.gz"
SITE_PACKAGE_URL="https://bananaoptimizer.vercel.app/downloads/${SITE_PACKAGE_NAME}"
SITE_CHECKSUM_URL="${SITE_PACKAGE_URL}.sha256"

BIN_DIR="${BANANAOPTIMIZER_BIN_DIR:-${XDG_BIN_HOME:-${HOME:-}/.local/bin}}"
DATA_HOME="${XDG_DATA_HOME:-${HOME:-}/.local/share}"
APP_DIR="${DATA_HOME}/applications"
ICON_DIR="${DATA_HOME}/icons/hicolor/scalable/apps"
BIN_PATH="${BIN_DIR}/${PROGRAM}"
DESKTOP_PATH="${APP_DIR}/${PROGRAM}.desktop"
ICON_PATH="${ICON_DIR}/${PROGRAM}.svg"

say() {
  printf '%s\n' "$*"
}

fail() {
  printf 'Erro: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<'EOF'
Uso:
  install.sh              instala ou atualiza o BananaOptimizer
  install.sh --package arquivo.tar.gz --checksum arquivo.sha256
                          instala de um pacote já baixado, conferindo o SHA-256
  install.sh --uninstall  remove o programa e o atalho, preservando o backup
  install.sh --help       mostra esta ajuda

Instalação pelo terminal:
  curl -fsSL https://bananaoptimizer.vercel.app/install.sh | sh

Depois:
  bananaoptimizer ajuda
  bananaoptimizer simular essencial
  bananaoptimizer          abre a interface gráfica
EOF
}

uninstall() {
  rm -f "$BIN_PATH" "$DESKTOP_PATH" "$ICON_PATH"
  say "BananaOptimizer removido de ${BIN_PATH}."
  say "O arquivo banana-backup.json foi preservado para você ainda poder desfazer ajustes."
}

LOCAL_PACKAGE=""
LOCAL_CHECKSUM=""
while [ "$#" -gt 0 ]; do
  case "$1" in
    --package)
      [ "$#" -ge 2 ] || fail "--package precisa do caminho do arquivo .tar.gz."
      LOCAL_PACKAGE=$2
      shift 2
      ;;
    --checksum)
      [ "$#" -ge 2 ] || fail "--checksum precisa do caminho do arquivo .sha256."
      LOCAL_CHECKSUM=$2
      shift 2
      ;;
    --uninstall|uninstall)
      [ -n "${HOME:-}" ] || fail "HOME não está definido."
      uninstall
      exit 0
      ;;
    --help|-h|help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      fail "opção desconhecida: $1"
      ;;
  esac
done

if [ -n "$LOCAL_PACKAGE" ] && [ -z "$LOCAL_CHECKSUM" ]; then
  LOCAL_CHECKSUM="${LOCAL_PACKAGE}.sha256"
fi

[ "$(uname -s)" = "Linux" ] || fail "este instalador é só para Linux."
[ -n "${HOME:-}" ] || fail "HOME não está definido."

case "$(uname -m)" in
  x86_64|amd64)
    ;;
  *)
    fail "arquitetura $(uname -m) ainda não tem pacote pronto; o pacote atual é x86_64."
    ;;
esac

download() {
  url=$1
  destination=$2

  if command -v curl >/dev/null 2>&1; then
    curl -fsSL --proto '=https' --tlsv1.2 --retry 2 \
      -o "$destination" "$url" 2>/dev/null
  elif command -v wget >/dev/null 2>&1; then
    wget -q --https-only -O "$destination" "$url" 2>/dev/null
  else
    fail "instale curl ou wget e rode o comando de novo."
  fi
}

sha256_of() {
  file=$1
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print $1}'
  else
    fail "não encontrei sha256sum nem shasum para conferir o download."
  fi
}

expected_sha256() {
  checksum_file=$1
  package_name=$2

  awk -v wanted="$package_name" '
    {
      name = $2
      sub(/^\*/, "", name)
      sub(/^\.\//, "", name)
      if (name == wanted || NF == 1) {
        print tolower($1)
        exit
      }
    }
  ' "$checksum_file"
}

TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/bananaoptimizer-install.XXXXXX")
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT HUP INT TERM

PACKAGE_FILE="${TMP_DIR}/${PACKAGE_NAME}"
CHECKSUM_FILE="${TMP_DIR}/SHA256SUMS.txt"
SOURCE_LABEL=""

# Retorna 2 quando a fonte ainda não tem o pacote. Qualquer outro erro,
# principalmente checksum diferente, interrompe a instalação.
try_source() {
  label=$1
  package_url=$2
  checksum_url=$3
  package_name=$4

  rm -f "$PACKAGE_FILE" "$CHECKSUM_FILE"

  if ! download "$package_url" "$PACKAGE_FILE"; then
    return 2
  fi
  if ! download "$checksum_url" "$CHECKSUM_FILE"; then
    return 2
  fi

  expected=$(expected_sha256 "$CHECKSUM_FILE" "$package_name")
  [ -n "$expected" ] || fail "o arquivo de checksum de ${label} não traz ${package_name}."

  actual=$(sha256_of "$PACKAGE_FILE")
  if [ "$actual" != "$expected" ]; then
    fail "checksum diferente no pacote de ${label}; nada foi instalado."
  fi

  SOURCE_LABEL=$label
  return 0
}

if [ -n "$LOCAL_PACKAGE" ]; then
  [ -f "$LOCAL_PACKAGE" ] || fail "pacote local não encontrado: ${LOCAL_PACKAGE}"
  [ -f "$LOCAL_CHECKSUM" ] || fail "checksum local não encontrado: ${LOCAL_CHECKSUM}"
  cp "$LOCAL_PACKAGE" "$PACKAGE_FILE"
  cp "$LOCAL_CHECKSUM" "$CHECKSUM_FILE"
  package_name=${LOCAL_PACKAGE##*/}
  expected=$(expected_sha256 "$CHECKSUM_FILE" "$package_name")
  [ -n "$expected" ] || fail "o checksum local não traz ${package_name}."
  actual=$(sha256_of "$PACKAGE_FILE")
  [ "$actual" = "$expected" ] || fail "checksum diferente no pacote local; nada foi instalado."
  SOURCE_LABEL="pacote local conferido"
elif [ -n "${BANANAOPTIMIZER_LINUX_PACKAGE_URL:-}" ]; then
  package_url=$BANANAOPTIMIZER_LINUX_PACKAGE_URL
  checksum_url=${BANANAOPTIMIZER_LINUX_CHECKSUM_URL:-"${package_url}.sha256"}
  package_name=${package_url##*/}
  try_source "fonte informada" "$package_url" "$checksum_url" "$package_name" ||
    fail "não consegui baixar o pacote informado."
else
  if try_source "GitHub Releases" "$GITHUB_PACKAGE_URL" "$GITHUB_CHECKSUM_URL" "$PACKAGE_NAME"; then
    :
  else
    status=$?
    [ "$status" -eq 2 ] || exit "$status"
    say "A release do GitHub ainda não traz o pacote Linux; usando o pacote ${SITE_VERSION} do site oficial."
    try_source "site oficial" "$SITE_PACKAGE_URL" "$SITE_CHECKSUM_URL" "$SITE_PACKAGE_NAME" ||
      fail "não consegui baixar o pacote Linux do site oficial."
  fi
fi

# Não extrai caminho absoluto, caminho com .. nem link. O pacote oficial é
# plano e contém somente os arquivos nomeados abaixo.
tar -tzf "$PACKAGE_FILE" > "${TMP_DIR}/entries.txt" ||
  fail "o pacote baixado não é um .tar.gz válido."

while IFS= read -r entry; do
  clean=${entry#./}
  case "$clean" in
    ""|bananaoptimizer|bananaoptimizer.svg|bananaoptimizer.desktop|LICENSE|README.md)
      ;;
    *)
      fail "arquivo inesperado dentro do pacote: ${entry}"
      ;;
  esac
done < "${TMP_DIR}/entries.txt"

mkdir -p "${TMP_DIR}/extracted"
tar -xzf "$PACKAGE_FILE" -C "${TMP_DIR}/extracted" --no-same-owner --no-same-permissions ||
  fail "não consegui extrair o pacote."

[ -f "${TMP_DIR}/extracted/bananaoptimizer" ] ||
  fail "o pacote não contém o executável bananaoptimizer."
[ -f "${TMP_DIR}/extracted/bananaoptimizer.svg" ] ||
  fail "o pacote não contém o ícone."
chmod 755 "${TMP_DIR}/extracted/bananaoptimizer"

# Prova mínima antes de substituir uma instalação que já funciona: o binário
# precisa executar nesta máquina e responder à ajuda sem abrir a interface.
VERSION_LINE=$("${TMP_DIR}/extracted/bananaoptimizer" ajuda 2>/dev/null | sed -n '1p') ||
  fail "o executável baixado não rodou nesta máquina; nada foi instalado."
case "$VERSION_LINE" in
  BananaOptimizer\ *)
    ;;
  *)
    fail "o executável baixado não se identificou como BananaOptimizer; nada foi instalado."
    ;;
esac

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"

# Troca atômica dentro da mesma pasta: atualização interrompida não deixa um
# executável pela metade no lugar do anterior.
INSTALL_TMP="${BIN_DIR}/.bananaoptimizer.install.$$"
cp "${TMP_DIR}/extracted/bananaoptimizer" "$INSTALL_TMP"
chmod 755 "$INSTALL_TMP"
mv -f "$INSTALL_TMP" "$BIN_PATH"

cp "${TMP_DIR}/extracted/bananaoptimizer.svg" "$ICON_PATH"
chmod 644 "$ICON_PATH"

# O atalho usa caminhos absolutos para abrir mesmo quando ~/.local/bin ainda
# não entrou no PATH da sessão gráfica.
cat > "$DESKTOP_PATH" <<EOF
[Desktop Entry]
Type=Application
Name=BananaOptimizer
Comment=Otimizador leve, com simulação antes de aplicar e desfazer por item
Exec=${BIN_PATH}
Icon=${ICON_PATH}
Terminal=false
Categories=System;Utility;
Keywords=otimizar;sistema;linux;ajustes;
StartupNotify=true
EOF
chmod 644 "$DESKTOP_PATH"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi

say "${VERSION_LINE} instalado."
say "Fonte conferida por SHA-256: ${SOURCE_LABEL}."
say "Executável: ${BIN_PATH}"
say "Atalho criado no menu de aplicativos."

case ":${PATH:-}:" in
  *":${BIN_DIR}:"*)
    say "Teste agora: bananaoptimizer ajuda"
    say "Simule antes de aplicar: bananaoptimizer simular essencial"
    ;;
  *)
    say "Sua sessão ainda não tem ${BIN_DIR} no PATH."
    say "Use agora: ${BIN_PATH} ajuda"
    say "Depois de relogar, o comando bananaoptimizer deve ficar disponível."
    ;;
esac
