#!/usr/bin/env bash
set -euo pipefail

# Instalador rápido de SolarHaze para Linux Mint XFCE / Ubuntu / Debian
# Instala el AppImage en ~/.local/bin para permitir auto-actualizaciones en 1 clic sin sudo
# y crea accesos directos en el Menú de Aplicaciones y en el Escritorio.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
APP_BIN_DIR="$HOME/.local/bin"
APP_ICON_DIR="$HOME/.local/share/icons/hicolor/256x256/apps"
APP_DESKTOP_DIR="$HOME/.local/share/applications"
TARGET_APPIMAGE="$APP_BIN_DIR/SolarHaze.AppImage"
ICON_PATH="$APP_ICON_DIR/solarhaze.png"

echo "=== Instalador de SolarHaze para Linux Mint XFCE ==="

# 1. Buscar el archivo .AppImage junto al script o descargarlo desde la última Release
SOURCE_APPIMAGE=""
if [ -f "$SCRIPT_DIR/SolarHaze-linux-x64.AppImage" ]; then
  SOURCE_APPIMAGE="$SCRIPT_DIR/SolarHaze-linux-x64.AppImage"
else
  FOUND="$(find "$SCRIPT_DIR" -maxdepth 1 -iname "*SolarHaze*.AppImage" | head -n 1 || true)"
  if [ -n "$FOUND" ]; then
    SOURCE_APPIMAGE="$FOUND"
  fi
fi

mkdir -p "$APP_BIN_DIR" "$APP_ICON_DIR" "$APP_DESKTOP_DIR"

if [ -n "$SOURCE_APPIMAGE" ]; then
  echo "[1/4] Copiando $(basename "$SOURCE_APPIMAGE") a $TARGET_APPIMAGE..."
  cp -f "$SOURCE_APPIMAGE" "$TARGET_APPIMAGE"
else
  echo "[1/4] Descargando última versión desde GitHub Releases..."
  DL_URL="https://github.com/Mau-Mountain/SolarHaze/releases/latest/download/SolarHaze-linux-x64.AppImage"
  if command -v curl >/dev/null 2>&1; then
    curl -fL "$DL_URL" -o "$TARGET_APPIMAGE"
  elif command -v wget >/dev/null 2>&1; then
    wget -O "$TARGET_APPIMAGE" "$DL_URL"
  else
    echo "Error: se necesita curl o wget para descargar SolarHaze." >&2
    exit 1
  fi
fi

chmod +x "$TARGET_APPIMAGE"

# 2. Extraer ícono oficial del AppImage si está disponible
echo "[2/4] Configurando ícono de aplicación..."
TMP_EXTRACT="$(mktemp -d)"
cleanup() { rm -rf "$TMP_EXTRACT"; }
trap cleanup EXIT

(
  cd "$TMP_EXTRACT"
  "$TARGET_APPIMAGE" --appimage-extract "*.png" >/dev/null 2>&1 || true
  "$TARGET_APPIMAGE" --appimage-extract ".DirIcon" >/dev/null 2>&1 || true
  "$TARGET_APPIMAGE" --appimage-extract "usr/share/icons/hicolor/256x256/apps/*.png" >/dev/null 2>&1 || true
  "$TARGET_APPIMAGE" --appimage-extract "usr/share/icons/hicolor/128x128/apps/*.png" >/dev/null 2>&1 || true
)

EXTRACTED_ICON=""
for cand in \
  "$TMP_EXTRACT/squashfs-root/usr/share/icons/hicolor/256x256/apps/"*.png \
  "$TMP_EXTRACT/squashfs-root/usr/share/icons/hicolor/128x128/apps/"*.png \
  "$TMP_EXTRACT/squashfs-root/"*.png \
  "$TMP_EXTRACT/squashfs-root/.DirIcon"; do
  if [ -f "$cand" ]; then
    EXTRACTED_ICON="$cand"
    break
  fi
done

if [ -n "$EXTRACTED_ICON" ]; then
  cp -f "$EXTRACTED_ICON" "$ICON_PATH"
fi

# 3. Crear entrada de menú XFCE (~/.local/share/applications/solarhaze.desktop)
echo "[3/4] Creando lanzador en el menú de aplicaciones (Multimedia)..."
DESKTOP_FILE="$APP_DESKTOP_DIR/solarhaze.desktop"
cat > "$DESKTOP_FILE" <<EOF
[Desktop Entry]
Type=Application
Name=SolarHaze
GenericName=Reproductor Musical
Comment=Reproductor musical híbrido nativo Liquid Gel en Rust
Exec="$TARGET_APPIMAGE" %U
Icon=${ICON_PATH}
Terminal=false
Categories=AudioVideo;Audio;Player;
StartupWMClass=solarhaze
EOF
chmod +x "$DESKTOP_FILE"

# 4. Crear acceso directo en el Escritorio (detecta Escritorio o Desktop vía xdg-user-dir)
DESKTOP_DIR=""
if command -v xdg-user-dir >/dev/null 2>&1; then
  DESKTOP_DIR="$(xdg-user-dir DESKTOP 2>/dev/null || true)"
fi
if [ -z "$DESKTOP_DIR" ] || [ ! -d "$DESKTOP_DIR" ]; then
  for d in "$HOME/Escritorio" "$HOME/Desktop"; do
    if [ -d "$d" ]; then
      DESKTOP_DIR="$d"
      break
    fi
  done
fi

if [ -n "$DESKTOP_DIR" ] && [ -d "$DESKTOP_DIR" ]; then
  echo "[4/4] Creando acceso directo en $DESKTOP_DIR/SolarHaze.desktop..."
  cp -f "$DESKTOP_FILE" "$DESKTOP_DIR/SolarHaze.desktop"
  chmod +x "$DESKTOP_DIR/SolarHaze.desktop"
  # Marcar como confiable en XFCE / GIO si gio está presente
  if command -v gio >/dev/null 2>&1; then
    gio set "$DESKTOP_DIR/SolarHaze.desktop" metadata::trusted true >/dev/null 2>&1 || true
  fi
else
  echo "[4/4] Acceso creado en el menú de aplicaciones (carpeta Escritorio no detectada)."
fi

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DESKTOP_DIR" >/dev/null 2>&1 || true
fi

# Verificar soporte FUSE2 para AppImage en Linux Mint 21/22
if ! ldconfig -p 2>/dev/null | grep -q "libfuse\.so\.2"; then
  echo ""
  echo "Aviso: libfuse2 no parece estar instalado. Si el AppImage no abre, ejecuta:"
  echo "  sudo apt update && sudo apt install -y libfuse2"
fi

# Verificar codecs GStreamer para reproducción fluida en WebKitGTK (Opus/WebM + AAC/MP4)
if command -v dpkg >/dev/null 2>&1; then
  MISSING_GST=""
  for pkg in gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-libav; do
    if ! dpkg -s "$pkg" >/dev/null 2>&1; then
      MISSING_GST="$MISSING_GST $pkg"
    fi
  done
  if [ -n "$MISSING_GST" ]; then
    echo ""
    echo "Recomendación de audio: instala estos codecs GStreamer para máxima compatibilidad:"
    echo "  sudo apt update && sudo apt install -y$MISSING_GST ffmpeg"
  fi
fi

echo ""
echo "¡Listo! SolarHaze quedó instalado en $TARGET_APPIMAGE"
echo "Búscalo en el menú Multimedia o haz doble clic en SolarHaze en tu Escritorio."
echo "Las actualizaciones futuras se instalarán en 1 clic desde dentro del programa."
