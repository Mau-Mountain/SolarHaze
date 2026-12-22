# SolarHaze

Reproductor musical híbrido nativo construido en **Rust (Tauri v2) + React 19** con estética **Liquid Gel**.

Combina tu biblioteca musical local, streaming instantáneo desde YouTube Music, playlists públicas de Spotify configurables, letras sincronizadas con traducción y romaji, **Discord Rich Presence** nativo y control remoto desde el teléfono en tu red Wi-Fi (LAN) — disponible para **Windows** y **Linux (Mint XFCE / Ubuntu / Debian)**.

---

## Características principales

- **Motor nativo en Rust**: proxy HTTP local (Axum), base de datos SQLite WAL y resolución ultrarrápida de audio.
- **Biblioteca local + Online + Descargas Offline**: añade tus carpetas locales o descarga temas con metadatos, carátula y letras incrustadas.
- **Playlists de Spotify configurables**: pega el enlace de tu *Descubrimiento Semanal* o cualquier playlist pública desde **Descubrimiento** o **Ajustes** (se guarda localmente solo en tu equipo).
- **Letras sincronizadas + Traducción**: consulta LRCLIB en tiempo real y traduce a tu idioma preferido (con soporte de romaji).
- **Discord Rich Presence nativo**: presencia estilo Spotify con barra de progreso en vivo, carátula HD (incluso para canciones locales), compatible con Windows y Linux (nativo, Flatpak y Snap).
- **SolarHaze Móvil (LAN)**: escucha y controla la reproducción desde el navegador de tu teléfono sin instalar ninguna app adicional, con mDNS (`solarhaze.local`) y HTTPS local opcional.
- **Actualizaciones automáticas integradas**: tanto en Windows como en Linux Mint XFCE, SolarHaze avisa arriba a la derecha cuando hay una nueva versión en GitHub Releases y se actualiza en un clic.

---

## Instalación rápida

Descarga los archivos desde la sección **[Releases](https://github.com/Mau-Mountain/SolarHaze/releases/latest)**:

### Windows (Portable)
1. Descarga **`SolarHaze-windows-x64.exe`**.
2. Ábrelo directamente (no requiere instalador).
3. Cuando publiquemos una actualización, aparecerá el botón **`Actualizar vX.Y.Z`** arriba a la derecha.

### Linux Mint XFCE / Ubuntu (Recomendado: AppImage con auto-actualización sin `sudo`)
1. Descarga **`SolarHaze-linux-x64.AppImage`** y **`Instalar-SolarHaze-Linux.sh`** en la misma carpeta.
2. Abre una terminal en esa carpeta y ejecuta:
   ```bash
   chmod +x Instalar-SolarHaze-Linux.sh
   ./Instalar-SolarHaze-Linux.sh
   ```
3. Esto instala SolarHaze en `~/.local/bin/SolarHaze.AppImage`, crea el acceso directo en el menú de aplicaciones de **XFCE (Multimedia)** y en tu **Escritorio**.
4. Cada vez que haya una nueva versión, el botón **`Actualizar vX.Y.Z`** actualizará el AppImage automáticamente sin pedir contraseña.

### Linux Mint / Ubuntu / Debian (Alternativa `.deb`)
1. Descarga **`SolarHaze-linux-x64.deb`**.
2. Haz doble clic para instalarlo con el instalador gráfico de Linux Mint (o ejecuta `sudo apt install ./SolarHaze-linux-x64.deb`).

> **Nota para Linux Mint XFCE**: si al abrir el AppImage aparece un aviso sobre FUSE, instala `libfuse2` con `sudo apt install libfuse2` (o usa el paquete `.deb`).

---

## Desarrollo local

```bash
npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

Para generar una nueva release automática (Windows + Linux AppImage + Linux `.deb`):
```bash
git tag v1.2.0
git push origin v1.2.0
```
