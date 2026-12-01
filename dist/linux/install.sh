#!/bin/sh
set -eu

HERE=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
BIN_DIR="${XDG_BIN_HOME:-$HOME/.local/bin}"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"

mkdir -p "$BIN_DIR" "$APP_DIR" "$ICON_DIR"
install -m 755 "$HERE/FerrumLauncher" "$BIN_DIR/FerrumLauncher"
install -m 644 "$HERE/ferrum-launcher.desktop" "$APP_DIR/ferrum-launcher.desktop"
install -m 644 "$HERE/ferrum.png" "$ICON_DIR/ferrum.png"

if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" >/dev/null 2>&1 || true
fi

printf 'Ferrum Launcher installed to %s\n' "$BIN_DIR/FerrumLauncher"
printf 'Launch it from the app menu or run: %s\n' "$BIN_DIR/FerrumLauncher"
