#!/usr/bin/env bash
set -euo pipefail

INSTALL_DIR="${DIFFREAD_INSTALL_DIR:-$HOME/.local/bin}"
DATA_DIR="$HOME/.diffread"

find_binary() {
  if command -v diffread >/dev/null 2>&1; then
    command -v diffread
    return 0
  fi
  for candidate in "$INSTALL_DIR/diffread" "$HOME/.local/bin/diffread" "$HOME/.cargo/bin/diffread"; do
    if [ -x "$candidate" ]; then
      echo "$candidate"
      return 0
    fi
  done
  return 1
}

main() {
  local bin=""
  if bin="$(find_binary 2>/dev/null || true)" && [ -n "$bin" ]; then
    echo "Reverting agent integrations..."
    "$bin" setup --all --uninstall --desktop-env --non-interactive >/dev/null 2>&1 || true
    echo "Stopping and removing background service..."
    "$bin" service uninstall >/dev/null 2>&1 || true
  fi

  case "$(uname -s)" in
    Darwin)
      for plist in \
        "$HOME/Library/LaunchAgents/com.liwidale.diffread.plist" \
        "$HOME/Library/LaunchAgents/com.liwidale.diffread.env.plist"; do
        if [ -f "$plist" ]; then
          launchctl unload -w "$plist" >/dev/null 2>&1 || true
          rm -f "$plist"
        fi
      done
      ;;
    Linux)
      if [ -f "$HOME/.config/systemd/user/diffread.service" ]; then
        systemctl --user disable --now diffread.service >/dev/null 2>&1 || true
        rm -f "$HOME/.config/systemd/user/diffread.service"
        systemctl --user daemon-reload >/dev/null 2>&1 || true
      fi
      rm -f "$HOME/.config/environment.d/90-diffread.conf"
      ;;
  esac

  local removed_bins=0
  for candidate in "$INSTALL_DIR/diffread" "$HOME/.local/bin/diffread" "$HOME/.cargo/bin/diffread"; do
    if [ -f "$candidate" ]; then
      rm -f "$candidate"
      echo "Removed $candidate"
      removed_bins=$((removed_bins + 1))
    fi
  done

  if [ -d "$DATA_DIR" ]; then
    rm -rf "$DATA_DIR"
    echo "Removed $DATA_DIR"
  fi

  if [ "$removed_bins" -eq 0 ] && [ -z "$bin" ]; then
    echo "DiffRead was not installed. Cleaned any remaining local state."
  else
    echo "DiffRead has been completely removed."
  fi
}

main "$@"
