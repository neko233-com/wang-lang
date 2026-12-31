#!/bin/sh
# Wang installer for Apple Silicon macOS / Linux.
# Installs into $WANG_PREFIX/versions/vX.Y.Z and switches a symlink, so older
# versions stay on disk and can be selected again for rollback.
set -eu

REPO="neko233-com/wang-lang"
API="https://api.github.com/repos/$REPO/releases"
RELEASES="https://github.com/$REPO/releases"
VERSION="latest"
MIRROR="auto"
PREFIX="${WANG_PREFIX:-$HOME/.local/share/wang}"
ACTION="install"
LOCK_PREFIX=""
LOCK_USER=""
STAGE=""
LINK_STAGE=""
SHIM_CREATED=""
TMP=""
USE_VERSION=""
OFFLINE_ROOT=""
OFFLINE_SUMS_SHA=""

usage() {
  cat <<'EOF'
Usage: install.sh [options]

  --version vX.Y.Z   Install a specific version (default: latest)
  --mirror NAME      auto | github | ghfast | ghproxy (default: auto)
  --prefix DIR       Install root (default: ~/.local/share/wang)
  --offline-release-root DIR  Explicit local release root with TAG/ASSET and TAG/SHA256SUMS
  --offline-sums-sha256 SHA    Independently trusted exact local SHA256SUMS digest (requires explicit version)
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
    --offline-release-root) [ $# -ge 2 ] && [ -n "$2" ] || exit 2; OFFLINE_ROOT="$2"; shift 2 ;;
    --offline-sums-sha256) [ $# -ge 2 ] && [ -n "$2" ] || exit 2; OFFLINE_SUMS_SHA="$2"; shift 2 ;;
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

# Only cooperating installers are serialized; a stale lock is a hard refusal
# (never reclaim or delete another writer's lock automatically).
cleanup() {
  if [ -n "$SHIM_CREATED" ] && [ -L "$SHIM_CREATED" ] &&
     [ "$(readlink "$SHIM_CREATED")" = "$PREFIX/current/wang" ]; then
    # After successful rename, keep the shim even if interrupted just before
    # clearing the local receipt. Otherwise undo only our exact newly-created link.
    if [ ! -L "$PREFIX/current" ] || [ "$(readlink "$PREFIX/current")" != "${SHIM_TARGET:-}" ]; then
      rm -f "$SHIM_CREATED"
    fi
  fi
  [ -z "$LINK_STAGE" ] || { rm -f "$LINK_STAGE/current"; rmdir "$LINK_STAGE"; } || :
  [ -z "$STAGE" ] || { rm -f "$STAGE/wang" "$STAGE/libwang_host.so" "$STAGE/libwang_host.dylib" "$STAGE/.wang-release-receipt"; rmdir "$STAGE"; } || :
  [ -z "$TMP" ] || rm -rf "$TMP"
  [ -z "$LOCK_PREFIX" ] || rmdir "$LOCK_PREFIX" || :
  [ -z "$LOCK_USER" ] || rmdir "$LOCK_USER" || :
}
trap cleanup EXIT
trap 'exit 1' HUP INT TERM

absolute_path() (
  case "$1" in /) return 0;; /*) ;; *) echo "Wang paths must be absolute: $1" >&2; return 1;; esac
  # Check ancestors before creating any descendant (cooperating writers;
  # no promise against a noncooperating same-user path-race attacker).
  case "$1" in *//*|*'/../'*|*'/./'*|*/..|*/.|*/) echo "Invalid Wang directory: $1" >&2; return 1;; esac
  absolute_path "$(dirname "$1")" || return 1
  [ ! -L "$1" ] || { echo "Refusing redirected Wang directory: $1" >&2; return 1; }
  if [ ! -d "$1" ]; then
    mkdir "$1" || return 1
  fi
  [ "$(cd "$1" && pwd -P)" = "$1" ] || { echo "Refusing redirected Wang directory: $1" >&2; return 1; }
)
lock_install() {
  absolute_path "$HOME/.local/bin"
  absolute_path "$PREFIX"
  absolute_path "$PREFIX/versions"
  # Global user shim before prefix, consistent order for concurrent prefixes.
  mkdir "$HOME/.local/bin/.wang-install.lock" || { echo "Another Wang installation or stale user lock" >&2; return 1; }
  LOCK_USER="$HOME/.local/bin/.wang-install.lock"
  mkdir "$PREFIX/.wang-install.lock" || { echo "Another Wang installation or stale prefix lock" >&2; return 1; }
  LOCK_PREFIX="$PREFIX/.wang-install.lock"
}
owned_version() {
  [ -d "$1" ] && [ ! -L "$1" ] && [ -f "$1/wang" ] && [ ! -L "$1/wang" ] && [ -x "$1/wang" ]
}
hash_file() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum < "$1"; else shasum -a 256 < "$1"; fi
}
# Receipt-less old generations are only an explicitly selected local use.
# Any receipt-bearing generation must match its complete immutable payload.
verify_installed_receipt() (
  selected_dir="$1"; selected_version="$2"
  receipt="$selected_dir/.wang-release-receipt"
  if [ ! -e "$receipt" ] && [ ! -L "$receipt" ]; then return 0; fi
  [ -f "$receipt" ] && [ ! -L "$receipt" ] && [ "$(wc -c < "$receipt")" -le 4096 ] ||
    { echo "Invalid installed generation receipt" >&2; return 1; }
  case "$TARGET" in *-apple-darwin) selected_host=libwang_host.dylib;; *) selected_host=libwang_host.so;; esac
  {
    IFS= read -r schema &&
    IFS= read -r tag &&
    IFS= read -r platform &&
    IFS= read -r archive &&
    IFS= read -r exe &&
    IFS= read -r host &&
    ! IFS= read -r extra && [ -z "${extra:-}" ]
  } < "$receipt" || { echo "Invalid installed generation receipt fields" >&2; return 1; }
  [ "$schema" = "wang-release/1" ] && [ "$tag" = "tag=v$selected_version" ] && [ "$platform" = "target=$TARGET" ] ||
    { echo "Installed generation identity mismatch" >&2; return 1; }
  case "$archive" in archive-sha256=*) archive_digest=${archive#archive-sha256=};; *) return 1;; esac
  case "$archive_digest" in *[!0-9a-f]*) return 1;; esac
  [ "${#archive_digest}" -eq 64 ] || return 1
  actual="$(hash_file "$selected_dir/wang")"
  [ "$exe" = "wang=${actual%% *}" ] || { echo "Installed executable hash mismatch" >&2; return 1; }
  expected_count=2
  if [ -e "$selected_dir/$selected_host" ] || [ -L "$selected_dir/$selected_host" ]; then
    [ -f "$selected_dir/$selected_host" ] && [ ! -L "$selected_dir/$selected_host" ] || return 1
    actual="$(hash_file "$selected_dir/$selected_host")"
    [ "$host" = "$selected_host=${actual%% *}" ] || { echo "Installed host library hash mismatch" >&2; return 1; }
    expected_count=3
  else
    [ "$host" = "$selected_host=absent" ] || return 1
  fi
  count=0
  for member in "$selected_dir"/* "$selected_dir"/.[!.]* "$selected_dir"/..?*; do
    [ -e "$member" ] || [ -L "$member" ] || continue
    case "$member" in
      "$selected_dir/wang"|"$receipt") ;;
      "$selected_dir/$selected_host") [ "$expected_count" -eq 3 ] || return 1 ;;
      *) echo "Unexpected immutable generation member" >&2; return 1 ;;
    esac
    [ -f "$member" ] && [ ! -L "$member" ] || return 1
    count=$((count+1))
  done
  [ "$count" -eq "$expected_count" ]
)
switch_current() {
  v="$(normalize "$1")"
  dir="$PREFIX/versions/v$v"
  owned_version "$dir" || { echo "Refusing absent or redirected Wang version: $dir" >&2; return 1; }
  verify_installed_receipt "$dir" "$v" || return 1
  # Validate the selected executable before changing the active generation.
  [ "$("$dir/wang" version)" = "wang $v" ] || { echo "Wrong Wang executable version in $dir" >&2; return 1; }
  if [ -L "$PREFIX/current" ]; then
    old="$(readlink "$PREFIX/current")"
    case "$old" in "$PREFIX/versions/v"*) ;; *) echo "Refusing foreign current link" >&2; return 1;; esac
    old_version="$(normalize "${old#"$PREFIX/versions/v"}")" || return 1
    [ "$old" = "$PREFIX/versions/v$old_version" ] && owned_version "$old" ||
      { echo "Refusing foreign current link" >&2; return 1; }
  elif [ -e "$PREFIX/current" ]; then
    echo "Refusing non-link current path" >&2; return 1
  fi
  shim="$HOME/.local/bin/wang"
  if [ -L "$shim" ]; then
    [ "$(readlink "$shim")" = "$PREFIX/current/wang" ] || { echo "Refusing foreign wang command link" >&2; return 1; }
  elif [ -e "$shim" ]; then
    echo "Refusing foreign wang command path" >&2; return 1
  else
    # A first install creates an exact shim, never force-overwrites a file.
    ln -s "$PREFIX/current/wang" "$shim" || return 1
    SHIM_CREATED="$shim"
    SHIM_TARGET="$dir"
  fi
  LINK_STAGE="$(mktemp -d "$PREFIX/.wang-link.XXXXXX")"
  ln -s "$dir" "$LINK_STAGE/current"
  # A single same-filesystem rename, not unlink + symlink, and never treat
  # a current symlink-to-directory as a destination directory.
  case "$TARGET" in
    *-apple-darwin) mv -fh "$LINK_STAGE/current" "$PREFIX/current" ;;
    *-linux-musl) mv -fT "$LINK_STAGE/current" "$PREFIX/current" ;;
    *) return 1 ;;
  esac
  SHIM_CREATED=""
  rmdir "$LINK_STAGE"
  LINK_STAGE=""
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

if [ -n "$OFFLINE_ROOT" ] || [ -n "$OFFLINE_SUMS_SHA" ]; then
  [ "$ACTION" = install ] && [ "$VERSION" != latest ] && [ -n "$OFFLINE_ROOT" ] &&
    printf '%s\n' "$OFFLINE_SUMS_SHA" | grep -Eq '^[0-9a-f]{64}$' ||
      { echo "Offline release requires an explicit version, absolute root, and trusted SHA256SUMS SHA256" >&2; exit 2; }
  case "$OFFLINE_ROOT" in /*) ;; *) echo "Offline release root must be absolute" >&2; exit 2;; esac
  [ -d "$OFFLINE_ROOT" ] && [ ! -L "$OFFLINE_ROOT" ] &&
    [ "$(CDPATH= cd -P "$OFFLINE_ROOT" && pwd -P)" = "$OFFLINE_ROOT" ] ||
      { echo "Offline release root must be an existing physical canonical directory" >&2; exit 2; }
fi
if [ "$ACTION" = "list" ]; then list_versions; exit 0; fi
if [ "$ACTION" = "use" ]; then
  [ -n "$USE_VERSION" ] || { echo "--use requires a version" >&2; exit 2; }
  lock_install
  switch_current "$USE_VERSION"
  "$PREFIX/current/wang" version
  exit 0
fi

# Only downloading a new release needs these tools. Installed versions
# remain switchable on offline hosts with no archive or network utilities.
[ -n "$OFFLINE_ROOT" ] || need curl
need tar

TMP="$(mktemp -d "${TMPDIR:-/tmp}/wang-install.XXXXXX")"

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
if [ -n "$OFFLINE_ROOT" ]; then
  TAG="v$(normalize "$VERSION")"
  check_tag "$TAG"
  OFFLINE_TAG="$OFFLINE_ROOT/$TAG"
  [ -d "$OFFLINE_TAG" ] && [ ! -L "$OFFLINE_TAG" ] || { echo "Missing physical offline release generation" >&2; exit 1; }
elif [ "$VERSION" = "latest" ]; then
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
if [ -n "$OFFLINE_ROOT" ]; then
  : # Local trusted digest is the sole authority; no network or mirror fallback.
elif [ "$metadata" = yes ]; then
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
if [ -n "$OFFLINE_ROOT" ]; then
  [ -f "$OFFLINE_TAG/SHA256SUMS" ] && [ ! -L "$OFFLINE_TAG/SHA256SUMS" ] &&
    [ "$(wc -c < "$OFFLINE_TAG/SHA256SUMS")" -le 1048576 ] || { echo "Invalid offline checksum manifest" >&2; exit 1; }
  cp "$OFFLINE_TAG/SHA256SUMS" "$SUMS"
  trusted="$(hash_file "$SUMS")"
  [ "$(wc -c < "$SUMS")" -le 1048576 ] && [ "${trusted%% *}" = "$OFFLINE_SUMS_SHA" ] ||
    { echo "Offline checksum manifest identity mismatch" >&2; exit 1; }
else
  fetch -L --max-time 120 --max-filesize 1048576 -o "$SUMS" "$SUM_URL" ||
    { echo "Cannot download SHA256SUMS for $ASSET" >&2; exit 1; }
fi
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
if [ -n "$OFFLINE_ROOT" ]; then
  [ -f "$OFFLINE_TAG/$ASSET" ] && [ ! -L "$OFFLINE_TAG/$ASSET" ] && [ -s "$OFFLINE_TAG/$ASSET" ] ||
    { echo "Invalid offline release archive" >&2; exit 1; }
  cp "$OFFLINE_TAG/$ASSET" "$ARCHIVE"
else
  try_download "$URL" "$ARCHIVE" || { echo "下载失败：$ASSET" >&2; exit 1; }
fi
if command -v sha256sum >/dev/null 2>&1; then
  actual="$(sha256sum < "$ARCHIVE")"
else
  need shasum
  actual="$(shasum -a 256 < "$ARCHIVE")"
fi
[ "${actual%% *}" = "$expected" ] || { echo "SHA256 mismatch for $ASSET" >&2; exit 1; }
echo "[wang] sha256 ok"

# The checksum-approved release has an exact flat payload, not arbitrary
# extracted paths, links, duplicate names or archive-selected destinations.
case "$TARGET" in *-apple-darwin) HOST_NAME=libwang_host.dylib;; *) HOST_NAME=libwang_host.so;; esac
tar -tzf "$ARCHIVE" > "$TMP/members"
LC_ALL=C awk -v host="$HOST_NAME" '
  $0=="wang" { if (++bin!=1) exit 1; next }
  $0==host { if (++lib!=1) exit 1; next }
  { exit 1 }
  END { if (bin!=1) exit 1 }
' "$TMP/members" || { echo "Unexpected archive members" >&2; exit 1; }
LC_ALL=C tar -tvzf "$ARCHIVE" > "$TMP/member-types"
LC_ALL=C awk 'substr($0,1,1)!="-" {exit 1} END {if(NR==0)exit 1}' "$TMP/member-types" ||
  { echo "Archive must contain only regular files" >&2; exit 1; }
[ "$(wc -l < "$TMP/members" | tr -d ' ')" = "$(wc -l < "$TMP/member-types" | tr -d ' ')" ] ||
  { echo "Archive inventory mismatch" >&2; exit 1; }
mkdir "$TMP/extract"
tar -xzf "$ARCHIVE" -C "$TMP/extract"
[ -f "$TMP/extract/wang" ] && [ ! -L "$TMP/extract/wang" ] ||
  { echo "Invalid extracted executable" >&2; exit 1; }

lock_install
STAGE="$(mktemp -d "$PREFIX/versions/.wang-stage.XXXXXX")"
cp "$TMP/extract/wang" "$STAGE/wang"
chmod +x "$STAGE/wang"
if [ -e "$TMP/extract/$HOST_NAME" ]; then
  [ -f "$TMP/extract/$HOST_NAME" ] && [ ! -L "$TMP/extract/$HOST_NAME" ] ||
    { echo "Invalid extracted host library" >&2; exit 1; }
  cp "$TMP/extract/$HOST_NAME" "$STAGE/$HOST_NAME"
fi
exe_digest="$(hash_file "$STAGE/wang")"
host_digest=absent
if [ -f "$STAGE/$HOST_NAME" ]; then
  host_digest="$(hash_file "$STAGE/$HOST_NAME")"
fi
printf 'wang-release/1\ntag=%s\ntarget=%s\narchive-sha256=%s\nwang=%s\n%s=%s\n' "$TAG" "$TARGET" "$expected" "${exe_digest%% *}" "$HOST_NAME" "${host_digest%% *}" > "$STAGE/.wang-release-receipt"
[ "$("$STAGE/wang" version)" = "wang $VER" ] || { echo "Wrong staged Wang version" >&2; exit 1; }
dest="$PREFIX/versions/v$VER"
if [ -e "$dest" ] || [ -L "$dest" ]; then
  owned_version "$dest" && verify_installed_receipt "$dest" "$VER" && [ -f "$dest/.wang-release-receipt" ] && [ ! -L "$dest/.wang-release-receipt" ] &&
    cmp -s "$STAGE/.wang-release-receipt" "$dest/.wang-release-receipt" &&
    cmp -s "$STAGE/wang" "$dest/wang" || { echo "Existing generation differs or is not receipt-verified; refusing overwrite" >&2; exit 1; }
  for member in libwang_host.so libwang_host.dylib; do
    if [ -e "$STAGE/$member" ]; then
      [ -f "$dest/$member" ] && [ ! -L "$dest/$member" ] && cmp -s "$STAGE/$member" "$dest/$member" ||
        { echo "Existing host library differs; refusing overwrite" >&2; exit 1; }
    else
      [ ! -e "$dest/$member" ] && [ ! -L "$dest/$member" ] ||
        { echo "Unexpected existing host library; refusing overwrite" >&2; exit 1; }
    fi
  done
else
  # Same-parent staging, no active generation mutation. Cooperating installers
  # hold both locks; no overwrite of any preexisting managed generation.
  mv "$STAGE" "$dest"
  STAGE=""
fi
switch_current "$VER"
echo "[wang] installed v$VER to $PREFIX/versions/v$VER"
"$PREFIX/current/wang" version
echo ""
list_versions
