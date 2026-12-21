#!/usr/bin/env bash
# Launch RustCal with native Linux IME integration.
# Native Wayland (winit) should use the compositor's text-input protocol;
# do not force GTK/Qt IM modules onto this non-GTK/non-Qt application.
set -euo pipefail

APP_BIN="${RUSTCAL_BIN:-./target/release/rust_cal}"
if [[ ! -x "$APP_BIN" ]]; then
  echo "RustCal executable not found: $APP_BIN" >&2
  echo "Build first with: cargo build --release" >&2
  exit 127
fi

# XIM is used by native X11 applications. Preserve an explicit user choice.
if [[ -n "${DISPLAY:-}" && -z "${XMODIFIERS:-}" ]]; then
  export XMODIFIERS='@im=fcitx'
fi

if [[ -n "${WAYLAND_DISPLAY:-}" ]]; then
  # Avoid forcing GTK/Qt IM modules: this is a native winit client and should
  # negotiate Wayland text-input with the compositor/input-method daemon.
  unset GTK_IM_MODULE QT_IM_MODULE SDL_IM_MODULE || true
fi

exec "$APP_BIN" "$@"
