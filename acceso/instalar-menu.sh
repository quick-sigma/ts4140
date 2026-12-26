#!/usr/bin/env bash
# Instala el acceso «TS-4140» en el menú de inicio del usuario.
# Copia el lanzador a ~/.local/bin, el icono a hicolor y la entrada .desktop a
# ~/.local/share/applications. Volver a ejecutarlo tras mover el proyecto.
set -euo pipefail

HERE="$(cd "$(dirname "$0")" && pwd)"
PROJ="$(cd "$HERE/.." && pwd)"
BIN_DIR="${HOME}/.local/bin"
APPS_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_BASE="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor"
SCALABLE="${ICON_BASE}/scalable/apps"
PNG_DIR="${ICON_BASE}/256x256/apps"

mkdir -p "$BIN_DIR" "$APPS_DIR" "$SCALABLE" "$PNG_DIR"

sed "s|__PROJ__|$PROJ|g" "$HERE/ts4140-launcher.sh.in" > "$BIN_DIR/ts4140"
chmod +x "$BIN_DIR/ts4140"

cp "$HERE/ts4140.svg" "$SCALABLE/ts4140.svg"
if command -v rsvg-convert >/dev/null 2>&1; then
    rsvg-convert -w 256 -h 256 "$HERE/ts4140.svg" -o "$PNG_DIR/ts4140.png"
elif command -v inkscape >/dev/null 2>&1; then
    inkscape "$HERE/ts4140.svg" --export-type=png --export-filename="$PNG_DIR/ts4140.png" --export-width=256 >/dev/null 2>&1 || true
elif command -v ffmpeg >/dev/null 2>&1; then
    ffmpeg -y -loglevel error -i "$HERE/ts4140.svg" -vf scale=256:256 "$PNG_DIR/ts4140.png" || true
elif command -v convert >/dev/null 2>&1; then
    convert -background none -resize 256x256 "$HERE/ts4140.svg" "$PNG_DIR/ts4140.png" 2>/dev/null || true
fi

sed -e "s|__LAUNCHER__|$BIN_DIR/ts4140|g" -e "s|__ICON__|ts4140|g" \
    "$HERE/ts4140.desktop.in" > "$APPS_DIR/ts4140.desktop"
chmod +x "$APPS_DIR/ts4140.desktop"
if command -v desktop-file-validate >/dev/null 2>&1; then
    desktop-file-validate "$APPS_DIR/ts4140.desktop"
fi
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APPS_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -q -t -f "$ICON_BASE" >/dev/null 2>&1 || true
fi

echo "acceso instalado: $APPS_DIR/ts4140.desktop -> $BIN_DIR/ts4140"
echo "proyecto: $PROJ"
