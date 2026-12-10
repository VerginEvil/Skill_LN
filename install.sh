#!/usr/bin/env sh
# Zero-Clone Bootstrap Installer for skill-ln (macOS / Linux).
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/VerginEvil/Skill_LN/main/install.sh | sh
# Env options:
#   SKILL_LN_VERSION="latest" (or "v3.0.0")
#   SKILL_LN_INSTALL_DIR="$HOME/.local/bin"
#   SKILL_LN_AGENT="" (antigravity|claude|cursor|gemini|standard)
#   SKILL_LN_SKIP_KB_SYNC="0"
set -eu

REPO="VerginEvil/Skill_LN"
VERSION="${SKILL_LN_VERSION:-latest}"
INSTALL_DIR="${SKILL_LN_INSTALL_DIR:-$HOME/.local/bin}"
AGENT="${SKILL_LN_AGENT:-}"
SKIP_KB_SYNC="${SKILL_LN_SKIP_KB_SYNC:-0}"

fetch() {
  url="$1"
  out="$2"
  if command -v curl >/dev/null 2>&1; then
    curl -fsSL -H "User-Agent: skill-ln-installer" "$url" -o "$out"
  elif command -v wget >/dev/null 2>&1; then
    wget -qO "$out" "$url"
  else
    echo "[ERROR] Neither curl nor wget is available." >&2
    exit 1
  fi
}

compute_sha256() {
  file="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$file" | awk '{print tolower($1)}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$file" | awk '{print tolower($1)}'
  elif command -v openssl >/dev/null 2>&1; then
    openssl dgst -sha256 "$file" | awk '{print tolower($NF)}'
  else
    echo "[ERROR] No SHA256 tool (sha256sum/shasum/openssl) found." >&2
    exit 1
  fi
}

OS="$(uname -s)"
ARCH="$(uname -m)"
case "$OS" in
  Linux)
    case "$ARCH" in
      x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
      *) echo "[ERROR] Unsupported Linux architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  Darwin)
    case "$ARCH" in
      arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
      x86_64) TARGET="x86_64-apple-darwin" ;;
      *) echo "[ERROR] Unsupported macOS architecture: $ARCH" >&2; exit 1 ;;
    esac
    ;;
  *)
    echo "[ERROR] Unsupported OS '$OS'. Use install.ps1 on Windows." >&2
    exit 1
    ;;
esac

TMP_DIR="$(mktemp -d)"
cleanup() {
  rm -rf "$TMP_DIR"
}
trap cleanup EXIT INT TERM

if [ "$VERSION" = "latest" ]; then
  REL_JSON="$TMP_DIR/release.json"
  fetch "https://api.github.com/repos/$REPO/releases/latest" "$REL_JSON"
  TAG="$(sed -n 's/.*"tag_name":[[:space:]]*"\([^"]*\)".*/\1/p' "$REL_JSON" | head -n 1)"
  if [ -z "$TAG" ]; then
    echo "[ERROR] Could not resolve latest release tag." >&2
    exit 1
  fi
else
  case "$VERSION" in
    v*) TAG="$VERSION" ;;
    *) TAG="v$VERSION" ;;
  esac
fi

ARCHIVE="skill-ln-$TAG-$TARGET.tar.gz"
BASE_URL="https://github.com/$REPO/releases/download/$TAG"
ARCHIVE_PATH="$TMP_DIR/$ARCHIVE"
SUMS_PATH="$TMP_DIR/SHA256SUMS.txt"

echo "==> Downloading $ARCHIVE ($TAG)..."
fetch "$BASE_URL/SHA256SUMS.txt" "$SUMS_PATH"
fetch "$BASE_URL/$ARCHIVE" "$ARCHIVE_PATH"

EXPECTED_SHA="$(awk -v target="$ARCHIVE" '
  !/^#/ && NF >= 2 {
    fname = $2
    sub(/^\*/, "", fname)
    n = split(fname, parts, "/")
    if (tolower(parts[n]) == tolower(target)) { print tolower($1); exit }
  }
' "$SUMS_PATH")"

if [ -z "$EXPECTED_SHA" ]; then
  echo "[ERROR] Checksum for $ARCHIVE not found in SHA256SUMS.txt" >&2
  exit 1
fi

ACTUAL_SHA="$(compute_sha256 "$ARCHIVE_PATH")"
if [ "$ACTUAL_SHA" != "$EXPECTED_SHA" ]; then
  echo "[ERROR] SHA256 mismatch for $ARCHIVE! Expected=$EXPECTED_SHA Actual=$ACTUAL_SHA" >&2
  exit 1
fi
echo "[OK] SHA256 verified ($ACTUAL_SHA)"

tar -xzf "$ARCHIVE_PATH" -C "$TMP_DIR"
if [ ! -f "$TMP_DIR/skill-ln" ]; then
  echo "[ERROR] Archive $ARCHIVE did not contain skill-ln binary." >&2
  exit 1
fi

mkdir -p "$INSTALL_DIR"
cp "$TMP_DIR/skill-ln" "$INSTALL_DIR/skill-ln"
chmod +x "$INSTALL_DIR/skill-ln"
echo "[OK] Installed $INSTALL_DIR/skill-ln"

case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *)
    echo "[NOTE] Add '$INSTALL_DIR' to your PATH (e.g. export PATH=\"$INSTALL_DIR:\$PATH\")"
    PATH="$INSTALL_DIR:$PATH"
    export PATH
    ;;
esac

if [ "$SKIP_KB_SYNC" != "1" ]; then
  echo "==> Syncing single-file knowledge base (ln-kb.db)..."
  if ! "$INSTALL_DIR/skill-ln" kb-sync --version "$TAG"; then
    echo "[WARN] Online kb-sync failed. For offline hosts, download ln-kb.db manually and run: skill-ln kb-sync --from-file <path>" >&2
  fi
fi

if [ -n "$AGENT" ]; then
  echo "==> Installing embedded skills for agent '$AGENT'..."
  "$INSTALL_DIR/skill-ln" skill-install --agent "$AGENT" --global
else
  echo "[INFO] To install lightweight skills for your AI agent, run:"
  echo "       skill-ln skill-install --agent <antigravity|claude|cursor|gemini|standard> --global"
fi

echo ""
echo "==> Running skill-ln doctor..."
"$INSTALL_DIR/skill-ln" doctor
