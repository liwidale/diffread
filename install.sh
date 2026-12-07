#!/usr/bin/env bash
set -euo pipefail

REPO="liwidale/diffread"
INSTALL_DIR="${DIFFREAD_INSTALL_DIR:-$HOME/.local/bin}"

detect_platform() {
  local os arch
  case "$(uname -s)" in
    Darwin) os="macos" ;;
    Linux) os="linux" ;;
    *)
      echo "error: unsupported OS $(uname -s) — build from source with cargo install --git https://github.com/$REPO" >&2
      exit 1
      ;;
  esac

  case "$(uname -m)" in
    x86_64|amd64) arch="x64" ;;
    arm64|aarch64) arch="arm64" ;;
    *)
      echo "error: unsupported architecture $(uname -m) — build from source with cargo install --git https://github.com/$REPO" >&2
      exit 1
      ;;
  esac

  echo "${os}-${arch}"
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    echo ""
  fi
}

ensure_path() {
  case ":$PATH:" in
    *":$INSTALL_DIR:"*) return 0 ;;
  esac

  local profile=""
  if [ -n "${ZSH_VERSION:-}" ] || [ "${SHELL:-}" = "/bin/zsh" ] || [ -f "$HOME/.zshrc" ]; then
    profile="$HOME/.zshrc"
  elif [ -f "$HOME/.bashrc" ]; then
    profile="$HOME/.bashrc"
  elif [ -f "$HOME/.profile" ]; then
    profile="$HOME/.profile"
  fi

  local export_line="export PATH=\"$INSTALL_DIR:\$PATH\""
  if [ -n "$profile" ] && ! grep -qs "$INSTALL_DIR" "$profile" 2>/dev/null; then
    printf "\n%s\n" "$export_line" >> "$profile"
    echo "Added $INSTALL_DIR to $profile"
  fi
  echo "Run \`export PATH=\"$INSTALL_DIR:\$PATH\"\` or open a new shell, then type \`diffread\`."
}

main() {
  local target version archive url checksum_url tmpdir
  target="$(detect_platform)"

  if [ -n "${DIFFREAD_VERSION:-}" ]; then
    version="$DIFFREAD_VERSION"
  else
    version="$(curl -fsSL "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null \
      | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1 || true)"
  fi

  if [ -z "$version" ]; then
    if command -v cargo >/dev/null 2>&1; then
      echo "No prebuilt release found yet. Installing from source via cargo..."
      cargo install --git "https://github.com/$REPO" --locked
      echo "Installed diffread via cargo. Run \`diffread\` to open the interactive menu."
      exit 0
    fi
    echo "error: no published release found and cargo is not installed — install Rust from https://rustup.rs and retry" >&2
    exit 1
  fi

  archive="diffread-${version}-${target}.tar.gz"
  url="https://github.com/$REPO/releases/download/${version}/${archive}"
  checksum_url="https://github.com/$REPO/releases/download/${version}/checksums.txt"

  tmpdir="$(mktemp -d)"
  trap 'rm -rf "$tmpdir"' EXIT

  echo "Downloading DiffRead ${version} (${target})..."
  curl -fsSL "$url" -o "$tmpdir/$archive"

  if curl -fsSL "$checksum_url" -o "$tmpdir/checksums.txt" 2>/dev/null; then
    local expected actual
    expected="$(grep " ${archive}$" "$tmpdir/checksums.txt" | awk '{print $1}' | head -n 1 || true)"
    actual="$(sha256_file "$tmpdir/$archive")"
    if [ -n "$expected" ] && [ -n "$actual" ] && [ "$expected" != "$actual" ]; then
      echo "error: SHA-256 verification failed for ${archive} — aborting install" >&2
      exit 1
    fi
  fi

  local proxy_was_running=0
  if curl -fsS --max-time 1 "http://127.0.0.1:4789/_diffread/health" >/dev/null 2>&1; then
    proxy_was_running=1
  fi

  mkdir -p "$INSTALL_DIR"
  tar -xzf "$tmpdir/$archive" -C "$tmpdir"
  install -m 755 "$tmpdir/diffread" "$INSTALL_DIR/diffread"

  echo "Installed diffread ${version} to $INSTALL_DIR/diffread"
  if [ "$proxy_was_running" -eq 1 ]; then
    "$INSTALL_DIR/diffread" service stop >/dev/null 2>&1 || true
    "$INSTALL_DIR/diffread" service start >/dev/null 2>&1 && echo "Restarted background DiffRead proxy with ${version}" || true
  fi
  ensure_path
  echo "Run \`diffread\` to open the interactive control center."
}

main "$@"
