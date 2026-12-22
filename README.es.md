<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Logo de SolarHaze" width="96" height="96" />

# SolarHaze

**Reproductor musical nativo, rápido y liviano construido en Rust (Tauri v2) + React 19 con estética Liquid Gel.**  
Tu biblioteca local, streaming instantáneo, letras sincronizadas con traducción y Romaji, Discord Rich Presence estilo Spotify y reproductor web móvil por LAN — para **Windows** y **Linux**.

<p>
  <a href="https://github.com/Mau-Mountain/SolarHaze/releases/latest">
    <img src="https://img.shields.io/github/v/release/Mau-Mountain/SolarHaze?style=for-the-badge&color=0ea5e9&label=Versi%C3%B3n" alt="Última versión" />
  </a>
  <a href="https://github.com/Mau-Mountain/SolarHaze/releases">
    <img src="https://img.shields.io/github/downloads/Mau-Mountain/SolarHaze/total?style=for-the-badge&color=10b981&label=Descargas" alt="Descargas totales" />
  </a>
  <img src="https://img.shields.io/badge/Plataformas-Windows%20%7C%20Linux-6366f1?style=for-the-badge" alt="Windows y Linux" />
  <img src="https://img.shields.io/badge/Motor-Rust%20%2B%20Tauri%20v2-f97316?style=for-the-badge" alt="Rust y Tauri v2" />
  <a href="LICENSE">
    <img src="https://img.shields.io/github/license/Mau-Mountain/SolarHaze?style=for-the-badge&color=64748b&label=Licencia" alt="Licencia MIT" />
  </a>
</p>

<p>
  <strong>
    <a href="https://github.com/Mau-Mountain/SolarHaze/releases/latest">Descargar última versión (Windows y Linux)</a>
  </strong>
  &nbsp;·&nbsp;
  <a href="#instalaci%C3%B3n-r%C3%A1pida">Cómo instalar</a>
  &nbsp;·&nbsp;
  <a href="#lo-que-puedes-hacer">Capturas</a>
  &nbsp;·&nbsp;
  <a href="README.md">Read in English</a>
</p>

<br />

<img src="docs/screenshots/hero-showcase.png" alt="SolarHaze en escritorio con estética Liquid Gel y reproductor web móvil en LAN" width="100%" />

</div>

---

## ¿Por qué probar SolarHaze?

La mayoría de los reproductores modernos usan Electron (empaquetando un navegador completo), consumen cientos de megabytes de RAM incluso en reposo, te obligan a crear cuentas y dependen de extensiones externas para traducir letras, conectar Discord o controlar la música desde el celular.

**SolarHaze** está pensado de otra manera:

- **Motor nativo en Rust, sin peso de Electron**: Tokio + Axum + SQLite WAL. El núcleo en Rust consume **~42 MB de RAM** en reposo, ocupa **~15.7 MB portable en Windows (`.exe`)** y **~6.8 MB en Linux (`.deb`)**, y abre al instante.
- **Sin cuentas ni telemetría**: Todos tus favoritos, carpetas, historial y preferencias viven en tu equipo (`solarhaze.db`). Pega cualquier playlist pública de Spotify o añade tus carpetas locales con total libertad.
- **Reproducción instantánea**: Las pistas locales y descargas offline cargan en **0 ms**; el streaming online resuelve directamente en Rust en **~90–180 ms** con pre-calentamiento al pasar el cursor y caché SQLite.
- **Control y audio en tu celular sin instalar ninguna app**: Escanea el QR en tu red Wi-Fi (`solarhaze.local`) para escuchar tu música desde el navegador del teléfono o controlar el PC en vivo.
- **Windows y Linux sincronizados**: Misma experiencia en Windows 10/11 (con controles nativos en la miniatura de la barra de tareas) y Linux Mint XFCE / Ubuntu / Debian, con **auto-actualización en 1 clic** desde dentro del programa.

---

## Comparativa honesta

| Característica | SolarHaze (Rust + Tauri v2) | Reproductores Electron típicos |
| :--- | :--- | :--- |
| **Peso del programa** | `~15.7 MB` Windows `.exe` / `~6.8 MB` Linux `.deb` | `120 – 220 MB` |
| **Cuentas / Rastreo** | Ninguno — 100% local en SQLite | Cuenta obligatoria / telemetría |
| **Híbrido Local + Online** | Carpetas locales (`FLAC/MP3/M4A/Opus/OGG/WAV`) + streaming | Normalmente solo uno u otro |
| **Letras sincronizadas + Traducción** | Integrado (LRCLIB + traducción automática en 7 idiomas + Romaji japonés) | Plan de pago o plugin externo |
| **Idioma de la interfaz** | **Español e Inglés** automáticos según tu dispositivo (escritorio + móvil) | Variable |
| **Móvil por Wi-Fi (LAN)** | Web app integrada (`solarhaze.local` + QR), sin app extra | App móvil separada + nube |
| **Discord Rich Presence** | IPC nativo en Rust (Windows + Linux nativo / Flatpak / Snap) | Programa externo o extensión |
| **Actualizaciones** | 1 clic integrado en Windows `.exe` y Linux `.AppImage` (sin `sudo`) | Descarga manual de instalador completo |

---

## Lo que puedes hacer

### Letras sincronizadas con traducción en vivo y Romaji japonés
Consulta letras sincronizadas en **LRCLIB** (mostrando siempre la fuente exacta) y tradúcelas al idioma que elijas desde Ajustes. Si escuchas música en japonés, genera automáticamente el **Romaji** línea por línea en tiempo real.

<div align="center">
  <img src="docs/screenshots/lyrics-romaji-translation.png" alt="Letras sincronizadas a pantalla completa con Romaji y traducción al español" width="96%" />
</div>

<br />

### Escucha en tu teléfono o controla tu PC sin instalar ninguna app
Activa el servidor local desde la barra inferior y escanea el código QR desde tu celular en el mismo Wi-Fi. Puedes alternar al instante entre **escuchar el audio en tu teléfono** o **controlar la reproducción en tu PC**, con colores dinámicos adaptados a la carátula, letras, búsqueda, favoritos y descargas.

<div align="center">
  <img src="docs/screenshots/mobile-lan-player.png" alt="Reproductor web móvil de SolarHaze en red local" width="320" />
</div>

<br />

### Discord Rich Presence nativo estilo Spotify
Implementado desde cero en Rust sobre Named Pipes en Windows y sockets Unix en Linux (compatible con Discord nativo, **Flatpak**, Vesktop y **Snap**). Muestra `Escuchando SolarHaze`, barra de progreso en vivo, carátula HD (incluso para canciones locales) y vista previa en vivo en Ajustes.

<div align="center">
  <img src="docs/screenshots/discord-rpc-settings.png" alt="Ajustes de Discord Rich Presence con vista previa en vivo" width="96%" />
</div>

<br />

### Más detalles pensados para el día a día
- **Bilingüe automático (Español e Inglés)**: Detecta el idioma de tu sistema al abrirse (en escritorio y en el cliente web móvil) y permite cambiarlo al instante en **Ajustes**, adaptando también la traducción de letras automáticamente.
- **Estética Liquid Gel + Modo Ligero**: El fondo se adapta automáticamente a los colores de la carátula; si usas un portátil modesto, activa **Modo Ligero** en un clic para ahorrar GPU.
- **Descargas Offline completas**: Guarda canciones online en tu disco con carátula, etiquetas y letras incrustadas directamente en el archivo para reproducirlas en 0 ms sin internet.
- **Tus propias playlists de Spotify**: Pega cualquier playlist pública (como tu *Descubrimiento Semanal*) en **Descubrimiento** o **Ajustes**, guardada únicamente en tu equipo.
- **Perfiles de artista completos**: Banner, biografía de Wikipedia y hasta 30 canciones populares combinando catálogo online y tu biblioteca local.
- **Controles nativos en barra de tareas (Windows 10/11)**: Favorito, Anterior, Reproducir/Pausar y Siguiente al pasar el ratón por la ventana en la barra de tareas, más soporte para teclas multimedia.
- **Instancia única nativa**: Abrir SolarHaze de nuevo enfoca tu ventana abierta en lugar de abrir ventanas duplicadas.

---

## Instalación rápida

Descarga los binarios desde **[GitHub Releases](https://github.com/Mau-Mountain/SolarHaze/releases/latest)**:

### Windows 10 / 11 (Portable, sin instalador)
1. Descarga **`SolarHaze-windows-x64.exe`**.
2. Ábrelo directamente (funciona sin instalar nada).
3. Cuando salga una versión nueva, aparecerá el botón **`Actualizar vX.Y.Z`** arriba a la derecha para actualizarse en 1 clic.

### Linux Mint XFCE / Ubuntu / Debian (Recomendado: AppImage con auto-actualización sin `sudo`)
Descarga **`SolarHaze-linux-x64.AppImage`** y **`Instalar-SolarHaze-Linux.sh`** en la misma carpeta y ejecuta:

```bash
chmod +x Instalar-SolarHaze-Linux.sh
./Instalar-SolarHaze-Linux.sh
```

Instala SolarHaze en `~/.local/bin/SolarHaze.AppImage` y crea los accesos directos en el **Menú de Aplicaciones (Multimedia)** y en tu **Escritorio**. Las futuras actualizaciones se aplican automáticamente en 1 clic sin pedir contraseña.

> Si tu sistema no trae FUSE2 (`libfuse.so.2`), instálalo con `sudo apt update && sudo apt install -y libfuse2`.

### Linux Mint / Ubuntu / Debian (Paquete nativo `.deb`)
Descarga **`SolarHaze-linux-x64.deb`** y haz doble clic para abrir el instalador gráfico de Linux Mint, o ejecuta:

```bash
sudo apt install ./SolarHaze-linux-x64.deb
```

---

## Transparencia (lo que conviene saber)

- **Binario de Windows sin firma comercial**: Como proyecto open-source independiente sin certificado comercial de pago, Windows SmartScreen puede mostrar el aviso estándar de aplicación desconocida la primera vez (*Más información → Ejecutar de todas formas*). Siempre incluimos hashes SHA-256 en cada Release y todo el código es abierto para auditar o compilar desde cero.
- **Respaldo opcional con `yt-dlp`**: SolarHaze resuelve la mayoría de streams nativamente en Rust (~90–180 ms); si tienes `yt-dlp` en tu `PATH`, lo usa automáticamente como respaldo si una pista lo necesita.
- **Código abierto bajo [Licencia MIT](LICENSE)**: Sin servidores ocultos ni recopilación de datos.

---

## Compilar desde el código fuente

Requiere **Node.js 20+** y **Rust (stable)**. En Linux (Ubuntu/Mint), instala antes las librerías de Tauri v2 (`libwebkit2gtk-4.1-dev libgtk-3-dev libasound2-dev libayatana-appindicator3-dev librsvg2-dev patchelf`).

```bash
git clone https://github.com/Mau-Mountain/SolarHaze.git
cd SolarHaze
npm install
npm run build
cargo build --release --manifest-path src-tauri/Cargo.toml
```

---

<div align="center">

Si te gusta el software nativo rápido y limpio, una **estrella (Star)** en GitHub ayuda muchísimo a que más personas de Windows y Linux lo descubran.

</div>
