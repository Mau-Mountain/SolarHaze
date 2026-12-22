/// Interfaz Web Móvil de SolarHaze (Liquid Gel adaptativo, calce exacto 100dvh sin scroll en Player, 100% SVG, CERO emojis).
pub const MOBILE_CLIENT_HTML: &str = r##"<!doctype html>
<html lang="es">
<head>
  <meta charset="UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0, maximum-scale=1.0, user-scalable=no, viewport-fit=cover" />
  <meta name="theme-color" content="#091b2c" />
  <meta name="apple-mobile-web-app-capable" content="yes" />
  <meta name="mobile-web-app-capable" content="yes" />
  <meta name="apple-mobile-web-app-status-bar-style" content="black-translucent" />
  <meta name="apple-mobile-web-app-title" content="SolarHaze" />
  <link rel="manifest" href="/manifest.webmanifest" />
  <link rel="apple-touch-icon" href="/api/icon.png" />
  <title>SolarHaze Móvil</title>
  <style>
    :root {
      --c1: 56, 189, 248;
      --c2: 244, 114, 182;
      --c3: 74, 222, 128;
      --accent: #7dd3fc;
      --coral1: #ff9a5c;
      --coral2: #ff477e;
      --gold: #fde047;
    }
    * { box-sizing: border-box; -webkit-tap-highlight-color: transparent; user-select: none; }
    input { user-select: text; }
    html, body {
      margin: 0;
      padding: 0;
      width: 100%;
      height: 100dvh;
      overflow: hidden;
      overscroll-behavior: none;
      background: #091b2c;
      color: #f8fcff;
      font-family: -apple-system, BlinkMacSystemFont, "SF Pro Display", "Segoe UI", sans-serif;
      -webkit-font-smoothing: antialiased;
    }
    /* Doble capa para transición cruzada suave (700 ms) de colores según la portada activa */
    .bg-layer {
      position: fixed;
      inset: 0;
      z-index: 0;
      pointer-events: none;
      transition: opacity 0.7s ease;
      will-change: opacity;
    }
    .shell {
      position: relative;
      z-index: 1;
      height: 100dvh;
      width: 100%;
      max-width: 480px;
      margin: 0 auto;
      display: flex;
      flex-direction: column;
      padding: max(12px, env(safe-area-inset-top)) 16px max(12px, env(safe-area-inset-bottom));
      gap: 10px;
      overflow: hidden;
    }
    /* Cápsula superior de cambio automático: En teléfono <-> Controlar PC */
    .mode-switch {
      display: grid;
      grid-template-columns: 1fr 1fr;
      padding: 4px;
      border-radius: 999px;
      background: linear-gradient(160deg, rgba(255,255,255,0.22), rgba(255,255,255,0.08));
      border: 1.5px solid rgba(255,255,255,0.44);
      backdrop-filter: blur(22px) saturate(190%);
      -webkit-backdrop-filter: blur(22px) saturate(190%);
      box-shadow: inset 0 1.5px 0 rgba(255,255,255,0.7), 0 10px 28px rgba(0,20,50,0.34);
      flex-shrink: 0;
    }
    .mode-btn {
      height: 36px;
      border: none;
      border-radius: 999px;
      background: transparent;
      color: rgba(255,255,255,0.84);
      font-size: 12.5px;
      font-weight: 700;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 7px;
      cursor: pointer;
      transition: all 0.22s ease;
    }
    .mode-btn.active {
      background: linear-gradient(180deg, rgba(255,255,255,0.95), rgba(186,230,253,0.86));
      color: #0b2447;
      font-weight: 800;
      box-shadow: inset 0 1.5px 0 #ffffff, 0 4px 14px rgba(56,189,248,0.4);
    }
    .views {
      flex: 1;
      min-height: 0;
      position: relative;
      display: flex;
      flex-direction: column;
      overflow: hidden;
    }
    .view {
      display: none;
      flex: 1;
      min-height: 0;
      flex-direction: column;
    }
    .view.active { display: flex; }

    /* PLAYER VIEW: calce exacto en pantalla sin scroll */
    #view-player {
      justify-content: space-between;
      align-items: center;
      padding: 4px 2px;
      gap: clamp(6px, 1.3dvh, 14px);
      overflow: hidden;
    }
    .cover-stage {
      width: min(72vw, 34dvh, 286px);
      height: min(72vw, 34dvh, 286px);
      border-radius: 26px;
      overflow: hidden;
      flex-shrink: 0;
      border: 1.5px solid rgba(255,255,255,0.52);
      box-shadow: 0 22px 46px rgba(0,12,34,0.48), inset 0 1px 0 rgba(255,255,255,0.65);
      background: radial-gradient(circle at 42% 36%, rgba(255,255,255,0.28), rgba(var(--c1),0.36) 52%, #0d1d36 100%);
      display: flex;
      align-items: center;
      justify-content: center;
      position: relative;
    }
    .cover-stage img {
      width: 100%;
      height: 100%;
      object-fit: cover;
      display: block;
    }
    .cover-fallback { width: 56px; height: 56px; opacity: 0.65; }

    .track-header {
      width: 100%;
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 0 2px;
    }
    .track-meta { min-width: 0; flex: 1; }
    .track-title {
      margin: 0;
      font-size: clamp(16.5px, 2.3dvh, 20px);
      font-weight: 800;
      color: #ffffff;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      line-height: 1.25;
    }
    .track-artist {
      margin: 2px 0 0;
      font-size: 13px;
      font-weight: 700;
      color: var(--accent);
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .status-chip {
      margin-top: 3px;
      display: inline-flex;
      align-items: center;
      gap: 6px;
      font-size: 10.5px;
      font-weight: 700;
      color: rgba(255,255,255,0.72);
    }
    .dot-live {
      width: 6px;
      height: 6px;
      border-radius: 50%;
      background: #4ade80;
      box-shadow: 0 0 8px #4ade80;
    }
    .dot-live.reconnecting {
      background: #fbbf24;
      box-shadow: 0 0 8px #fbbf24;
    }
    .track-actions {
      display: flex;
      align-items: center;
      gap: 6px;
      flex-shrink: 0;
    }
    .icon-circle {
      width: 38px;
      height: 38px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.34);
      background: rgba(255,255,255,0.12);
      color: #ffffff;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      flex-shrink: 0;
      transition: transform 0.16s ease, background 0.18s ease, border-color 0.18s ease;
    }
    .icon-circle:active { transform: scale(0.9); }
    .icon-circle.liked {
      border-color: rgba(255,94,126,0.75);
      background: rgba(255,94,126,0.22);
      color: #ff5e7e;
    }
    .icon-circle.done {
      border-color: rgba(74,222,128,0.72);
      background: rgba(74,222,128,0.2);
      color: #4ade80;
    }

    /* Barra de progreso líquida VISIBLE (relleno degradado dinámico + pulgar blanco brillante) */
    .scrub-block { width: 100%; padding: 0 4px; }
    .scrub-range {
      -webkit-appearance: none;
      appearance: none;
      display: block;
      width: 100%;
      height: 7px;
      border-radius: 999px;
      background: rgba(255,255,255,0.24);
      outline: none;
      cursor: pointer;
      margin: 6px 0;
      box-shadow: inset 0 1px 2px rgba(0,0,0,0.28);
    }
    .scrub-range::-webkit-slider-runnable-track {
      height: 7px;
      border-radius: 999px;
      background: transparent;
    }
    .scrub-range::-webkit-slider-thumb {
      -webkit-appearance: none;
      appearance: none;
      width: 16px;
      height: 16px;
      margin-top: -4.5px;
      border-radius: 50%;
      background: #ffffff;
      box-shadow: 0 2px 8px rgba(0,0,0,0.45), 0 0 12px rgba(var(--c1), 0.9);
      border: 1.5px solid rgba(255,255,255,0.9);
    }
    .scrub-range::-moz-range-track {
      height: 7px;
      border-radius: 999px;
      background: transparent;
    }
    .scrub-range::-moz-range-thumb {
      width: 16px;
      height: 16px;
      border-radius: 50%;
      background: #ffffff;
      border: none;
      box-shadow: 0 2px 8px rgba(0,0,0,0.45), 0 0 12px rgba(var(--c1), 0.9);
    }
    .time-row {
      display: flex;
      justify-content: space-between;
      font-size: 11px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      color: rgba(255,255,255,0.78);
      margin-top: 2px;
    }

    /* Controles de transporte */
    .transport {
      width: 100%;
      display: flex;
      align-items: center;
      justify-content: space-between;
      padding: 0 6px;
    }
    .ctrl-btn {
      width: 44px;
      height: 44px;
      border-radius: 999px;
      border: none;
      background: transparent;
      color: rgba(255,255,255,0.88);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      transition: transform 0.15s ease, color 0.18s ease;
    }
    .ctrl-btn:active { transform: scale(0.88); }
    .ctrl-btn.active { color: #7dd3fc; }
    .play-orb {
      width: 62px;
      height: 62px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.76);
      background: linear-gradient(180deg, var(--coral1), var(--coral2));
      color: #ffffff;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      box-shadow: inset 0 2px 2px rgba(255,255,255,0.78), 0 12px 28px rgba(255,71,126,0.52);
      cursor: pointer;
      transition: transform 0.16s ease;
    }
    .play-orb:active { transform: scale(0.92); }
    .spinner {
      width: 20px;
      height: 20px;
      border-radius: 50%;
      border: 2.5px solid rgba(255,255,255,0.35);
      border-top-color: #ffffff;
      animation: spin 0.75s linear infinite;
    }
    .spinner-sm {
      width: 15px;
      height: 15px;
      border-radius: 50%;
      border: 2px solid rgba(255,255,255,0.35);
      border-top-color: #ffffff;
      animation: spin 0.75s linear infinite;
    }
    @keyframes spin { to { transform: rotate(360deg); } }

    .vol-row {
      width: 100%;
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 6px 12px;
      border-radius: 16px;
      background: rgba(255,255,255,0.09);
      border: 1px solid rgba(255,255,255,0.2);
    }
    .vol-row.hidden { display: none; }

    /* Vistas con scroll (Buscar, Letras, Biblio) */
    .scroll-panel {
      flex: 1;
      min-height: 0;
      overflow-y: auto;
      display: flex;
      flex-direction: column;
      gap: 10px;
      padding-right: 2px;
    }
    .glass-card {
      border-radius: 20px;
      background: linear-gradient(160deg, rgba(255,255,255,0.18), rgba(15,35,68,0.36));
      border: 1.5px solid rgba(255,255,255,0.34);
      backdrop-filter: blur(20px) saturate(185%);
      -webkit-backdrop-filter: blur(20px) saturate(185%);
      padding: 12px;
    }
    .search-box {
      display: flex;
      align-items: center;
      gap: 9px;
      height: 42px;
      padding: 0 14px;
      border-radius: 999px;
      background: rgba(255,255,255,0.15);
      border: 1.5px solid rgba(255,255,255,0.42);
      flex-shrink: 0;
    }
    .search-box input {
      flex: 1;
      background: transparent;
      border: none;
      color: #ffffff;
      font-size: 14px;
      font-weight: 500;
      outline: none;
    }
    .search-box input::placeholder { color: rgba(255,255,255,0.68); }

    .chips {
      display: flex;
      gap: 6px;
      overflow-x: auto;
      flex-shrink: 0;
      padding-bottom: 2px;
    }
    .chip {
      padding: 6px 13px;
      border-radius: 999px;
      border: 1px solid rgba(255,255,255,0.32);
      background: rgba(255,255,255,0.12);
      color: rgba(255,255,255,0.88);
      font-size: 12px;
      font-weight: 700;
      white-space: nowrap;
      cursor: pointer;
    }
    .chip.active {
      background: linear-gradient(180deg, rgba(255,255,255,0.95), rgba(186,230,253,0.86));
      color: #0b2447;
      border-color: #ffffff;
    }

    .track-item {
      display: flex;
      align-items: center;
      gap: 10px;
      padding: 8px 10px;
      border-radius: 14px;
      background: rgba(255,255,255,0.08);
      border: 1px solid rgba(255,255,255,0.16);
      cursor: pointer;
    }
    .track-item.current {
      background: linear-gradient(90deg, rgba(var(--c1), 0.34), rgba(var(--c2), 0.24));
      border-color: rgba(255,255,255,0.52);
    }
    .track-thumb {
      width: 42px;
      height: 42px;
      border-radius: 10px;
      overflow: hidden;
      flex-shrink: 0;
      background: rgba(255,255,255,0.14);
      display: flex;
      align-items: center;
      justify-content: center;
      border: 1px solid rgba(255,255,255,0.24);
    }
    .track-thumb img { width: 100%; height: 100%; object-fit: cover; }
    .ti-meta { min-width: 0; flex: 1; }
    .ti-title { font-size: 13px; font-weight: 700; color: #fff; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .ti-sub { font-size: 11.5px; color: rgba(255,255,255,0.68); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; margin-top: 1px; }

    /* Letras */
    .lyric-line {
      padding: 8px 10px;
      border-radius: 12px;
      transition: all 0.22s ease;
      cursor: pointer;
    }
    .lyric-line.active {
      background: rgba(255,255,255,0.14);
      border: 1px solid rgba(253,224,71,0.48);
    }
    .ll-orig { font-size: 15px; font-weight: 700; color: rgba(255,255,255,0.58); line-height: 1.35; }
    .lyric-line.active .ll-orig { font-size: 18px; color: #ffffff; }
    .ll-rm { font-size: 11.5px; font-style: italic; color: rgba(186,230,253,0.75); margin-top: 2px; }
    .ll-tr { font-size: 13px; font-weight: 700; color: rgba(253,224,71,0.76); margin-top: 2px; }
    .lyric-line.active .ll-tr { color: var(--gold); font-size: 14.5px; }

    /* Cápsula inferior de 4 pestañas */
    .bottom-nav {
      display: grid;
      grid-template-columns: repeat(4, 1fr);
      padding: 5px;
      border-radius: 999px;
      background: linear-gradient(160deg, rgba(255,255,255,0.24), rgba(255,255,255,0.09));
      border: 1.5px solid rgba(255,255,255,0.48);
      backdrop-filter: blur(22px) saturate(200%);
      -webkit-backdrop-filter: blur(22px) saturate(200%);
      box-shadow: inset 0 1.5px 0 rgba(255,255,255,0.78), 0 14px 32px rgba(0,20,50,0.4);
      flex-shrink: 0;
    }
    .nav-tab {
      border: none;
      border-radius: 999px;
      background: transparent;
      color: rgba(255,255,255,0.82);
      padding: 6px 4px;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 2px;
      font-size: 10.5px;
      font-weight: 700;
      cursor: pointer;
      transition: all 0.2s ease;
    }
    .nav-tab.active {
      background: linear-gradient(180deg, rgba(255,255,255,0.96), rgba(186,230,253,0.86));
      color: #0b2447;
      font-weight: 800;
      box-shadow: inset 0 1px 0 #fff, 0 4px 12px rgba(56,189,248,0.42);
    }
    .sec-title {
      font-size: 10.5px;
      font-weight: 800;
      letter-spacing: 0.1em;
      text-transform: uppercase;
      color: #7dd3fc;
      margin: 4px 2px;
    }
    .toast {
      position: fixed;
      top: max(62px, calc(env(safe-area-inset-top) + 52px));
      left: 50%;
      transform: translateX(-50%);
      z-index: 60;
      padding: 7px 14px;
      border-radius: 999px;
      background: rgba(9,27,44,0.9);
      border: 1px solid rgba(255,255,255,0.42);
      color: #ffffff;
      font-size: 12px;
      font-weight: 700;
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.22s ease;
      white-space: nowrap;
    }
    .toast.show { opacity: 1; }
  </style>
</head>
<body>
  <div class="bg-layer" id="bgLayer0" style="opacity:1;"></div>
  <div class="bg-layer" id="bgLayer1" style="opacity:0;"></div>
  <div class="toast" id="toast"></div>
  <audio id="phoneAudio" playsinline preload="auto"></audio>

  <div class="shell">
    <!-- Modo automático: En teléfono <-> Controlar PC -->
    <div class="mode-switch">
      <button type="button" class="mode-btn active" id="btnModePhone">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3 18v-6a9 9 0 0 1 18 0v6"/><path d="M21 19a2 2 0 0 1-2 2h-1a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2h3zM3 19a2 2 0 0 0 2 2h1a2 2 0 0 0 2-2v-3a2 2 0 0 0-2-2H3z"/></svg>
        <span id="lblModePhone">On Phone</span>
      </button>
      <button type="button" class="mode-btn" id="btnModePc">
        <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="3" width="20" height="14" rx="2"/><path d="M8 21h8M12 17v4"/></svg>
        <span id="lblModePc">Control PC</span>
      </button>
    </div>

    <div class="views">
      <!-- 1. PLAYER (Calce exacto sin scroll) -->
      <section class="view active" id="view-player">
        <div class="cover-stage" id="coverStage">
          <svg class="cover-fallback" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.6"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>
        </div>

        <div class="track-header">
          <div class="track-meta">
            <h1 class="track-title" id="trackTitle">Sin reproducción activa</h1>
            <p class="track-artist" id="trackArtist">Elige una canción en Buscar o Biblio</p>
            <div class="status-chip">
              <span class="dot-live" id="statusDot"></span>
              <span id="statusLabel">Conectado · SolarHaze LAN</span>
            </div>
          </div>
          <div class="track-actions">
            <button type="button" class="icon-circle" id="btnQuickLyrics" aria-label="Ver letras" title="Ver letras y traducción">
              <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M4 12h11M4 17h14"/></svg>
            </button>
            <button type="button" class="icon-circle" id="btnDownloadPhone" aria-label="Descargar canción" title="Descargar en este teléfono">
              <svg id="dlSvg" width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4.5v10.5m0 0l-4-4m4 4l4-4M5.5 19.5h13"/></svg>
            </button>
            <button type="button" class="icon-circle" id="btnHeart" aria-label="Favorito" title="Favorito">
              <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path id="heartPath" d="M12 20.4s-7.4-4.7-7.4-10.1a4.2 4.2 0 0 1 7.4-2.6 4.2 4.2 0 0 1 7.4 2.6c0 5.4-7.4 10.1-7.4 10.1z"/></svg>
            </button>
          </div>
        </div>

        <div class="scrub-block">
          <input type="range" class="scrub-range" id="scrubber" min="0" max="100" value="0" step="0.5" />
          <div class="time-row">
            <span id="timeCur">0:00</span>
            <span id="timeDur">0:00</span>
          </div>
        </div>

        <div class="transport">
          <button type="button" class="ctrl-btn" id="btnShuffle" aria-label="Aleatorio">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.5h3.6c1.2 0 2.2.6 2.9 1.6l3.4 5.8c.7 1 1.8 1.6 3 1.6H20m0 0l-2.6-2.6M20 16.5l-2.6 2.6M20 7.5h-3.4c-1.2 0-2.2.6-2.9 1.6l-3.4 5.8c-.7 1-1.8 1.6-3 1.6H3.5M20 7.5l-2.6-2.6M20 7.5l-2.6 2.6"/></svg>
          </button>
          <button type="button" class="ctrl-btn" id="btnPrev" aria-label="Anterior">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor"><rect x="5" y="5.5" width="2.4" height="13" rx="1.2"/><path d="M18.2 6.5c0-.98-1.08-1.58-1.92-1.07l-7.2 4.42c-.78.48-.78 1.62 0 2.1l7.2 4.42c.84.51 1.92-.09 1.92-1.07V6.5z"/></svg>
          </button>
          <button type="button" class="play-orb" id="btnPlay" aria-label="Reproducir o pausar">
            <svg id="playSvg" width="26" height="26" viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.6c0-1.08 1.18-1.74 2.1-1.18l9.1 5.48c.9.54.9 1.86 0 2.4l-9.1 5.48c-.92.56-2.1-.1-2.1-1.18V5.6z"/></svg>
          </button>
          <button type="button" class="ctrl-btn" id="btnNext" aria-label="Siguiente">
            <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor"><rect x="16.6" y="5.5" width="2.4" height="13" rx="1.2"/><path d="M5.8 6.5c0-.98 1.08-1.58 1.92-1.07l7.2 4.42c.78.48.78 1.62 0 2.1l-7.2 4.42c-.84.51-1.92-.09-1.92-1.07V6.5z"/></svg>
          </button>
          <button type="button" class="ctrl-btn" id="btnRepeat" aria-label="Repetir">
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 4.5l3 3-3 3M4 11V9.5A2 2 0 0 1 6 7.5h14M7 19.5l-3-3 3-3M20 13v1.5a2 2 0 0 1-2 2H4"/></svg>
          </button>
        </div>

        <div class="vol-row hidden" id="pcVolRow">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="currentColor"><path d="M4.5 9.5h3.8l4.7-4v13l-4.7-4H4.5a1 1 0 0 1-1-1v-3a1 1 0 0 1 1-1z"/></svg>
          <input type="range" class="scrub-range" id="pcVolRange" min="0" max="100" value="50" />
          <span id="pcVolPct" style="font-size:11px;font-family:monospace;width:32px;text-align:right;">50%</span>
        </div>
      </section>

      <!-- 2. BUSCAR -->
      <section class="view" id="view-search">
        <div class="search-box">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#7dd3fc" stroke-width="2.2"><circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.6 15.6L20.5 20.5" stroke-linecap="round"/></svg>
          <input type="text" id="searchInput" placeholder="Buscar canciones o artistas..." autocomplete="off" />
        </div>
        <div class="scroll-panel" id="searchResults" style="margin-top:10px;">
          <p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;margin-top:28px;">Escribe para buscar en tu biblioteca y YouTube Music.</p>
        </div>
      </section>

      <!-- 3. LETRAS TRADUCIDAS + COLA -->
      <section class="view" id="view-lyrics">
        <div class="chips" style="margin-bottom:8px;">
          <button type="button" class="chip" data-lmode="orig" id="chipLyrOrig">Original</button>
          <button type="button" class="chip active" data-lmode="both" id="chipLyrBoth">Translated</button>
          <button type="button" class="chip" data-lmode="es" id="chipLyrOnly">Translated Only</button>
        </div>
        <div class="scroll-panel" id="lyricsWrap">
          <div class="glass-card" id="lyricsBox">
            <p style="text-align:center;color:rgba(255,255,255,0.65);font-size:13px;" id="lyricsEmptyHint">Play a song to view lyrics &amp; translation.</p>
          </div>
          <div class="sec-title" id="queueSecTitle">Up Next</div>
          <div id="queueList" style="display:flex;flex-direction:column;gap:7px;"></div>
        </div>
      </section>

      <!-- 4. BIBLIOTECA -->
      <section class="view" id="view-library">
        <div class="chips" id="libTabs" style="margin-bottom:8px;">
          <button type="button" class="chip active" data-lib="favorites" id="chipLibFav">Favorites</button>
          <button type="button" class="chip" data-lib="discover" id="chipLibDisc">Discover</button>
          <button type="button" class="chip" data-lib="downloads" id="chipLibDl">Downloads</button>
          <button type="button" class="chip" data-lib="history" id="chipLibHist">History</button>
          <button type="button" class="chip" data-lib="local" id="chipLibLocal">Local</button>
        </div>
        <div class="scroll-panel" id="libList"></div>
      </section>
    </div>

    <!-- Navegación inferior 100% SVG -->
    <nav class="bottom-nav">
      <button type="button" class="nav-tab active" data-tab="player">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="2.8" fill="currentColor"/></svg>
        <span id="navPlayer">Player</span>
      </button>
      <button type="button" class="nav-tab" data-tab="search">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><circle cx="11" cy="11" r="7"/><path d="M20 20l-3.5-3.5"/></svg>
        <span id="navSearch">Search</span>
      </button>
      <button type="button" class="nav-tab" data-tab="lyrics">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M4 7h16M4 12h12M4 17h14"/></svg>
        <span id="navLyrics">Lyrics</span>
      </button>
      <button type="button" class="nav-tab" data-tab="library">
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>
        <span id="navLib">Library</span>
      </button>
    </nav>
  </div>

  <script>
    const qs = new URLSearchParams(location.search);
    const urlTok = qs.get('t') || '';
    if (urlTok) {
      try { localStorage.setItem('sh_mobile_tok', urlTok); } catch {}
    }
    const TOKEN = urlTok || (() => { try { return localStorage.getItem('sh_mobile_tok') || ''; } catch { return ''; } })();
    const authHeaders = TOKEN ? { 'X-Solar-Token': TOKEN } : {};
    const audio = document.getElementById('phoneAudio');

    let mode = 'phone'; // 'phone' | 'pc'
    let pcState = { current_track: null, is_playing: false, is_loading: false, current_time: 0, duration: 0, volume: 0.5, shuffle: false, repeat_mode: 'off', queue: [], queue_index: -1, favorite_ids: [], ui_lang: null, lyrics_lang: null };
    let phoneTrack = null;
    let phoneQueue = [];
    let phoneIdx = -1;
    let phoneLoading = false;
    let isConnected = true;
    let favSet = new Set();
    let libCache = null;
    let activeLibTab = 'favorites';
    let lyricMode = 'both'; // 'orig' | 'both' | 'es'
    let lyricCacheKey = '';
    let lyricData = null;
    let lastAutoScrollIdx = -1;
    let manualScrollUntil = 0;
    let pcBaseTime = 0;
    let pcBaseAt = Date.now();
    let isScrubbing = false;
    let activeBgLayer = 0;
    let lastPaletteSig = '';
    let lastCoverColorUrl = '';
    const coverPalCache = new Map();

    // Auto-detect phone language (ES / EN) and stay in sync with desktop UI & lyrics language
    const I18N = {
      es: {
        pageTitle: 'SolarHaze Móvil',
        modePhone: 'En teléfono',
        modePc: 'Controlar PC',
        noTrack: 'Sin reproducción activa',
        pickTrack: 'Elige una canción en Buscar o Biblio',
        reconnecting: 'Reconectando con SolarHaze en PC...',
        statusPhone: 'Audio en tu teléfono · LAN 0 ms',
        statusPc: 'Controlando SolarHaze en tu PC',
        searchPlaceholder: 'Buscar canciones o artistas...',
        searchPrompt: 'Escribe para buscar en tu biblioteca y YouTube Music.',
        searching: 'Buscando...',
        noResults: 'Sin resultados.',
        connError: 'Error de conexión.',
        lyrOrig: 'Original',
        lyrBoth: 'Traducido',
        lyrOnly: (name) => 'Solo ' + name,
        lyrEmpty: 'Reproduce una canción para ver letras y traducción.',
        lyrLoading: 'Cargando letras y traducción...',
        lyrUnavailable: 'Letra no disponible para esta pista.',
        upNext: 'Siguientes en cola',
        libFav: 'Favoritos',
        libDisc: 'Descubrimiento',
        libDl: 'Descargas',
        libHist: 'Historial',
        libLocal: 'Locales',
        libLoading: 'Cargando biblioteca...',
        libError: 'Error cargando biblioteca.',
        libEmpty: 'Lista vacía.',
        navPlayer: 'Player',
        navSearch: 'Buscar',
        navLyrics: 'Letras',
        navLib: 'Biblio',
        tapPlay: 'Toca Play para iniciar audio',
        toastPhone: 'Reproduciendo en tu teléfono',
        toastPc: 'Controlando SolarHaze en PC',
        toastDl: (title) => 'Descargando "' + title + '" al teléfono...',
        favAdded: 'Añadida a Favoritos',
        favRemoved: 'Quitada de Favoritos',
        untitled: 'Sin título',
        langNames: { en: 'Inglés', es: 'Español', pt: 'Portugués', fr: 'Francés', de: 'Alemán', it: 'Italiano', ja: 'Japonés' }
      },
      en: {
        pageTitle: 'SolarHaze Mobile',
        modePhone: 'On Phone',
        modePc: 'Control PC',
        noTrack: 'Nothing playing',
        pickTrack: 'Pick a song from Search or Library',
        reconnecting: 'Reconnecting to SolarHaze on PC...',
        statusPhone: 'Audio on your phone · LAN 0 ms',
        statusPc: 'Controlling SolarHaze on PC',
        searchPlaceholder: 'Search songs or artists...',
        searchPrompt: 'Type to search your library and YouTube Music.',
        searching: 'Searching...',
        noResults: 'No results.',
        connError: 'Connection error.',
        lyrOrig: 'Original',
        lyrBoth: 'Translated',
        lyrOnly: (name) => name + ' Only',
        lyrEmpty: 'Play a song to view lyrics and translation.',
        lyrLoading: 'Loading lyrics & translation...',
        lyrUnavailable: 'Lyrics unavailable for this track.',
        upNext: 'Up Next',
        libFav: 'Favorites',
        libDisc: 'Discover',
        libDl: 'Downloads',
        libHist: 'History',
        libLocal: 'Local',
        libLoading: 'Loading library...',
        libError: 'Failed to load library.',
        libEmpty: 'Empty list.',
        navPlayer: 'Player',
        navSearch: 'Search',
        navLyrics: 'Lyrics',
        navLib: 'Library',
        tapPlay: 'Tap Play to start audio',
        toastPhone: 'Playing on your phone',
        toastPc: 'Controlling SolarHaze on PC',
        toastDl: (title) => 'Downloading "' + title + '" to phone...',
        favAdded: 'Added to Favorites',
        favRemoved: 'Removed from Favorites',
        untitled: 'Untitled',
        langNames: { en: 'English', es: 'Spanish', pt: 'Portuguese', fr: 'French', de: 'German', it: 'Italian', ja: 'Japanese' }
      }
    };
    function detectPhoneLang() {
      const list = (navigator.languages && navigator.languages.length) ? navigator.languages : [navigator.language || 'en'];
      for (const l of list) {
        const s = String(l || '').toLowerCase();
        if (s.startsWith('es')) return 'es';
        if (s.startsWith('en')) return 'en';
      }
      return 'en';
    }
    let activeLang = detectPhoneLang();
    let activeLyricsLang = activeLang;
    function L() { return I18N[activeLang] || I18N.en; }
    function applyTranslations() {
      const d = L();
      document.documentElement.lang = activeLang;
      document.title = d.pageTitle;
      const setTxt = (id, v) => { const el = document.getElementById(id); if (el) el.textContent = v; };
      setTxt('lblModePhone', d.modePhone);
      setTxt('lblModePc', d.modePc);
      setTxt('chipLyrOrig', d.lyrOrig);
      setTxt('chipLyrBoth', d.lyrBoth);
      const langLabel = (d.langNames && d.langNames[activeLyricsLang]) || activeLyricsLang.toUpperCase();
      setTxt('chipLyrOnly', d.lyrOnly(langLabel));
      setTxt('queueSecTitle', d.upNext);
      setTxt('chipLibFav', d.libFav);
      setTxt('chipLibDisc', d.libDisc);
      setTxt('chipLibDl', d.libDl);
      setTxt('chipLibHist', d.libHist);
      setTxt('chipLibLocal', d.libLocal);
      setTxt('navPlayer', d.navPlayer);
      setTxt('navSearch', d.navSearch);
      setTxt('navLyrics', d.navLyrics);
      setTxt('navLib', d.navLib);
      const si = document.getElementById('searchInput');
      if (si) si.placeholder = d.searchPlaceholder;
      if (!document.getElementById('searchInput')?.value?.trim()) {
        const sr = document.getElementById('searchResults');
        if (sr && !sr.querySelector('.track-item')) {
          sr.innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;margin-top:28px;">' + d.searchPrompt + '</p>';
        }
      }
      if (!lyricData) {
        const hint = document.getElementById('lyricsEmptyHint');
        if (hint) hint.textContent = d.lyrEmpty;
      }
    }
    applyTranslations();

    const PLAY_SVG = '<path d="M8 5.6c0-1.08 1.18-1.74 2.1-1.18l9.1 5.48c.9.54.9 1.86 0 2.4l-9.1 5.48c-.92.56-2.1-.1-2.1-1.18V5.6z"/>';
    const PAUSE_SVG = '<rect x="6.5" y="5" width="3.8" height="14" rx="1.9"/><rect x="13.7" y="5" width="3.8" height="14" rx="1.9"/>';
    const DL_SVG = '<path d="M12 4.5v10.5m0 0l-4-4m4 4l4-4M5.5 19.5h13"/>';
    const CHECK_SVG = '<path d="M5 12.8l4.4 4.4L19 7.5"/>';

    function makeBgCss(c1, c2, c3, d1, d2) {
      return `radial-gradient(circle at 18% 16%, rgba(${c1}, 0.78), transparent 52%), radial-gradient(circle at 84% 24%, rgba(${c2}, 0.62), transparent 52%), radial-gradient(circle at 55% 86%, rgba(${c3}, 0.46), transparent 54%), linear-gradient(155deg, ${d1 || '#0b1f38'} 0%, ${d2 || '#131331'} 100%)`;
    }

    function applyPalette(c1, c2, c3, d1, d2) {
      if (!c1) return;
      const sig = `${c1}|${c2}|${c3}`;
      if (sig === lastPaletteSig) return;
      lastPaletteSig = sig;
      const r = document.documentElement.style;
      r.setProperty('--c1', c1);
      r.setProperty('--c2', c2 || c1);
      r.setProperty('--c3', c3 || c1);
      const nextCss = makeBgCss(c1, c2 || c1, c3 || c1, d1, d2);
      const l0 = document.getElementById('bgLayer0');
      const l1 = document.getElementById('bgLayer1');
      if (activeBgLayer === 0) {
        l1.style.background = nextCss;
        l1.style.opacity = '1';
        l0.style.opacity = '0';
        activeBgLayer = 1;
      } else {
        l0.style.background = nextCss;
        l0.style.opacity = '1';
        l1.style.opacity = '0';
        activeBgLayer = 0;
      }
      refreshRangeColors();
    }

    // Inicializar fondo por defecto
    document.getElementById('bgLayer0').style.background = makeBgCss('56, 189, 248', '244, 114, 182', '74, 222, 128', '#0b1f38', '#131331');

    // Extractor local de 3 colores vibrantes de la carátula en el propio teléfono (<2 ms)
    function rgbToHsl(r, g, b) {
      r /= 255; g /= 255; b /= 255;
      const max = Math.max(r, g, b), min = Math.min(r, g, b);
      let h = 0, s = 0, l = (max + min) / 2;
      if (max !== min) {
        const d = max - min;
        s = l > 0.5 ? d / (2 - max - min) : d / (max + min);
        if (max === r) h = (g - b) / d + (g < b ? 6 : 0);
        else if (max === g) h = (b - r) / d + 2;
        else h = (r - g) / d + 4;
        h /= 6;
      }
      return [h, s, l];
    }
    function hslToRgb(h, s, l) {
      if (s === 0) { const v = Math.round(l * 255); return [v, v, v]; }
      const f = (p, q, t) => {
        if (t < 0) t += 1; if (t > 1) t -= 1;
        if (t < 1/6) return p + (q - p) * 6 * t;
        if (t < 1/2) return q;
        if (t < 2/3) return p + (q - p) * (2/3 - t) * 6;
        return p;
      };
      const q = l < 0.5 ? l * (1 + s) : l + s - l * s, p = 2 * l - q;
      return [Math.round(f(p, q, h + 1/3) * 255), Math.round(f(p, q, h) * 255), Math.round(f(p, q, h - 1/3) * 255)];
    }
    function clampVib(rgb, minL, maxL, minS) {
      const [h, s, l] = rgbToHsl(rgb[0], rgb[1], rgb[2]);
      return hslToRgb(h, Math.min(0.92, Math.max(minS, s * 1.25)), Math.min(maxL, Math.max(minL, l)));
    }
    function extractMobilePaletteFromUrl(src) {
      if (!src || src === lastCoverColorUrl) return;
      lastCoverColorUrl = src;
      if (coverPalCache.has(src)) {
        const p = coverPalCache.get(src);
        applyPalette(p.c1, p.c2, p.c3, p.d1, p.d2);
        return;
      }
      const img = new Image();
      img.crossOrigin = 'anonymous';
      img.onload = () => {
        try {
          const cv = document.createElement('canvas');
          cv.width = 24; cv.height = 24;
          const ctx = cv.getContext('2d', { willReadFrequently: true });
          ctx.drawImage(img, 0, 0, 24, 24);
          const data = ctx.getImageData(0, 0, 24, 24).data;
          const bks = Array.from({ length: 18 }, () => ({ w: 0, r: 0, g: 0, b: 0 }));
          for (let i = 0; i < data.length; i += 4) {
            if (data[i + 3] < 180) continue;
            const [h, s, l] = rgbToHsl(data[i], data[i + 1], data[i + 2]);
            if (l < 0.08 || l > 0.94) continue;
            const bi = Math.min(17, Math.floor(h * 18));
            const w = 0.25 + s * s * 2.8 + (1 - Math.abs(l - 0.52) * 1.4);
            if (w <= 0) continue;
            bks[bi].w += w; bks[bi].r += data[i] * w; bks[bi].g += data[i + 1] * w; bks[bi].b += data[i + 2] * w;
          }
          const ranked = bks.map((bk, idx) => ({ h: idx / 18, w: bk.w, rgb: bk.w > 0 ? [bk.r / bk.w, bk.g / bk.w, bk.b / bk.w] : null }))
            .filter(x => x.w > 0 && x.rgb).sort((a, b) => b.w - a.w);
          if (!ranked.length) return;
          const hd = (a, b) => { const d = Math.abs(a - b); return Math.min(d, 1 - d); };
          const p1 = ranked[0];
          const p2 = ranked.find(x => hd(x.h, p1.h) >= 0.12) || ranked[1] || { h: (p1.h + 0.14) % 1, rgb: hslToRgb((p1.h + 0.14) % 1, 0.72, 0.58) };
          const p3 = ranked.find(x => hd(x.h, p1.h) >= 0.22 && hd(x.h, p2.h) >= 0.14) || ranked[2] || { h: (p1.h + 0.42) % 1, rgb: hslToRgb((p1.h + 0.42) % 1, 0.65, 0.5) };
          const c1 = clampVib(p1.rgb, 0.46, 0.64, 0.56);
          const c2 = clampVib(p2.rgb, 0.46, 0.66, 0.54);
          const c3 = clampVib(p3.rgb, 0.38, 0.58, 0.48);
          const [h1, s1] = rgbToHsl(c1[0], c1[1], c1[2]);
          const [h2, s2] = rgbToHsl(c2[0], c2[1], c2[2]);
          const d1rgb = hslToRgb(h1, Math.min(0.6, Math.max(0.32, s1 * 0.85)), 0.13);
          const d2rgb = hslToRgb((h2 + 0.04) % 1, Math.min(0.6, Math.max(0.32, s2 * 0.85)), 0.13);
          const pal = {
            c1: c1.join(', '),
            c2: c2.join(', '),
            c3: c3.join(', '),
            d1: `rgb(${d1rgb.join(', ')})`,
            d2: `rgb(${d2rgb.join(', ')})`
          };
          coverPalCache.set(src, pal);
          applyPalette(pal.c1, pal.c2, pal.c3, pal.d1, pal.d2);
        } catch {}
      };
      img.src = src;
    }

    function updateRangeFill(el, pct) {
      const clamped = Math.max(0, Math.min(100, Number(pct) || 0));
      el.style.background = `linear-gradient(90deg, rgb(var(--c1)) 0%, rgb(var(--c2)) ${clamped}%, rgba(255,255,255,0.24) ${clamped}%)`;
    }

    function refreshRangeColors() {
      const s = document.getElementById('scrubber');
      const sMax = parseFloat(s.max) || 1;
      updateRangeFill(s, (parseFloat(s.value) / sMax) * 100);
      const v = document.getElementById('pcVolRange');
      updateRangeFill(v, parseFloat(v.value) || 0);
    }

    function fmt(s) {
      if (!s || isNaN(s) || s < 0) return '0:00';
      const m = Math.floor(s / 60);
      const r = Math.floor(s % 60);
      return m + ':' + (r < 10 ? '0' : '') + r;
    }

    function showToast(msg) {
      const el = document.getElementById('toast');
      el.textContent = msg;
      el.classList.add('show');
      clearTimeout(el._t);
      el._t = setTimeout(() => el.classList.remove('show'), 2400);
    }

    function coverSrc(t) {
      if (!t || !t.cover) return '';
      if (t.cover.startsWith('/api/')) return t.cover + (TOKEN ? (t.cover.includes('?') ? '&t=' : '?t=') + encodeURIComponent(TOKEN) : '');
      if (/^https?:\/\//i.test(t.cover)) return '/api/cover?url=' + encodeURIComponent(t.cover) + (TOKEN ? '&t=' + encodeURIComponent(TOKEN) : '');
      return t.cover;
    }

    function trackQueryParams(t) {
      const p = new URLSearchParams({
        id: t.id || '',
        title: t.title || '',
        artist: t.artist || '',
        album: t.album || '',
        cover: t.cover || '',
        videoId: t.video_id || '',
        isOnline: t.is_online ? '1' : '0',
        duration: String(Math.round(t.duration_seconds || 0))
      });
      if (TOKEN) p.set('t', TOKEN);
      return p.toString();
    }

    function audioSrcFor(t) { return '/api/audio?' + trackQueryParams(t); }
    function downloadSrcFor(t) { return '/api/download?' + trackQueryParams(t); }

    function activeTrack() {
      return mode === 'phone' ? (phoneTrack || pcState.current_track) : pcState.current_track;
    }

    function renderPlayer() {
      const t = activeTrack();
      const isPlaying = mode === 'phone' ? (!audio.paused && !audio.ended) : Boolean(pcState.is_playing);
      const isLoading = mode === 'phone' ? phoneLoading : Boolean(pcState.is_loading);
      const curTime = mode === 'phone' ? (audio.currentTime || 0) : (pcState.current_time || 0);
      const dur = mode === 'phone' ? (audio.duration || t?.duration_seconds || 0) : (pcState.duration || t?.duration_seconds || 0);

      const d = L();
      document.getElementById('trackTitle').textContent = t ? t.title : d.noTrack;
      document.getElementById('trackArtist').textContent = t ? t.artist : d.pickTrack;
      const dot = document.getElementById('statusDot');
      dot.classList.toggle('reconnecting', !isConnected);
      document.getElementById('statusLabel').textContent = !isConnected
        ? d.reconnecting
        : mode === 'phone'
        ? d.statusPhone
        : d.statusPc;

      const stage = document.getElementById('coverStage');
      const cov = coverSrc(t);
      if (cov && stage.dataset.src !== cov) {
        stage.dataset.src = cov;
        stage.innerHTML = '<img src="' + cov + '" alt="" />';
        extractMobilePaletteFromUrl(cov);
      } else if (!cov && stage.dataset.src) {
        stage.dataset.src = '';
        stage.innerHTML = '<svg class="cover-fallback" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.6"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>';
      }

      const liked = Boolean(t && favSet.has(t.id));
      const heartBtn = document.getElementById('btnHeart');
      heartBtn.classList.toggle('liked', liked);
      document.getElementById('heartPath').setAttribute('fill', liked ? '#ff5e7e' : 'none');

      const playBtn = document.getElementById('btnPlay');
      if (isLoading) {
        playBtn.innerHTML = '<span class="spinner"></span>';
      } else {
        playBtn.innerHTML = '<svg width="26" height="26" viewBox="0 0 24 24" fill="currentColor">' + (isPlaying ? PAUSE_SVG : PLAY_SVG) + '</svg>';
      }

      if (!isScrubbing) {
        const scrub = document.getElementById('scrubber');
        const maxDur = Math.max(1, dur || 1);
        scrub.max = maxDur;
        const val = Math.min(curTime, maxDur);
        scrub.value = val;
        updateRangeFill(scrub, (val / maxDur) * 100);
        document.getElementById('timeCur').textContent = fmt(curTime);
        document.getElementById('timeDur').textContent = fmt(dur);
      }

      document.getElementById('btnShuffle').classList.toggle('active', Boolean(pcState.shuffle));
      document.getElementById('btnRepeat').classList.toggle('active', pcState.repeat_mode && pcState.repeat_mode !== 'off');

      const volRow = document.getElementById('pcVolRow');
      volRow.classList.toggle('hidden', mode !== 'pc');
      const vPct = Math.round((pcState.volume ?? 0.5) * 100);
      const vEl = document.getElementById('pcVolRange');
      vEl.value = vPct;
      updateRangeFill(vEl, vPct);
      document.getElementById('pcVolPct').textContent = vPct + '%';

      if (t) {
        ensureLyricsLoaded(t);
        updateMediaSession(t, isPlaying);
      }
      renderQueue();
    }

    function updateMediaSession(t, playing) {
      if (!('mediaSession' in navigator)) return;
      try {
        navigator.mediaSession.metadata = new MediaMetadata({
          title: t.title || '',
          artist: t.artist || '',
          album: t.album || 'SolarHaze',
          artwork: coverSrc(t) ? [{ src: coverSrc(t), sizes: '512x512', type: 'image/jpeg' }] : []
        });
        navigator.mediaSession.playbackState = playing ? 'playing' : 'paused';
      } catch {}
    }

    async function sendCommand(payload) {
      await fetch('/api/command' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : ''), {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', ...authHeaders },
        body: JSON.stringify(payload)
      }).catch(() => {});
    }

    async function playOnPhone(track, list = null, idx = 0, startTime = 0) {
      if (!track) return;
      phoneTrack = track;
      if (Array.isArray(list) && list.length) {
        phoneQueue = list;
        phoneIdx = idx;
      }
      phoneLoading = true;
      renderPlayer();
      audio.src = audioSrcFor(track);
      const onLoaded = () => {
        audio.removeEventListener('loadedmetadata', onLoaded);
        if (startTime > 1 && audio.duration && startTime < audio.duration - 2) {
          audio.currentTime = startTime;
        }
      };
      audio.addEventListener('loadedmetadata', onLoaded);
      try {
        await audio.play();
      } catch {
        showToast(L().tapPlay);
      } finally {
        phoneLoading = false;
        renderPlayer();
      }
    }

    async function switchMode(nextMode) {
      if (mode === nextMode) return;
      mode = nextMode;
      document.getElementById('btnModePhone').classList.toggle('active', mode === 'phone');
      document.getElementById('btnModePc').classList.toggle('active', mode === 'pc');

      if (mode === 'phone') {
        await sendCommand({ action: 'pause_pc' });
        const target = pcState.current_track || phoneTrack;
        if (target) {
          const tSec = pcState.current_track ? (pcState.current_time || 0) : (audio.currentTime || 0);
          phoneQueue = pcState.queue && pcState.queue.length ? pcState.queue : phoneQueue;
          phoneIdx = pcState.queue_index >= 0 ? pcState.queue_index : phoneIdx;
          await playOnPhone(target, phoneQueue, phoneIdx, tSec);
        }
        showToast(L().toastPhone);
      } else {
        const wasPlaying = !audio.paused && !audio.ended;
        const curSec = audio.currentTime || 0;
        const hadPhoneAudio = Boolean(phoneTrack && audio.src);
        audio.pause();
        if (hadPhoneAudio) {
          await sendCommand({ action: 'transfer_to_pc', track: phoneTrack, time: curSec, play: wasPlaying });
        }
        showToast(L().toastPc);
      }
      renderPlayer();
    }

    document.getElementById('btnModePhone').onclick = () => switchMode('phone');
    document.getElementById('btnModePc').onclick = () => switchMode('pc');

    // Botón rápido de Letras en el reproductor
    document.getElementById('btnQuickLyrics').onclick = () => {
      document.querySelector('.nav-tab[data-tab="lyrics"]').click();
    };

    // Botón de Descargar canción directamente al teléfono
    document.getElementById('btnDownloadPhone').onclick = () => {
      const t = activeTrack();
      if (!t) return;
      const btn = document.getElementById('btnDownloadPhone');
      btn.innerHTML = '<span class="spinner-sm"></span>';
      showToast(L().toastDl(t.title || ''));
      const a = document.createElement('a');
      a.href = downloadSrcFor(t);
      a.download = (t.artist ? t.artist + ' - ' : '') + (t.title || 'SolarHaze') + '.m4a';
      document.body.appendChild(a);
      a.click();
      a.remove();
      setTimeout(() => {
        btn.classList.add('done');
        btn.innerHTML = '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round">' + CHECK_SVG + '</svg>';
        setTimeout(() => {
          btn.classList.remove('done');
          btn.innerHTML = '<svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">' + DL_SVG + '</svg>';
        }, 2500);
      }, 900);
    };

    document.getElementById('btnPlay').onclick = async () => {
      if (mode === 'pc') {
        await sendCommand({ action: 'toggle' });
        return;
      }
      if (!audio.src && activeTrack()) {
        await playOnPhone(activeTrack(), pcState.queue, pcState.queue_index, pcState.current_time || 0);
        return;
      }
      if (audio.paused) audio.play().catch(() => {});
      else audio.pause();
      renderPlayer();
    };

    document.getElementById('btnNext').onclick = async () => {
      if (mode === 'pc') return sendCommand({ action: 'next' });
      const q = phoneQueue.length ? phoneQueue : pcState.queue;
      if (q.length && phoneIdx + 1 < q.length) {
        await playOnPhone(q[phoneIdx + 1], q, phoneIdx + 1, 0);
      }
    };

    document.getElementById('btnPrev').onclick = async () => {
      if (mode === 'pc') return sendCommand({ action: 'prev' });
      if (audio.currentTime > 3) { audio.currentTime = 0; return; }
      const q = phoneQueue.length ? phoneQueue : pcState.queue;
      if (q.length && phoneIdx > 0) {
        await playOnPhone(q[phoneIdx - 1], q, phoneIdx - 1, 0);
      }
    };

    document.getElementById('btnShuffle').onclick = () => sendCommand({ action: 'shuffle' });
    document.getElementById('btnRepeat').onclick = () => sendCommand({ action: 'repeat' });

    // Corazón con sincronización instantánea PC <-> Teléfono
    document.getElementById('btnHeart').onclick = async () => {
      const t = activeTrack();
      if (!t) return;
      const had = favSet.has(t.id);
      if (had) favSet.delete(t.id); else favSet.add(t.id);
      renderPlayer();
      try {
        const res = await fetch('/api/favorites/toggle' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : ''), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', ...authHeaders },
          body: JSON.stringify(t)
        });
        const data = await res.json();
        if (Array.isArray(data.favorite_ids)) {
          favSet = new Set(data.favorite_ids);
        }
        libCache = null;
        renderPlayer();
        showToast(data.added ? L().favAdded : L().favRemoved);
      } catch {
        if (had) favSet.add(t.id); else favSet.delete(t.id);
        renderPlayer();
      }
    };

    const scrubEl = document.getElementById('scrubber');
    scrubEl.addEventListener('input', () => {
      isScrubbing = true;
      const val = parseFloat(scrubEl.value);
      const maxDur = parseFloat(scrubEl.max) || 1;
      updateRangeFill(scrubEl, (val / maxDur) * 100);
      document.getElementById('timeCur').textContent = fmt(val);
    });
    scrubEl.addEventListener('change', () => {
      const sec = parseFloat(scrubEl.value);
      isScrubbing = false;
      if (mode === 'phone') {
        audio.currentTime = sec;
      } else {
        sendCommand({ action: 'seek', time: sec });
      }
    });

    const volEl = document.getElementById('pcVolRange');
    volEl.addEventListener('input', () => {
      const v = parseFloat(volEl.value) || 0;
      updateRangeFill(volEl, v);
      document.getElementById('pcVolPct').textContent = v + '%';
    });
    volEl.addEventListener('change', () => {
      sendCommand({ action: 'volume', volume: parseFloat(volEl.value) / 100 });
    });

    audio.addEventListener('timeupdate', () => {
      if (mode === 'phone') { renderPlayer(); highlightLyric(); }
    });
    audio.addEventListener('play', renderPlayer);
    audio.addEventListener('pause', renderPlayer);
    audio.addEventListener('ended', () => {
      const q = phoneQueue.length ? phoneQueue : pcState.queue;
      if (q.length && phoneIdx + 1 < q.length) {
        playOnPhone(q[phoneIdx + 1], q, phoneIdx + 1, 0);
      }
    });

    if ('mediaSession' in navigator) {
      try {
        navigator.mediaSession.setActionHandler('play', () => document.getElementById('btnPlay').click());
        navigator.mediaSession.setActionHandler('pause', () => document.getElementById('btnPlay').click());
        navigator.mediaSession.setActionHandler('nexttrack', () => document.getElementById('btnNext').click());
        navigator.mediaSession.setActionHandler('previoustrack', () => document.getElementById('btnPrev').click());
      } catch {}
    }

    // Pausar auto-scroll brevemente solo cuando el usuario arrastra manualmente la letra
    const lyricsWrapEl = document.getElementById('lyricsWrap');
    const pauseAutoScroll = () => { manualScrollUntil = Date.now() + 4000; };
    lyricsWrapEl.addEventListener('touchstart', pauseAutoScroll, { passive: true });
    lyricsWrapEl.addEventListener('wheel', pauseAutoScroll, { passive: true });

    // Pestañas inferiores
    document.querySelectorAll('.nav-tab').forEach((btn) => {
      btn.onclick = () => {
        const tab = btn.dataset.tab;
        document.querySelectorAll('.nav-tab').forEach((b) => b.classList.toggle('active', b === btn));
        document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-' + tab));
        if (tab === 'library') loadLibrary();
        if (tab === 'lyrics') {
          if (activeTrack()) ensureLyricsLoaded(activeTrack());
          setTimeout(() => highlightLyric(true), 60);
        }
      };
    });

    // Letras traducidas
    document.querySelectorAll('[data-lmode]').forEach((b) => {
      b.onclick = () => {
        lyricMode = b.dataset.lmode;
        document.querySelectorAll('[data-lmode]').forEach((x) => x.classList.toggle('active', x === b));
        renderLyrics();
      };
    });

    async function ensureLyricsLoaded(t) {
      const key = (t.title || '') + '::' + (t.artist || '') + '::' + activeLyricsLang;
      if (!t.title || lyricCacheKey === key) return;
      lyricCacheKey = key;
      lyricData = null;
      document.getElementById('lyricsBox').innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.7);font-size:13px;">' + L().lyrLoading + '</p>';
      try {
        const p = new URLSearchParams({
          title: t.title,
          artist: t.artist || '',
          duration: String(Math.round(t.duration_seconds || 0)),
          translate: '1',
          lang: activeLyricsLang
        });
        if (TOKEN) p.set('t', TOKEN);
        const r = await fetch('/api/lyrics?' + p.toString(), { headers: authHeaders });
        if (!r.ok) throw new Error('no');
        lyricData = await r.json();
        renderLyrics();
      } catch {
        document.getElementById('lyricsBox').innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;">' + L().lyrUnavailable + '</p>';
      }
    }

    function renderLyrics() {
      const box = document.getElementById('lyricsBox');
      if (!lyricData || !lyricData.lines || !lyricData.lines.length) return;
      const trMap = lyricData.translated && lyricData.translated.lines ? lyricData.translated.lines : null;
      box.innerHTML = '';
      lastAutoScrollIdx = -1;
      lyricData.lines.forEach((ln, idx) => {
        const tr = trMap ? trMap[idx] : null;
        const div = document.createElement('div');
        div.className = 'lyric-line';
        div.dataset.idx = idx;
        div.onclick = () => {
          if (lyricData.synced) {
            if (mode === 'phone') audio.currentTime = ln.time;
            else sendCommand({ action: 'seek', time: ln.time });
          }
        };
        if (lyricMode === 'orig') {
          div.innerHTML = '<div class="ll-orig"></div>';
          div.firstChild.textContent = ln.text;
        } else if (lyricMode === 'es') {
          div.innerHTML = '<div class="ll-tr" style="font-size:15px;"></div>';
          div.firstChild.textContent = (tr && tr.translation) ? tr.translation : ln.text;
        } else {
          const origEl = document.createElement('div');
          origEl.className = 'll-orig';
          origEl.textContent = ln.text;
          div.appendChild(origEl);
          if (tr && tr.romaji) {
            const rmEl = document.createElement('div');
            rmEl.className = 'll-rm';
            rmEl.textContent = tr.romaji;
            div.appendChild(rmEl);
          }
          if (tr && tr.translation && tr.translation.toLowerCase() !== ln.text.toLowerCase()) {
            const trEl = document.createElement('div');
            trEl.className = 'll-tr';
            trEl.textContent = tr.translation;
            div.appendChild(trEl);
          }
        }
        box.appendChild(div);
      });
      highlightLyric(true);
    }

    function currentEstimatedTime() {
      if (mode === 'phone') return audio.currentTime || 0;
      if (!pcState.is_playing) return pcBaseTime;
      const elapsed = (Date.now() - pcBaseAt) / 1000;
      const est = pcBaseTime + elapsed;
      return pcState.duration > 0 ? Math.min(est, pcState.duration) : est;
    }

    function highlightLyric(forceCenter = false) {
      if (!lyricData || !lyricData.synced || !lyricData.lines.length) return;
      const cur = currentEstimatedTime();
      let activeIdx = 0;
      for (let i = 0; i < lyricData.lines.length; i++) {
        if (lyricData.lines[i].time <= cur + 0.35) activeIdx = i;
        else break;
      }
      const rows = document.querySelectorAll('#lyricsBox .lyric-line');
      rows.forEach((el, i) => {
        el.classList.toggle('active', i === activeIdx);
      });
      const lyricsTabActive = document.getElementById('view-lyrics').classList.contains('active');
      if (lyricsTabActive && rows[activeIdx] && (forceCenter || activeIdx !== lastAutoScrollIdx)) {
        lastAutoScrollIdx = activeIdx;
        if (forceCenter || Date.now() > manualScrollUntil) {
          const wrap = document.getElementById('lyricsWrap');
          const el = rows[activeIdx];
          const rWrap = wrap.getBoundingClientRect();
          const rEl = el.getBoundingClientRect();
          const targetTop = wrap.scrollTop + (rEl.top - rWrap.top) - (wrap.clientHeight / 2) + (rEl.height / 2);
          wrap.scrollTo({ top: Math.max(0, targetTop), behavior: forceCenter ? 'auto' : 'smooth' });
        }
      }
    }

    // Seguimiento fluido de letras cada 250 ms incluso entre eventos SSE en modo Controlar PC
    setInterval(() => {
      if (mode === 'pc' && pcState.is_playing) {
        highlightLyric(false);
      }
    }, 250);

    function renderQueue() {
      const q = mode === 'phone' ? (phoneQueue.length ? phoneQueue : pcState.queue) : pcState.queue;
      const wrap = document.getElementById('queueList');
      const cur = activeTrack();
      wrap.innerHTML = '';
      (q || []).slice(0, 12).forEach((tr, idx) => {
        wrap.appendChild(makeTrackRow(tr, q, idx, cur && cur.id === tr.id));
      });
    }

    function makeTrackRow(tr, list, idx, isCur) {
      const row = document.createElement('div');
      row.className = 'track-item' + (isCur ? ' current' : '');
      const cov = coverSrc(tr);
      const th = document.createElement('div');
      th.className = 'track-thumb';
      th.innerHTML = cov
        ? '<img src="' + cov + '" loading="lazy" alt="" />'
        : '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.8"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>';
      const meta = document.createElement('div');
      meta.className = 'ti-meta';
      const tt = document.createElement('div');
      tt.className = 'ti-title';
      tt.textContent = tr.title || L().untitled;
      const ts = document.createElement('div');
      ts.className = 'ti-sub';
      ts.textContent = tr.artist || '';
      meta.appendChild(tt);
      meta.appendChild(ts);
      row.appendChild(th);
      row.appendChild(meta);
      row.onclick = () => {
        if (mode === 'phone') {
          playOnPhone(tr, list, idx, 0);
        } else {
          sendCommand({ action: 'play_track', track: tr, queue: list.slice(0, 40), index: idx });
        }
        document.querySelector('.nav-tab[data-tab="player"]').click();
      };
      return row;
    }

    // Buscar
    let searchTimer = null;
    document.getElementById('searchInput').addEventListener('input', (e) => {
      const q = e.target.value.trim();
      clearTimeout(searchTimer);
      if (!q) return;
      searchTimer = setTimeout(async () => {
        const box = document.getElementById('searchResults');
        box.innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.68);font-size:13px;">' + L().searching + '</p>';
        try {
          const r = await fetch('/api/search?q=' + encodeURIComponent(q) + (TOKEN ? '&t=' + encodeURIComponent(TOKEN) : ''), { headers: authHeaders });
          const data = await r.json();
          const all = [...(data.local_tracks || []), ...(data.online_tracks || [])];
          box.innerHTML = '';
          if (!all.length) {
            box.innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.6);font-size:13px;">' + L().noResults + '</p>';
            return;
          }
          all.forEach((tr, i) => box.appendChild(makeTrackRow(tr, all, i, false)));
        } catch {
          box.innerHTML = '<p style="text-align:center;color:#fda4af;font-size:13px;">' + L().connError + '</p>';
        }
      }, 320);
    });

    // Biblioteca
    document.querySelectorAll('#libTabs .chip').forEach((c) => {
      c.onclick = () => {
        activeLibTab = c.dataset.lib;
        document.querySelectorAll('#libTabs .chip').forEach((x) => x.classList.toggle('active', x === c));
        renderLib();
      };
    });

    async function loadLibrary() {
      if (libCache) return renderLib();
      document.getElementById('libList').innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.7);font-size:13px;">' + L().libLoading + '</p>';
      try {
        const r = await fetch('/api/library' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : ''), { headers: authHeaders });
        libCache = await r.json();
        renderLib();
      } catch {
        document.getElementById('libList').innerHTML = '<p style="text-align:center;color:#fda4af;font-size:13px;">' + L().libError + '</p>';
      }
    }

    function renderLib() {
      const box = document.getElementById('libList');
      if (!libCache) return;
      const list = libCache[activeLibTab] || [];
      box.innerHTML = '';
      if (!list.length) {
        box.innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.6);font-size:13px;margin-top:20px;">' + L().libEmpty + '</p>';
        return;
      }
      const cur = activeTrack();
      list.forEach((tr, i) => box.appendChild(makeTrackRow(tr, list, i, cur && cur.id === tr.id)));
    }

    function applyState(st) {
      if (!st) return;
      const prevId = pcState?.current_track?.id || '';
      pcState = st;
      pcBaseTime = Number(st.current_time || 0);
      pcBaseAt = Date.now();
      let langChanged = false;
      if (st.ui_lang === 'es' || st.ui_lang === 'en') {
        if (activeLang !== st.ui_lang) {
          activeLang = st.ui_lang;
          langChanged = true;
        }
      }
      const nextLyricsLang = (st.lyrics_lang && st.lyrics_lang !== 'auto') ? st.lyrics_lang : activeLang;
      if (nextLyricsLang !== activeLyricsLang) {
        activeLyricsLang = nextLyricsLang;
        lyricCacheKey = '';
        langChanged = true;
      }
      if (langChanged) {
        applyTranslations();
      }
      if (Array.isArray(st.favorite_ids)) {
        favSet = new Set(st.favorite_ids);
      }
      if (mode === 'pc' && st.palette && st.palette.c1) {
        applyPalette(st.palette.c1, st.palette.c2, st.palette.c3);
      }
      const changedTrack = (st.current_track?.id || '') !== prevId;
      renderPlayer();
      if (mode === 'pc') highlightLyric(changedTrack);
    }

    let sse = null;
    let reconnectTimer = null;

    function connectEvents() {
      if (sse) { try { sse.close(); } catch {} }
      const evUrl = '/api/events' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : '');
      sse = new EventSource(evUrl);
      sse.onopen = () => {
        isConnected = true;
        renderPlayer();
      };
      sse.onmessage = (ev) => {
        isConnected = true;
        try { applyState(JSON.parse(ev.data)); } catch {}
      };
      sse.onerror = () => {
        isConnected = false;
        renderPlayer();
        try { sse.close(); } catch {}
        clearTimeout(reconnectTimer);
        reconnectTimer = setTimeout(() => {
          fetchStateOnce();
          connectEvents();
        }, 2500);
      };
    }

    async function fetchStateOnce() {
      try {
        const r = await fetch('/api/state' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : ''), { headers: authHeaders });
        if (r.ok) {
          isConnected = true;
          applyState(await r.json());
        }
      } catch {
        isConnected = false;
        renderPlayer();
      }
    }

    fetchStateOnce();
    connectEvents();
  </script>
</body>
</html>
"##;
