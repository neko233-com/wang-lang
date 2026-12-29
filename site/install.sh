#!/bin/sh
# Wang installer for Apple Silicon macOS / Linux.
# Installs into $WANG_PREFIX/versions/vX.Y.Z and switches a symlink, so older
# versions stay on disk and can be selected again for rollback.
set -eu

REPO="neko233-com/wang-mig"
API="https://api.github.com/repos/$REPO/releases"
RELEASES="https://github.com/$REPO/releases"
VERSION="latest"
MIRROR="auto"
PREFIX="${WANG_PREFIX:-$HOME/.local/share/wang}"
ACTION="install"
USE_VERSION=""

usage() {
  cat <<'EOF'
Usage: install.sh [options]

  --version vX.Y.Z   Install a specific version (default: latest)
  --mirror NAME      auto | github | ghfast | ghproxy (default: auto)
  --prefix DIR       Install root (default: ~/.local/share/wang)
  --list             List installed versions
  --use vX.Y.Z       Switch to an already installed version
  --rollback vX.Y.Z  Alias of --use for rolling back
  --update           Install/switch to the latest release (default)
  -h, --help         Show this help

Examples:
  curl -fsSL https://wang.neko233.com/install.sh | sh
  curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --version v1.0.0
  curl -fsSL https://wang.neko233.com/install.sh | sh -s -- --rollback v1.0.0
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --mirror) MIRROR="${2:-}"; shift 2 ;;
    --prefix) PREFIX="${2:-}"; shift 2 ;;
    --use|--rollback) ACTION="use"; USE_VERSION="${2:-}"; shift 2 ;;
    --update) VERSION="latest"; shift ;;
    --list) ACTION="list"; shift ;;
    -h|--help) usage; exit 0 ;;
    *) echo "unknown option: $1" >&2; usage; exit 2 ;;
  esac
done

need() { command -v "$1" >/dev/null 2>&1 || { echo "missing required command: $1" >&2; exit 1; }; }

normalize() {
  # Installed versions may have a suffix, but must be a single directory name.
  case "$1" in ''|*[!a-zA-Z0-9._+-]*|*..*) echo "Invalid Wang version" >&2; return 2 ;; esac
  version=${1#[vV]}
  case "$version" in [a-zA-Z0-9]*) printf '%s' "$version" ;; *) echo "Invalid Wang version" >&2; return 2 ;; esac
}
current_version() {
  if [ -L "$PREFIX/current" ]; then
    basename "$(readlink "$PREFIX/current")" | sed 's/^[vV]//'
  fi
}

list_versions() {
  if [ ! -d "$PREFIX/versions" ]; then
    echo "没有已安装的版本。运行 install.sh 安装最新版。"
    return
  fi
  cur="$(current_version || true)"
  for d in "$PREFIX"/versions/v*; do
    [ -d "$d" ] || continue
    v="$(basename "$d" | sed 's/^[vV]//')"
    if [ "$v" = "$cur" ]; then printf '* v%s\n' "$v"; else printf '  v%s\n' "$v"; fi
  done
  echo ""
  echo "使用 --use / --rollback vX.Y.Z 切换版本。"
}

switch_current() {
  v="$(normalize "$1")"
  dir="$PREFIX/versions/v$v"
  if [ ! -x "$dir/wang" ]; then
    echo "版本 v$v 未安装：$dir" >&2
    exit 1
  fi
  mkdir -p "$PREFIX"
  ln -sfn "$dir" "$PREFIX/current"
  mkdir -p "$HOME/.local/bin"
  ln -sfn "$PREFIX/current/wang" "$HOME/.local/bin/wang"
  echo "[wang] current -> v$v"
  case ":$PATH:" in
    *":$HOME/.local/bin:"*) ;;
    *) echo "[wang] add $HOME/.local/bin to PATH to run 'wang' directly" ;;
  esac
}

detect_target() {
  # Only this command substitution may search the system tool directories.
  # Offline activation keeps its original PATH and needs no curl or tar.
  PATH="${PATH:+$PATH:}/usr/bin:/bin:/usr/sbin:/sbin"
  os="$(uname -s)"
  arch="$(uname -m)"
  case "$os:$arch" in
    Darwin:x86_64)
      # An installer launched by a translated shell sees the process ISA.
      # Request the native arm64 binary only on verified Apple Silicon.
      if [ "$(sysctl -n sysctl.proc_translated 2>/dev/null || :)" = 1 ] ||
         [ "$(sysctl -n hw.optional.arm64 2>/dev/null || :)" = 1 ]; then
        echo "aarch64-apple-darwin"
      else
        echo "unsupported platform: macOS requires Apple Silicon (arm64)" >&2
        return 1
      fi ;;
    Darwin:arm64|Darwin:aarch64) echo "aarch64-apple-darwin" ;;
    Linux:x86_64|Linux:amd64) echo "x86_64-unknown-linux-musl" ;;
    Linux:aarch64|Linux:arm64) echo "aarch64-unknown-linux-musl" ;;
    *) echo "" ;;
  esac
}

TARGET="$(detect_target)"
if [ -z "$TARGET" ]; then
  echo "unsupported platform: $(uname -s) $(uname -m)" >&2
  exit 1
fi

if [ "$ACTION" = "list" ]; then list_versions; exit 0; fi
if [ "$ACTION" = "use" ]; then
  [ -n "$USE_VERSION" ] || { echo "--use requires a version" >&2; exit 2; }
  switch_current "$USE_VERSION"
  "$PREFIX/current/wang" version
  exit 0
fi

# Only downloading a new release needs these tools. Installed versions
# remain switchable on offline hosts with no archive or network utilities.
need curl
need tar

TMP="$(mktemp -d "${TMPDIR:-/tmp}/wang-install.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
trap 'exit 1' HUP INT TERM

fetch() {
  # A transport can report exit status zero after an HTTP error on retry.
  # Check both the transfer and its final status before reading the file.
  status="$(curl -q -sS --proto '=https' --proto-redir '=https' --retry 3 --connect-timeout 15 \
    -w '%{http_code}' "$@")" || return 1
  [ "$status" = 200 ]
}

api_get() {
  # Only the GitHub API receives credentials. Never follow an API redirect
  # with an authorization header or send a token to a binary mirror.
  if [ -n "${GITHUB_TOKEN:-}" ]; then
    set -- -H "Authorization: Bearer $GITHUB_TOKEN" "$1"
  fi
  fetch --max-time 60 -o "$TMP/release.json" -H "User-Agent: wang-installer" -H "Accept: application/vnd.github+json" "$@"
}

release_values() {
  grep -o "\"$1\"[[:space:]]*:[[:space:]]*\"[^\"]*\"" "$TMP/release.json" | sed 's/^[^:]*:[[:space:]]*"//;s/"$//'
}

check_tag() {
  # Reject separators, newlines and extra path components before any request.
  case "$1" in *[!v0-9.]*) echo "Invalid Wang release tag" >&2; exit 2 ;; esac
  printf '%s\n' "$1" | grep -Eq '^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' ||
    { echo "Expected a stable Wang release vX.Y.Z" >&2; exit 2; }
}

metadata=yes
if [ "$VERSION" = "latest" ]; then
  if api_get "$API/latest"; then
    TAG="$(release_values tag_name)"
  else
    # Inspect the first official redirect only. Never request a URL supplied
    # by the redirect, or treat a malformed successful API reply as an outage.
    metadata=no
    redirect="$(curl -q -fsS --proto '=https' --head --connect-timeout 15 --max-time 60 \
      -o /dev/null -w '%{http_code} %{redirect_url}' "$RELEASES/latest")" ||
      { echo "Cannot resolve the latest Wang release" >&2; exit 1; }
    case "${redirect%% *}" in
      301|302|303|307|308) ;;
      *) echo "Missing official Wang release redirect" >&2; exit 1 ;;
    esac
    destination="${redirect#* }"
    TAG="${destination#"$RELEASES/tag/"}"
    [ "$destination" = "$RELEASES/tag/$TAG" ] || { echo "Unexpected Wang release redirect" >&2; exit 1; }
  fi
  check_tag "$TAG"
else
  TAG="v$(normalize "$VERSION")"
  check_tag "$TAG"
  if ! api_get "$API/tags/$TAG"; then metadata=no; fi
fi
VER="${TAG#v}"
ASSET="wang-$VER-$TARGET.tar.gz"

BASE="$RELEASES/download/$TAG"
URL="$BASE/$ASSET"
SUM_URL="$BASE/SHA256SUMS"
if [ "$metadata" = yes ]; then
  [ "$(release_values tag_name)" = "$TAG" ] || { echo "Release tag mismatch for $ASSET" >&2; exit 1; }
  urls="$(release_values browser_download_url)"
  for required in "$URL" "$SUM_URL"; do
    printf '%s\n' "$urls" | grep -Fxq "$required" || { echo "Missing release asset: $required" >&2; exit 1; }
  done
else
  echo "[wang] GitHub API unavailable; verifying the official release at $BASE" >&2
fi

try_download() {
  src="$1"; out="$2"
  case "$MIRROR" in
    github) candidates="$src" ;;
    ghfast) candidates="https://ghfast.top/$src" ;;
    ghproxy) candidates="https://gh-proxy.com/$src" ;;
    auto) candidates="$src https://ghfast.top/$src https://gh-proxy.com/$src" ;;
    *) echo "unknown mirror: $MIRROR" >&2; exit 2 ;;
  esac
  for candidate in $candidates; do
    echo "[wang] downloading $candidate"
    if fetch -L --max-time 300 -o "$out" "$candidate"; then
      [ -s "$out" ] && return 0
    fi
    rm -f "$out"
  done
  return 1
}

# A mirror may transport a public archive, never the checksum that approves it.
SUMS="$TMP/SHA256SUMS"
fetch -L --max-time 120 --max-filesize 1048576 -o "$SUMS" "$SUM_URL" ||
  { echo "Cannot download SHA256SUMS for $ASSET" >&2; exit 1; }
expected="$(LC_ALL=C awk -v file="$ASSET" '
  { sub(/\r$/, "") }
  $2 == file || $2 == "*" file {
    if (NF != 2 || length($1) != 64 || $1 !~ /^[0-9A-Fa-f]+$/) exit 1
    digest = tolower($1)
    if (seen != "" && seen != digest) exit 1
    seen = digest
  }
  END { if (seen == "") exit 1; print seen }
' "$SUMS")" || { echo "Missing, invalid or conflicting SHA256SUMS entry for $ASSET" >&2; exit 1; }

ARCHIVE="$TMP/$ASSET"
try_download "$URL" "$ARCHIVE" || { echo "下载失败：$ASSET" >&2; exit 1; }
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum < "$ARCHIVE")"
else
  need shasum
  actual="$(shasum -a 256 < "$ARCHIVE")"
fi
[ "${actual%% *}" = "$expected" ] || { echo "SHA256 mismatch for $ASSET" >&2; exit 1; }
echo "[wang] sha256 ok"

mkdir -p "$TMP/extract"
tar -xzf "$ARCHIVE" -C "$TMP/extract"
BIN="$(find "$TMP/extract" -type f -name wang | head -n1)"
[ -n "$BIN" ] || { echo "归档中没有 wang" >&2; exit 1; }
mkdir -p "$PREFIX/versions/v$VER"
cp "$BIN" "$PREFIX/versions/v$VER/wang"
chmod +x "$PREFIX/versions/v$VER/wang"
HOST_LIB="$(find "$TMP/extract" -type f \( -name 'libwang_host.so' -o -name 'libwang_host.dylib' \) | head -n1)"
if [ -n "$HOST_LIB" ]; then
  cp "$HOST_LIB" "$PREFIX/versions/v$VER/$(basename "$HOST_LIB")"
fi
switch_current "$VER"
echo "[wang] installed v$VER to $PREFIX/versions/v$VER"
"$PREFIX/current/wang" version
echo ""
list_versions
