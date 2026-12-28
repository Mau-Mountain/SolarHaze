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
      width: min(78vw, 38dvh, 316px);
      height: min(78vw, 38dvh, 316px);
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
      padding: 0;
      border: none;
      background: transparent;
      max-width: 100%;
      display: inline-flex;
      align-items: center;
      gap: 3px;
      font-size: 13px;
      font-weight: 700;
      color: var(--accent);
      cursor: pointer;
      text-align: left;
    }
    .track-artist span {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .track-artist.clickable:active { opacity: 0.72; }
    .track-artist:not(.clickable) { cursor: default; }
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
      gap: 7px;
      height: 44px;
      padding: 0 8px 0 13px;
      border-radius: 999px;
      background: rgba(255,255,255,0.15);
      border: 1.5px solid rgba(255,255,255,0.42);
      flex-shrink: 0;
      transition: border-color 0.2s ease, box-shadow 0.2s ease;
    }
    .search-box.voice-active {
      border-color: rgba(255,94,126,0.92);
      box-shadow: 0 0 0 3px rgba(255,71,126,0.24);
    }
    .search-box input {
      flex: 1;
      min-width: 0;
      background: transparent;
      border: none;
      color: #ffffff;
      font-size: 14px;
      font-weight: 500;
      outline: none;
    }
    .search-box input::placeholder { color: rgba(255,255,255,0.68); }
    .search-clear-btn {
      width: 26px;
      height: 26px;
      border-radius: 999px;
      border: none;
      background: rgba(255,255,255,0.16);
      color: rgba(255,255,255,0.88);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      flex-shrink: 0;
    }
    .search-clear-btn.hidden { display: none; }
    .voice-lang-btn {
      height: 28px;
      padding: 0 8px;
      border-radius: 999px;
      border: 1px solid rgba(255,255,255,0.34);
      background: rgba(255,255,255,0.12);
      color: #e0f2fe;
      font-size: 10.5px;
      font-weight: 800;
      letter-spacing: 0.04em;
      cursor: pointer;
      flex-shrink: 0;
      transition: background 0.18s ease, border-color 0.18s ease;
    }
    .voice-lang-btn:active { transform: scale(0.92); }
    .voice-mic-btn {
      width: 32px;
      height: 32px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.42);
      background: linear-gradient(180deg, rgba(255,255,255,0.24), rgba(56,189,248,0.22));
      color: #ffffff;
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      flex-shrink: 0;
      transition: transform 0.15s ease, background 0.2s ease, box-shadow 0.2s ease;
    }
    .voice-mic-btn:active { transform: scale(0.9); }
    .voice-mic-btn.listening {
      border-color: #fda4af;
      background: linear-gradient(180deg, var(--coral1), var(--coral2));
      box-shadow: 0 0 0 4px rgba(255,71,126,0.3), 0 6px 16px rgba(255,71,126,0.5);
      animation: micPulse 1.25s ease-in-out infinite;
    }
    @keyframes micPulse {
      0%, 100% { box-shadow: 0 0 0 2px rgba(255,71,126,0.32), 0 4px 12px rgba(255,71,126,0.45); }
      50% { box-shadow: 0 0 0 7px rgba(255,71,126,0.14), 0 6px 20px rgba(255,71,126,0.68); }
    }
    .voice-banner {
      margin-top: 8px;
      padding: 10px 12px;
      border-radius: 16px;
      background: linear-gradient(160deg, rgba(255,71,126,0.24), rgba(15,35,68,0.54));
      border: 1.5px solid rgba(253,164,175,0.55);
      display: flex;
      flex-direction: column;
      gap: 6px;
      flex-shrink: 0;
    }
    .voice-banner.info-mode {
      background: linear-gradient(160deg, rgba(56,189,248,0.2), rgba(15,35,68,0.54));
      border-color: rgba(125,211,252,0.5);
    }
    .voice-banner.hidden { display: none; }
    .voice-banner-top {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
    }
    .voice-status-row {
      display: flex;
      align-items: center;
      gap: 7px;
      font-size: 12px;
      font-weight: 800;
      color: #ffffff;
    }
    .voice-rec-dot {
      width: 8px;
      height: 8px;
      border-radius: 50%;
      background: #ff477e;
      box-shadow: 0 0 10px #ff477e;
      animation: micPulse 1s infinite;
      flex-shrink: 0;
    }
    .voice-interim {
      font-size: 13px;
      font-weight: 600;
      color: rgba(255,255,255,0.92);
      line-height: 1.35;
      word-break: break-word;
    }
    .voice-actions-row {
      display: flex;
      align-items: center;
      gap: 6px;
      flex-wrap: wrap;
    }
    .mini-pill {
      padding: 5px 11px;
      border-radius: 999px;
      border: 1px solid rgba(255,255,255,0.38);
      background: rgba(255,255,255,0.14);
      color: #ffffff;
      font-size: 11px;
      font-weight: 800;
      cursor: pointer;
      text-decoration: none;
      display: inline-flex;
      align-items: center;
      gap: 5px;
    }
    .mini-pill.active {
      background: linear-gradient(180deg, rgba(255,255,255,0.96), rgba(186,230,253,0.88));
      color: #0b2447;
      border-color: #ffffff;
    }

    /* Tarjetas de Artista (circular) y Álbum en búsqueda móvil */
    .artist-row {
      display: flex;
      align-items: center;
      gap: 11px;
      padding: 9px 11px;
      border-radius: 16px;
      background: linear-gradient(145deg, rgba(255,255,255,0.14), rgba(15,35,68,0.28));
      border: 1px solid rgba(255,255,255,0.24);
      cursor: pointer;
      transition: transform 0.14s ease, border-color 0.18s ease, background 0.18s ease;
    }
    .artist-row:active { transform: scale(0.98); border-color: rgba(125,211,252,0.72); }
    .artist-avatar-sm {
      width: 48px;
      height: 48px;
      border-radius: 999px;
      overflow: hidden;
      flex-shrink: 0;
      background: radial-gradient(circle at 35% 30%, rgba(125,211,252,0.45), rgba(15,35,68,0.85));
      border: 1.5px solid rgba(255,255,255,0.52);
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 17px;
      font-weight: 900;
      color: #ffffff;
    }
    .artist-avatar-sm img { width: 100%; height: 100%; object-fit: cover; display: block; }
    .artist-tag {
      display: inline-block;
      padding: 1.5px 7px;
      border-radius: 999px;
      background: rgba(125,211,252,0.2);
      border: 1px solid rgba(125,211,252,0.38);
      color: #bae6fd;
      font-size: 9.5px;
      font-weight: 800;
      letter-spacing: 0.06em;
      text-transform: uppercase;
      margin-right: 5px;
    }
    .ti-artist-link {
      display: inline-block;
      max-width: 100%;
      color: rgba(186,230,253,0.86);
      font-size: 11.5px;
      font-weight: 600;
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
      margin-top: 1px;
      padding: 1px 0;
      cursor: pointer;
    }
    .ti-artist-link:active { color: #ffffff; text-decoration: underline; }

    /* Perfil de Artista móvil (Banner + Avatar circular + Top 30 paginado + Biografía) */
    .artist-topbar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      margin-bottom: 8px;
      flex-shrink: 0;
    }
    .back-pill {
      height: 34px;
      padding: 0 13px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.42);
      background: rgba(255,255,255,0.14);
      color: #ffffff;
      font-size: 12px;
      font-weight: 800;
      display: inline-flex;
      align-items: center;
      gap: 6px;
      cursor: pointer;
    }
    .back-pill:active { transform: scale(0.94); }
    .artist-hero {
      position: relative;
      border-radius: 22px;
      overflow: hidden;
      border: 1.5px solid rgba(255,255,255,0.42);
      box-shadow: 0 14px 32px rgba(0,14,38,0.45);
      min-height: 162px;
      background: linear-gradient(145deg, rgba(var(--c1),0.42), rgba(11,28,54,0.9));
      display: flex;
      flex-direction: column;
      justify-content: flex-end;
      flex-shrink: 0;
    }
    .artist-banner-img {
      position: absolute;
      inset: 0;
      width: 100%;
      height: 100%;
      object-fit: cover;
      object-position: center 24%;
    }
    .artist-hero-scrim {
      position: absolute;
      inset: 0;
      background: linear-gradient(180deg, rgba(7,16,32,0.18) 0%, rgba(7,16,32,0.58) 52%, rgba(7,16,32,0.92) 100%);
    }
    .artist-hero-inner {
      position: relative;
      z-index: 2;
      display: flex;
      align-items: flex-end;
      gap: 12px;
      padding: 14px;
    }
    .artist-avatar-lg {
      width: 68px;
      height: 68px;
      border-radius: 999px;
      overflow: hidden;
      flex-shrink: 0;
      border: 2px solid rgba(255,255,255,0.82);
      box-shadow: 0 8px 22px rgba(0,0,0,0.45);
      background: radial-gradient(circle at 35% 30%, rgba(125,211,252,0.5), #0f2344);
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 24px;
      font-weight: 900;
      color: #ffffff;
    }
    .artist-avatar-lg img { width: 100%; height: 100%; object-fit: cover; display: block; }
    .artist-hero-meta { min-width: 0; flex: 1; }
    .artist-name-h {
      margin: 3px 0 0;
      font-size: 21px;
      font-weight: 900;
      line-height: 1.15;
      color: #ffffff;
      text-shadow: 0 2px 12px rgba(0,0,0,0.55);
      word-break: break-word;
    }
    .artist-sub-meta {
      margin-top: 3px;
      font-size: 11px;
      font-weight: 600;
      color: rgba(224,242,254,0.85);
    }
    .artist-actions {
      display: flex;
      align-items: center;
      gap: 8px;
      flex-wrap: wrap;
    }
    .artist-play-btn {
      height: 38px;
      padding: 0 18px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.72);
      background: linear-gradient(180deg, var(--coral1), var(--coral2));
      color: #ffffff;
      font-size: 12.5px;
      font-weight: 800;
      display: inline-flex;
      align-items: center;
      gap: 7px;
      cursor: pointer;
      box-shadow: 0 8px 20px rgba(255,71,126,0.42);
    }
    .artist-shuf-btn {
      height: 38px;
      padding: 0 15px;
      border-radius: 999px;
      border: 1.5px solid rgba(255,255,255,0.38);
      background: rgba(255,255,255,0.14);
      color: #ffffff;
      font-size: 12.5px;
      font-weight: 800;
      display: inline-flex;
      align-items: center;
      gap: 7px;
      cursor: pointer;
    }
    .artist-page-bar {
      display: flex;
      align-items: center;
      justify-content: space-between;
      gap: 8px;
      padding: 4px 2px;
    }
    .artist-bio-card {
      border-radius: 18px;
      background: rgba(8,20,40,0.46);
      border: 1px solid rgba(255,255,255,0.22);
      padding: 13px;
      display: flex;
      flex-direction: column;
      gap: 7px;
    }
    .artist-bio-text {
      margin: 0;
      font-size: 12.5px;
      line-height: 1.55;
      color: rgba(255,255,255,0.84);
      white-space: pre-line;
    }
    .ti-idx {
      width: 20px;
      text-align: right;
      font-size: 11px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      color: rgba(255,255,255,0.58);
      flex-shrink: 0;
    }
    .ti-dur {
      font-size: 11px;
      font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
      color: rgba(255,255,255,0.62);
      flex-shrink: 0;
    }
    .row-heart-btn {
      width: 30px;
      height: 30px;
      border-radius: 999px;
      border: none;
      background: transparent;
      color: rgba(255,255,255,0.62);
      display: inline-flex;
      align-items: center;
      justify-content: center;
      cursor: pointer;
      flex-shrink: 0;
    }
    .row-heart-btn.liked { color: #ff5e7e; }

    .chips {
      display: flex;
      gap: 6px;
      overflow-x: auto;
      flex-shrink: 0;
      padding-bottom: 2px;
      scrollbar-width: none;
    }
    .chips::-webkit-scrollbar { display: none; }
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
      top: max(16px, calc(env(safe-area-inset-top) + 8px));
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
    <div class="views">
      <!-- 1. PLAYER (Calce exacto sin scroll) -->
      <section class="view active" id="view-player">
        <div class="cover-stage" id="coverStage">
          <svg class="cover-fallback" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.6"><path d="M9 18V5l12-2v13"/><circle cx="6" cy="18" r="3"/><circle cx="18" cy="16" r="3"/></svg>
        </div>

        <div class="track-header">
          <div class="track-meta">
            <h1 class="track-title" id="trackTitle">Sin reproducción activa</h1>
            <button type="button" class="track-artist" id="trackArtist">
              <span id="trackArtistText">Elige una canción en Buscar o Biblio</span>
            </button>
            <div class="status-chip">
              <span class="dot-live" id="statusDot"></span>
              <span id="statusLabel">SolarHaze · Audio HD</span>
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
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17 4.5l3 3-3 3M4 11V9.5A2 2 0 0 1 6 7.5h14M7 19.5l-3-3 3-3M20 13v1.5a2 2 0 0 1-2 2H4"/><circle id="repeatOneDot" cx="12" cy="12" r="2.5" fill="currentColor" style="display:none;"/></svg>
          </button>
        </div>
      </section>

      <!-- 2. BUSCAR (Texto + Dictado por Voz en Inglés + Artistas/Canciones/Álbumes) -->
      <section class="view" id="view-search">
        <div class="search-box" id="searchBox">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="#7dd3fc" stroke-width="2.2" style="flex-shrink:0;"><circle cx="10.5" cy="10.5" r="6.5"/><path d="M15.6 15.6L20.5 20.5" stroke-linecap="round"/></svg>
          <input type="text" id="searchInput" placeholder="Buscar canciones o artistas..." autocomplete="off" enterkeyhint="search" />
          <button type="button" class="search-clear-btn hidden" id="btnSearchClear" aria-label="Limpiar búsqueda">
            <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round"><path d="M6 6l12 12M18 6L6 18"/></svg>
          </button>
          <button type="button" class="voice-mic-btn" id="btnVoiceMic" aria-label="Buscar por voz" title="Buscar por voz">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="3" width="6" height="11" rx="3"/><path d="M5 11a7 7 0 0 0 14 0M12 18v3.5M8.5 21.5h7"/></svg>
          </button>
        </div>

        <div class="voice-banner hidden" id="voiceBanner">
          <div class="voice-banner-top">
            <div class="voice-status-row">
              <span class="voice-rec-dot" id="voiceRecDot"></span>
              <span id="voiceStatusText">Escuchando...</span>
            </div>
            <button type="button" class="mini-pill" id="btnVoiceStop">Detener</button>
          </div>
          <div class="voice-interim" id="voiceInterim"></div>
          <div class="voice-actions-row" id="voiceActionsRow"></div>
        </div>

        <div class="chips hidden" id="searchFilterChips" style="margin-top:8px;display:none;">
          <button type="button" class="chip active" data-stab="all" id="chipSearchAll">Todo</button>
          <button type="button" class="chip" data-stab="artists" id="chipSearchArtists">Artistas</button>
          <button type="button" class="chip" data-stab="songs" id="chipSearchSongs">Canciones</button>
          <button type="button" class="chip" data-stab="albums" id="chipSearchAlbums">Álbumes</button>
        </div>

        <div class="scroll-panel" id="searchResults" style="margin-top:10px;">
          <p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;margin-top:28px;">Escribe o toca el micrófono para buscar en tu biblioteca y YouTube Music.</p>
        </div>
      </section>

      <!-- 2B. PERFIL DE ARTISTA (Banner + Avatar circular + Top 30 paginado + Biografía verificada) -->
      <section class="view" id="view-artist">
        <div class="artist-topbar">
          <button type="button" class="back-pill" id="btnArtistBack">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.3" stroke-linecap="round" stroke-linejoin="round"><path d="M15 6l-6 6 6 6"/></svg>
            <span id="lblArtistBack">Volver</span>
          </button>
          <span id="lblArtistProfileTop" style="font-size:11.5px;font-weight:700;color:rgba(255,255,255,0.72);">Perfil de Artista</span>
        </div>
        <div class="scroll-panel" id="artistScroll"></div>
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

    let phoneTrack = null;
    let phoneQueue = [];
    let phoneIdx = -1;
    let phoneLoading = false;
    let phoneShuffle = false;
    let phoneRepeat = 'off'; // 'off' | 'all' | 'one'
    let isConnected = true;
    let favSet = new Set();
    let libCache = null;
    let activeLibTab = 'favorites';
    let lyricMode = 'both'; // 'orig' | 'both' | 'es'
    let lyricCacheKey = '';
    let lyricData = null;
    let lastAutoScrollIdx = -1;
    let manualScrollUntil = 0;
    let isScrubbing = false;
    let activeBgLayer = 0;
    let lastPaletteSig = '';
    let lastCoverColorUrl = '';
    const coverPalCache = new Map();
    let speechRec = null;
    let isListeningVoice = false;
    let voiceCapturedText = '';
    let searchBundle = null;
    let searchFilterTab = 'all';
    let searchReqToken = 0;
    let currentTab = 'player';
    let prevTabBeforeArtist = 'search';
    let artistReqToken = 0;
    let artistViewState = { name: '', browseId: null, loading: false, profile: null, error: null, page: 0 };

    // Auto-detect phone language (ES / EN) and stay in sync with desktop UI & lyrics language
    const I18N = {
      es: {
        pageTitle: 'SolarHaze Móvil',
        modePhone: 'En teléfono',
        modePc: 'Controlar PC',
        noTrack: 'Sin reproducción activa',
        pickTrack: 'Elige una canción en Buscar o Biblio',
        statusOnline: 'SolarHaze · Audio HD',
        reconnecting: 'Reconectando con el servidor...',
        voiceListening: 'Escuchando...',
        shuffleOn: 'Aleatorio activado',
        shuffleOff: 'Aleatorio desactivado',
        repeatOff: 'Repetición desactivada',
        repeatAll: 'Repetir lista',
        repeatOne: 'Repetir canción',
        searchPlaceholder: 'Buscar canciones, artistas o dictar...',
        searchPrompt: 'Escribe o toca el micrófono para buscar en tu biblioteca y YouTube Music.',
        searching: 'Buscando...',
        noResults: 'Sin resultados.',
        searchNoMatch: (q) => 'Sin resultados para "' + q + '"',
        searchClear: 'Limpiar búsqueda',
        onlineSearchErr: 'No se pudo consultar el catálogo online. Tus resultados locales siguen disponibles.',
        retry: 'Reintentar',
        searchAll: 'Todo',
        searchArtists: (n) => 'Artistas (' + n + ')',
        searchSongs: (n) => 'Canciones (' + n + ')',
        searchAlbums: (n) => 'Álbumes (' + n + ')',
        secArtists: 'Artistas',
        secAlbums: 'Álbumes',
        secLocalSongs: (n) => 'En tu biblioteca (' + n + ')',
        secOnlineSongs: (n) => 'Canciones online (' + n + ')',
        artistBadge: 'Artista',
        artistLocalLabel: 'En tu biblioteca',
        voiceListeningEn: 'Escuchando en Inglés (EN)...',
        voiceListeningEs: 'Escuchando en Español (ES)...',
        voiceSpeakPrompt: 'Di el nombre de la canción o artista ahora...',
        voiceStop: 'Detener',
        voiceClose: 'Cerrar',
        voiceNeedHttps: 'El navegador bloquea el micrófono en HTTP. Abre el enlace HTTPS seguro (:5281) para dictar por voz.',
        voiceOpenHttps: 'Abrir HTTPS (:5281)',
        voiceUnsupported: 'Tu navegador móvil no soporta dictado de voz (prueba en Chrome o Safari actualizado).',
        voicePermDenied: 'Permiso de micrófono denegado. Actívalo en el candado del navegador.',
        voiceNoSpeech: 'No se detectó voz. Toca el micrófono e inténtalo de nuevo.',
        voiceErrGeneric: 'Error de reconocimiento de voz. Inténtalo nuevamente.',
        voiceRecognized: (q) => 'Buscando: "' + q + '"',
        voiceTipEn: 'Modo EN (música en inglés)',
        voiceTipEs: 'Modo ES (música en español)',
        artistBack: 'Volver',
        artistProfileLabel: 'Perfil de Artista',
        artistLoading: (name) => 'Cargando perfil de ' + name + '...',
        artistPlayTop: 'Reproducir Top',
        artistShuffle: 'Aleatorio',
        artistPopularSongs: (n) => 'Canciones populares (' + n + ')',
        artistBioHeading: 'Sobre el artista',
        artistBioSource: (src) => 'Fuente: ' + src,
        artistBioOpenSource: 'Ver fuente',
        artistBioMissing: 'No encontramos una biografía verificada para este artista.',
        artistNotFoundTitle: 'Perfil no encontrado',
        artistNotFoundSub: (name) => 'No pudimos verificar un perfil oficial para "' + name + '".',
        artistErrorSub: 'No se pudo cargar el perfil del artista.',
        pageOf: (cur, tot) => 'Página ' + cur + ' de ' + tot,
        prevPage: 'Anterior',
        nextPage: 'Siguiente',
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
        statusOnline: 'SolarHaze · HD Audio',
        reconnecting: 'Reconnecting to server...',
        voiceListening: 'Listening...',
        shuffleOn: 'Shuffle enabled',
        shuffleOff: 'Shuffle disabled',
        repeatOff: 'Repeat off',
        repeatAll: 'Repeat queue',
        repeatOne: 'Repeat track',
        searchPlaceholder: 'Search songs, artists, or dictate...',
        searchPrompt: 'Type or tap the microphone to search your library and YouTube Music.',
        searching: 'Searching...',
        noResults: 'No results.',
        searchNoMatch: (q) => 'No results for "' + q + '"',
        searchClear: 'Clear search',
        onlineSearchErr: 'Online catalog unreachable. Your local library results remain available.',
        retry: 'Retry',
        searchAll: 'All',
        searchArtists: (n) => 'Artists (' + n + ')',
        searchSongs: (n) => 'Songs (' + n + ')',
        searchAlbums: (n) => 'Albums (' + n + ')',
        secArtists: 'Artists',
        secAlbums: 'Albums',
        secLocalSongs: (n) => 'In Your Library (' + n + ')',
        secOnlineSongs: (n) => 'Online Songs (' + n + ')',
        artistBadge: 'Artist',
        artistLocalLabel: 'In your library',
        voiceListeningEn: 'Listening in English (EN)...',
        voiceListeningEs: 'Listening in Spanish (ES)...',
        voiceSpeakPrompt: 'Say the song or artist name now...',
        voiceStop: 'Stop',
        voiceClose: 'Close',
        voiceNeedHttps: 'Browsers block microphone access over plain HTTP. Open the secure HTTPS (:5281) link for voice search.',
        voiceOpenHttps: 'Open HTTPS (:5281)',
        voiceUnsupported: 'Your mobile browser does not support Web Speech dictation (try Chrome or Safari).',
        voicePermDenied: 'Microphone permission denied. Allow microphone access in browser site settings.',
        voiceNoSpeech: 'No speech detected. Tap the microphone and try again.',
        voiceErrGeneric: 'Voice recognition error. Please try again.',
        voiceRecognized: (q) => 'Searching: "' + q + '"',
        voiceTipEn: 'EN mode (English music)',
        voiceTipEs: 'ES mode (Spanish music)',
        artistBack: 'Back',
        artistProfileLabel: 'Artist Profile',
        artistLoading: (name) => 'Loading ' + name + ' profile...',
        artistPlayTop: 'Play Top',
        artistShuffle: 'Shuffle',
        artistPopularSongs: (n) => 'Popular Tracks (' + n + ')',
        artistBioHeading: 'About the Artist',
        artistBioSource: (src) => 'Source: ' + src,
        artistBioOpenSource: 'View source',
        artistBioMissing: 'We could not find a verified biography for this artist.',
        artistNotFoundTitle: 'Profile not found',
        artistNotFoundSub: (name) => 'We could not verify an official profile for "' + name + '".',
        artistErrorSub: 'Could not load the artist profile.',
        pageOf: (cur, tot) => 'Page ' + cur + ' of ' + tot,
        prevPage: 'Previous',
        nextPage: 'Next',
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
      setTxt('lblArtistBack', d.artistBack);
      setTxt('lblArtistProfileTop', d.artistProfileLabel);
      setTxt('btnVoiceStop', isListeningVoice ? d.voiceStop : d.voiceClose);
      const si = document.getElementById('searchInput');
      if (si) si.placeholder = d.searchPlaceholder;
      if (!document.getElementById('searchInput')?.value?.trim()) {
        const sr = document.getElementById('searchResults');
        if (sr && !sr.querySelector('.track-item') && !sr.querySelector('.artist-row')) {
          sr.innerHTML = '<p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;margin-top:28px;">' + d.searchPrompt + '</p>';
        }
      }
      if (searchBundle) renderSearchResults();
      if (artistViewState.name) renderArtistProfile();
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

    function imgSrc(raw) {
      if (!raw) return '';
      if (raw.startsWith('/api/')) return raw + (TOKEN ? (raw.includes('?') ? '&t=' : '?t=') + encodeURIComponent(TOKEN) : '');
      if (/^https?:\/\//i.test(raw)) return '/api/cover?url=' + encodeURIComponent(raw) + (TOKEN ? '&t=' + encodeURIComponent(TOKEN) : '');
      return raw;
    }

    function coverSrc(t) {
      return imgSrc(t && t.cover);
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
      return phoneTrack;
    }

    function renderPlayer() {
      const t = activeTrack();
      const isPlaying = !audio.paused && !audio.ended;
      const isLoading = phoneLoading;
      const curTime = audio.currentTime || 0;
      const dur = audio.duration || t?.duration_seconds || 0;

      const d = L();
      document.getElementById('trackTitle').textContent = t ? t.title : d.noTrack;
      const artistBtn = document.getElementById('trackArtist');
      const artistTxt = document.getElementById('trackArtistText');
      if (t && t.artist) {
        artistTxt.textContent = t.artist;
        artistBtn.classList.add('clickable');
        artistBtn.dataset.artist = t.artist;
        if (!artistBtn.querySelector('.artist-chev')) {
          const chev = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
          chev.setAttribute('class', 'artist-chev');
          chev.setAttribute('width', '13');
          chev.setAttribute('height', '13');
          chev.setAttribute('viewBox', '0 0 24 24');
          chev.setAttribute('fill', 'none');
          chev.setAttribute('stroke', 'currentColor');
          chev.setAttribute('stroke-width', '2.4');
          chev.setAttribute('stroke-linecap', 'round');
          chev.setAttribute('stroke-linejoin', 'round');
          chev.style.flexShrink = '0';
          chev.innerHTML = '<path d="M9 6l6 6-6 6"/>';
          artistBtn.appendChild(chev);
        }
      } else {
        artistTxt.textContent = d.pickTrack;
        artistBtn.classList.remove('clickable');
        artistBtn.dataset.artist = '';
        const chev = artistBtn.querySelector('.artist-chev');
        if (chev) chev.remove();
      }
      const dot = document.getElementById('statusDot');
      dot.classList.toggle('reconnecting', !isConnected);
      document.getElementById('statusLabel').textContent = isConnected ? d.statusOnline : d.reconnecting;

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

      document.getElementById('btnShuffle').classList.toggle('active', phoneShuffle);
      document.getElementById('btnRepeat').classList.toggle('active', phoneRepeat !== 'off');
      const repDot = document.getElementById('repeatOneDot');
      if (repDot) repDot.style.display = phoneRepeat === 'one' ? 'block' : 'none';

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

    // Botón rápido de Letras en el reproductor
    document.getElementById('btnQuickLyrics').onclick = () => {
      activateTab('lyrics');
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

    function playNextPhoneTrack(fromEnded = false) {
      if (fromEnded && phoneRepeat === 'one' && phoneTrack) {
        audio.currentTime = 0;
        audio.play().catch(() => {});
        return;
      }
      const q = phoneQueue;
      if (!q.length) return;
      if (phoneShuffle && q.length > 1) {
        let nextIdx = phoneIdx;
        for (let tries = 0; tries < 6 && nextIdx === phoneIdx; tries++) {
          nextIdx = Math.floor(Math.random() * q.length);
        }
        playOnPhone(q[nextIdx], q, nextIdx, 0);
        return;
      }
      if (phoneIdx + 1 < q.length) {
        playOnPhone(q[phoneIdx + 1], q, phoneIdx + 1, 0);
      } else if (phoneRepeat === 'all') {
        playOnPhone(q[0], q, 0, 0);
      }
    }

    document.getElementById('btnPlay').onclick = async () => {
      if (!phoneTrack) {
        if (libCache && libCache.favorites && libCache.favorites.length) {
          await playOnPhone(libCache.favorites[0], libCache.favorites, 0, 0);
        } else {
          activateTab('library');
        }
        return;
      }
      if (!audio.src) {
        await playOnPhone(phoneTrack, phoneQueue, phoneIdx, 0);
        return;
      }
      if (audio.paused) audio.play().catch(() => {});
      else audio.pause();
      renderPlayer();
    };

    document.getElementById('btnNext').onclick = () => playNextPhoneTrack(false);

    document.getElementById('btnPrev').onclick = () => {
      if (audio.currentTime > 3) { audio.currentTime = 0; return; }
      const q = phoneQueue;
      if (!q.length) return;
      if (phoneIdx > 0) {
        playOnPhone(q[phoneIdx - 1], q, phoneIdx - 1, 0);
      } else if (phoneRepeat === 'all') {
        playOnPhone(q[q.length - 1], q, q.length - 1, 0);
      }
    };

    document.getElementById('btnShuffle').onclick = () => {
      phoneShuffle = !phoneShuffle;
      renderPlayer();
      showToast(phoneShuffle ? L().shuffleOn : L().shuffleOff);
    };

    document.getElementById('btnRepeat').onclick = () => {
      phoneRepeat = phoneRepeat === 'off' ? 'all' : phoneRepeat === 'all' ? 'one' : 'off';
      renderPlayer();
      showToast(phoneRepeat === 'one' ? L().repeatOne : phoneRepeat === 'all' ? L().repeatAll : L().repeatOff);
    };

    // Corazón con sincronización con Favoritos
    document.getElementById('btnHeart').onclick = () => toggleFavoriteTrack(activeTrack());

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
      audio.currentTime = sec;
    });

    audio.addEventListener('timeupdate', () => {
      renderPlayer();
      highlightLyric();
    });
    audio.addEventListener('play', renderPlayer);
    audio.addEventListener('pause', renderPlayer);
    audio.addEventListener('ended', () => playNextPhoneTrack(true));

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
    function activateTab(tab) {
      currentTab = tab;
      document.querySelectorAll('.nav-tab').forEach((b) => b.classList.toggle('active', b.dataset.tab === tab));
      document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-' + tab));
      if (tab === 'library') loadLibrary();
      if (tab === 'lyrics') {
        if (activeTrack()) ensureLyricsLoaded(activeTrack());
        setTimeout(() => highlightLyric(true), 60);
      }
    }

    document.querySelectorAll('.nav-tab').forEach((btn) => {
      btn.onclick = () => activateTab(btn.dataset.tab);
    });

    // Tocar el nombre del artista en el Reproductor abre su Perfil de Artista
    document.getElementById('trackArtist').onclick = () => {
      const name = document.getElementById('trackArtist').dataset.artist;
      if (name) openArtistProfile(name, null);
    };

    document.getElementById('btnArtistBack').onclick = () => {
      activateTab(prevTabBeforeArtist || 'search');
    };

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
            audio.currentTime = ln.time;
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
      return audio.currentTime || 0;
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

    function renderQueue() {
      const q = phoneQueue;
      const wrap = document.getElementById('queueList');
      const cur = activeTrack();
      wrap.innerHTML = '';
      (q || []).slice(0, 12).forEach((tr, idx) => {
        wrap.appendChild(makeTrackRow(tr, q, idx, cur && cur.id === tr.id));
      });
    }

    function primaryArtistName(raw) {
      return String(raw || '').trim();
    }

    function playTrackAndSwitch(tr, list, idx) {
      playOnPhone(tr, list, idx, 0);
      activateTab('player');
    }

    async function toggleFavoriteTrack(tr) {
      if (!tr || !tr.id) return;
      const had = favSet.has(tr.id);
      if (had) favSet.delete(tr.id); else favSet.add(tr.id);
      renderPlayer();
      if (artistViewState.profile) renderArtistProfile();
      try {
        const res = await fetch('/api/favorites/toggle' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : ''), {
          method: 'POST',
          headers: { 'Content-Type': 'application/json', ...authHeaders },
          body: JSON.stringify(tr)
        });
        const data = await res.json();
        if (Array.isArray(data.favorite_ids)) {
          favSet = new Set(data.favorite_ids);
        }
        libCache = null;
        renderPlayer();
        if (artistViewState.profile) renderArtistProfile();
        showToast(data.added ? L().favAdded : L().favRemoved);
      } catch {
        if (had) favSet.add(tr.id); else favSet.delete(tr.id);
        renderPlayer();
        if (artistViewState.profile) renderArtistProfile();
      }
    }

    function makeTrackRow(tr, list, idx, isCur, opts = {}) {
      const row = document.createElement('div');
      row.className = 'track-item' + (isCur ? ' current' : '');
      if (typeof opts.number === 'number') {
        const num = document.createElement('span');
        num.className = 'ti-idx';
        num.textContent = (opts.number < 10 ? '0' : '') + opts.number;
        row.appendChild(num);
      }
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
      meta.appendChild(tt);

      if (opts.showAlbumInstead) {
        const ts = document.createElement('div');
        ts.className = 'ti-sub';
        ts.textContent = tr.album || tr.artist || '';
        meta.appendChild(ts);
      } else if (tr.artist) {
        const artLink = document.createElement('span');
        artLink.className = 'ti-artist-link';
        artLink.textContent = tr.artist;
        artLink.onclick = (ev) => {
          ev.stopPropagation();
          openArtistProfile(primaryArtistName(tr.artist), null);
        };
        meta.appendChild(artLink);
      }
      row.appendChild(th);
      row.appendChild(meta);

      if (opts.showHeart) {
        const liked = Boolean(tr && favSet.has(tr.id));
        const hBtn = document.createElement('button');
        hBtn.type = 'button';
        hBtn.className = 'row-heart-btn' + (liked ? ' liked' : '');
        hBtn.setAttribute('aria-label', 'Favorite');
        hBtn.innerHTML = '<svg width="15" height="15" viewBox="0 0 24 24" fill="' + (liked ? '#ff5e7e' : 'none') + '" stroke="currentColor" stroke-width="2" stroke-linejoin="round"><path d="M12 20.4s-7.4-4.7-7.4-10.1a4.2 4.2 0 0 1 7.4-2.6 4.2 4.2 0 0 1 7.4 2.6c0 5.4-7.4 10.1-7.4 10.1z"/></svg>';
        hBtn.onclick = (ev) => {
          ev.stopPropagation();
          toggleFavoriteTrack(tr);
        };
        row.appendChild(hBtn);
      }

      if (opts.showDuration && tr.duration_seconds > 0) {
        const dur = document.createElement('span');
        dur.className = 'ti-dur';
        dur.textContent = fmt(tr.duration_seconds);
        row.appendChild(dur);
      }

      row.onclick = () => playTrackAndSwitch(tr, list, idx);
      return row;
    }

    function makeArtistRow(artist) {
      const row = document.createElement('div');
      row.className = 'artist-row';
      row.setAttribute('role', 'button');
      row.setAttribute('tabindex', '0');

      const av = document.createElement('div');
      av.className = 'artist-avatar-sm';
      const thumb = imgSrc(artist.thumbnail);
      if (thumb) {
        const img = document.createElement('img');
        img.src = thumb;
        img.loading = 'lazy';
        img.alt = '';
        img.onerror = () => { av.textContent = (artist.name || '?').slice(0, 1).toUpperCase(); };
        av.appendChild(img);
      } else {
        av.textContent = (artist.name || '?').slice(0, 1).toUpperCase();
      }

      const meta = document.createElement('div');
      meta.className = 'ti-meta';
      const nm = document.createElement('div');
      nm.className = 'ti-title';
      nm.textContent = artist.name || '';
      const sub = document.createElement('div');
      sub.className = 'ti-sub';
      const badge = document.createElement('span');
      badge.className = 'artist-tag';
      badge.textContent = L().artistBadge;
      sub.appendChild(badge);
      const extraText = artist.subscribers || (!artist.is_online ? L().artistLocalLabel : '');
      if (extraText) sub.appendChild(document.createTextNode(extraText));
      meta.appendChild(nm);
      meta.appendChild(sub);

      const chev = document.createElement('div');
      chev.style.color = 'rgba(255,255,255,0.62)';
      chev.style.flexShrink = '0';
      chev.innerHTML = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M9 6l6 6-6 6"/></svg>';

      row.appendChild(av);
      row.appendChild(meta);
      row.appendChild(chev);
      row.onclick = () => openArtistProfile(artist.name, artist.browse_id || null);
      return row;
    }

    function makeAlbumRow(alb) {
      const row = document.createElement('div');
      row.className = 'track-item';
      const th = document.createElement('div');
      th.className = 'track-thumb';
      const cov = imgSrc(alb.cover);
      th.innerHTML = cov
        ? '<img src="' + cov + '" loading="lazy" alt="" />'
        : '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="white" stroke-width="1.8"><circle cx="12" cy="12" r="8"/><circle cx="12" cy="12" r="2.2"/></svg>';
      const meta = document.createElement('div');
      meta.className = 'ti-meta';
      const tt = document.createElement('div');
      tt.className = 'ti-title';
      tt.textContent = alb.title || '';
      const ts = document.createElement('div');
      ts.className = 'ti-sub';
      ts.textContent = [alb.artist, alb.year].filter(Boolean).join(' · ');
      meta.appendChild(tt);
      meta.appendChild(ts);
      row.appendChild(th);
      row.appendChild(meta);
      row.onclick = () => {
        const q = [alb.title, alb.artist].filter(Boolean).join(' ').trim();
        if (!q) return;
        const input = document.getElementById('searchInput');
        input.value = q;
        updateSearchClearBtn();
        searchFilterTab = 'songs';
        runMobileSearch(q);
      };
      return row;
    }

    // ==================== PERFIL DE ARTISTA MÓVIL ====================
    async function openArtistProfile(artistName, browseId = null) {
      const cleanName = String(artistName || '').trim();
      if (!cleanName && !browseId) return;
      if (currentTab !== 'artist') {
        prevTabBeforeArtist = currentTab || 'search';
      }
      currentTab = 'artist';
      document.querySelectorAll('.view').forEach((v) => v.classList.toggle('active', v.id === 'view-artist'));

      const token = ++artistReqToken;
      artistViewState = { name: cleanName, browseId, loading: true, profile: null, error: null, page: 0 };
      renderArtistProfile();

      try {
        const p = new URLSearchParams();
        if (cleanName) p.set('name', cleanName);
        if (browseId) p.set('browseId', browseId);
        if (TOKEN) p.set('t', TOKEN);
        const r = await fetch('/api/artist?' + p.toString(), { headers: authHeaders });
        if (!r.ok) throw new Error('HTTP ' + r.status);
        const prof = await r.json();
        if (token !== artistReqToken) return;
        artistViewState = {
          name: prof.name || cleanName,
          browseId: prof.browse_id || browseId,
          loading: false,
          profile: prof,
          error: null,
          page: 0
        };
        renderArtistProfile();
      } catch (err) {
        if (token !== artistReqToken) return;
        artistViewState = { name: cleanName, browseId, loading: false, profile: null, error: String(err), page: 0 };
        renderArtistProfile();
      }
    }

    function renderArtistProfile() {
      const wrap = document.getElementById('artistScroll');
      if (!wrap) return;
      const d = L();
      const st = artistViewState;
      wrap.innerHTML = '';

      if (st.loading) {
        wrap.innerHTML = '<div style="padding:54px 16px;display:flex;flex-direction:column;align-items:center;gap:12px;color:rgba(255,255,255,0.82);"><span class="spinner"></span><span style="font-size:13px;font-weight:700;text-align:center;"></span></div>';
        wrap.querySelector('span:last-child').textContent = d.artistLoading(st.name || '');
        return;
      }

      if (st.error) {
        const box = document.createElement('div');
        box.className = 'glass-card';
        box.style.textAlign = 'center';
        box.style.padding = '28px 16px';
        const p = document.createElement('p');
        p.style.margin = '0 0 12px';
        p.style.fontSize = '13px';
        p.style.color = '#fda4af';
        p.textContent = d.artistErrorSub;
        const btn = document.createElement('button');
        btn.type = 'button';
        btn.className = 'mini-pill active';
        btn.textContent = d.retry;
        btn.onclick = () => openArtistProfile(st.name, st.browseId);
        box.appendChild(p);
        box.appendChild(btn);
        wrap.appendChild(box);
        return;
      }

      const prof = st.profile;
      if (!prof || prof.not_found) {
        const box = document.createElement('div');
        box.className = 'glass-card';
        box.style.textAlign = 'center';
        box.style.padding = '30px 16px';
        const h = document.createElement('p');
        h.style.margin = '0 0 6px';
        h.style.fontSize = '16px';
        h.style.fontWeight = '900';
        h.textContent = d.artistNotFoundTitle;
        const p = document.createElement('p');
        p.style.margin = '0';
        p.style.fontSize = '12.5px';
        p.style.color = 'rgba(255,255,255,0.72)';
        p.textContent = d.artistNotFoundSub(st.name || '');
        box.appendChild(h);
        box.appendChild(p);
        wrap.appendChild(box);
        return;
      }

      const displayName = prof.name || st.name || '';
      const songs = (prof.songs || []).slice(0, 30);

      // 1. Hero Banner + Circular Avatar
      const hero = document.createElement('div');
      hero.className = 'artist-hero';
      const bannerUrl = imgSrc(prof.banner || prof.avatar);
      if (bannerUrl) {
        const bImg = document.createElement('img');
        bImg.className = 'artist-banner-img';
        bImg.src = bannerUrl;
        bImg.alt = '';
        bImg.onerror = () => bImg.remove();
        hero.appendChild(bImg);
      }
      const scrim = document.createElement('div');
      scrim.className = 'artist-hero-scrim';
      hero.appendChild(scrim);

      const inner = document.createElement('div');
      inner.className = 'artist-hero-inner';
      const avLg = document.createElement('div');
      avLg.className = 'artist-avatar-lg';
      const avUrl = imgSrc(prof.avatar);
      if (avUrl) {
        const aImg = document.createElement('img');
        aImg.src = avUrl;
        aImg.alt = '';
        aImg.onerror = () => { avLg.textContent = displayName.slice(0, 1).toUpperCase(); };
        avLg.appendChild(aImg);
      } else {
        avLg.textContent = displayName.slice(0, 1).toUpperCase();
      }

      const hMeta = document.createElement('div');
      hMeta.className = 'artist-hero-meta';
      const stamp = document.createElement('span');
      stamp.className = 'artist-tag';
      stamp.textContent = d.artistBadge;
      const h2 = document.createElement('h2');
      h2.className = 'artist-name-h';
      h2.textContent = displayName;
      hMeta.appendChild(stamp);
      hMeta.appendChild(h2);
      const subParts = [];
      if (prof.listeners) subParts.push(prof.listeners);
      if (Array.isArray(prof.genres) && prof.genres.length) subParts.push(prof.genres.slice(0, 3).join(' · '));
      if (subParts.length) {
        const sm = document.createElement('div');
        sm.className = 'artist-sub-meta';
        sm.textContent = subParts.join(' · ');
        hMeta.appendChild(sm);
      }
      inner.appendChild(avLg);
      inner.appendChild(hMeta);
      hero.appendChild(inner);
      wrap.appendChild(hero);

      // 2. Action buttons (Play Top + Shuffle)
      if (songs.length) {
        const acts = document.createElement('div');
        acts.className = 'artist-actions';

        const playBtn = document.createElement('button');
        playBtn.type = 'button';
        playBtn.className = 'artist-play-btn';
        playBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor">' + PLAY_SVG + '</svg><span></span>';
        playBtn.querySelector('span').textContent = d.artistPlayTop;
        playBtn.onclick = () => playTrackAndSwitch(songs[0], songs, 0);

        const shufBtn = document.createElement('button');
        shufBtn.type = 'button';
        shufBtn.className = 'artist-shuf-btn';
        shufBtn.innerHTML = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 7.5h3.6c1.2 0 2.2.6 2.9 1.6l3.4 5.8c.7 1 1.8 1.6 3 1.6H20m0 0l-2.6-2.6M20 16.5l-2.6 2.6M20 7.5h-3.4c-1.2 0-2.2.6-2.9 1.6l-3.4 5.8c-.7 1-1.8 1.6-3 1.6H3.5M20 7.5l-2.6-2.6M20 7.5l-2.6 2.6"/></svg><span></span>';
        shufBtn.querySelector('span').textContent = d.artistShuffle;
        shufBtn.onclick = () => {
          const shuffled = [...songs].sort(() => Math.random() - 0.5);
          playTrackAndSwitch(shuffled[0], shuffled, 0);
        };

        acts.appendChild(playBtn);
        acts.appendChild(shufBtn);
        wrap.appendChild(acts);

        // 3. Popular Tracks (up to 30, paginated 10/page)
        const PAGE_SIZE = 10;
        const totalPages = Math.max(1, Math.ceil(songs.length / PAGE_SIZE));
        const safePage = Math.min(st.page || 0, totalPages - 1);
        const pageSongs = songs.slice(safePage * PAGE_SIZE, (safePage + 1) * PAGE_SIZE);

        const sec = document.createElement('div');
        sec.className = 'sec-title';
        sec.textContent = d.artistPopularSongs(songs.length);
        wrap.appendChild(sec);

        const cur = activeTrack();
        pageSongs.forEach((tr, i) => {
          const globalIdx = safePage * PAGE_SIZE + i;
          wrap.appendChild(makeTrackRow(tr, songs, globalIdx, cur && cur.id === tr.id, {
            number: globalIdx + 1,
            showAlbumInstead: true,
            showHeart: true,
            showDuration: true
          }));
        });

        if (totalPages > 1) {
          const pBar = document.createElement('div');
          pBar.className = 'artist-page-bar';
          const prevB = document.createElement('button');
          prevB.type = 'button';
          prevB.className = 'mini-pill';
          prevB.textContent = d.prevPage;
          prevB.disabled = safePage === 0;
          prevB.style.opacity = safePage === 0 ? '0.42' : '1';
          prevB.onclick = () => {
            artistViewState.page = Math.max(0, safePage - 1);
            renderArtistProfile();
            wrap.scrollTo({ top: 0, behavior: 'smooth' });
          };
          const pLbl = document.createElement('span');
          pLbl.style.fontSize = '11.5px';
          pLbl.style.fontWeight = '700';
          pLbl.style.color = 'rgba(255,255,255,0.76)';
          pLbl.textContent = d.pageOf(safePage + 1, totalPages);
          const nextB = document.createElement('button');
          nextB.type = 'button';
          nextB.className = 'mini-pill';
          nextB.textContent = d.nextPage;
          nextB.disabled = safePage >= totalPages - 1;
          nextB.style.opacity = safePage >= totalPages - 1 ? '0.42' : '1';
          nextB.onclick = () => {
            artistViewState.page = Math.min(totalPages - 1, safePage + 1);
            renderArtistProfile();
            wrap.scrollTo({ top: 0, behavior: 'smooth' });
          };
          pBar.appendChild(prevB);
          pBar.appendChild(pLbl);
          pBar.appendChild(nextB);
          wrap.appendChild(pBar);
        }
      }

      // 4. Verified Bio Card
      const bioCard = document.createElement('div');
      bioCard.className = 'artist-bio-card';
      const bioHead = document.createElement('div');
      bioHead.style.display = 'flex';
      bioHead.style.alignItems = 'center';
      bioHead.style.justifyContent = 'space-between';
      bioHead.style.gap = '8px';
      bioHead.style.flexWrap = 'wrap';
      const bhTitle = document.createElement('span');
      bhTitle.className = 'sec-title';
      bhTitle.style.margin = '0';
      bhTitle.textContent = d.artistBioHeading;
      bioHead.appendChild(bhTitle);
      if (prof.bio_source) {
        const srcSpan = document.createElement('span');
        srcSpan.style.fontSize = '10.5px';
        srcSpan.style.color = 'rgba(255,255,255,0.65)';
        srcSpan.textContent = d.artistBioSource(prof.bio_source);
        bioHead.appendChild(srcSpan);
      }
      bioCard.appendChild(bioHead);

      const bioP = document.createElement('p');
      bioP.className = 'artist-bio-text';
      bioP.textContent = prof.bio || d.artistBioMissing;
      bioCard.appendChild(bioP);

      if (prof.bio_url && /^https?:\/\//i.test(prof.bio_url)) {
        const link = document.createElement('a');
        link.href = prof.bio_url;
        link.target = '_blank';
        link.rel = 'noopener noreferrer';
        link.className = 'mini-pill';
        link.style.alignSelf = 'flex-start';
        link.textContent = d.artistBioOpenSource;
        bioCard.appendChild(link);
      }
      wrap.appendChild(bioCard);
    }

    // ==================== BÚSQUEDA HÍBRIDA + VOZ (EN / ES) ====================
    let searchTimer = null;
    const searchInputEl = document.getElementById('searchInput');
    const searchClearBtn = document.getElementById('btnSearchClear');
    const searchFilterChips = document.getElementById('searchFilterChips');

    function updateSearchClearBtn() {
      const hasText = Boolean(searchInputEl.value && searchInputEl.value.trim().length > 0);
      searchClearBtn.classList.toggle('hidden', !hasText);
    }

    function clearMobileSearch() {
      clearTimeout(searchTimer);
      searchReqToken++;
      searchInputEl.value = '';
      searchBundle = null;
      searchFilterTab = 'all';
      updateSearchClearBtn();
      searchFilterChips.style.display = 'none';
      document.getElementById('searchResults').innerHTML =
        '<p style="text-align:center;color:rgba(255,255,255,0.62);font-size:13px;margin-top:28px;">' + L().searchPrompt + '</p>';
    }

    searchClearBtn.onclick = () => {
      clearMobileSearch();
      searchInputEl.focus();
    };

    document.querySelectorAll('#searchFilterChips .chip').forEach((ch) => {
      ch.onclick = () => {
        searchFilterTab = ch.dataset.stab;
        document.querySelectorAll('#searchFilterChips .chip').forEach((x) => x.classList.toggle('active', x === ch));
        renderSearchResults();
      };
    });

    async function runMobileSearch(rawQuery) {
      const q = String(rawQuery || '').trim();
      updateSearchClearBtn();
      if (!q) {
        clearMobileSearch();
        return;
      }
      const token = ++searchReqToken;
      const box = document.getElementById('searchResults');
      box.innerHTML = '<div style="padding:28px 0;display:flex;flex-direction:column;align-items:center;gap:10px;color:rgba(255,255,255,0.74);font-size:13px;"><span class="spinner"></span><span>' + L().searching + '</span></div>';
      try {
        const r = await fetch('/api/search?q=' + encodeURIComponent(q) + (TOKEN ? '&t=' + encodeURIComponent(TOKEN) : ''), { headers: authHeaders });
        if (!r.ok) throw new Error('HTTP ' + r.status);
        const data = await r.json();
        if (token !== searchReqToken) return;
        searchBundle = {
          query: q,
          local_tracks: Array.isArray(data.local_tracks) ? data.local_tracks : [],
          online_tracks: Array.isArray(data.online_tracks) ? data.online_tracks : [],
          online_artists: Array.isArray(data.online_artists) ? data.online_artists : [],
          online_albums: Array.isArray(data.online_albums) ? data.online_albums : [],
          online_error: data.online_error || null
        };
        renderSearchResults();
      } catch {
        if (token !== searchReqToken) return;
        searchBundle = null;
        searchFilterChips.style.display = 'none';
        box.innerHTML = '<p style="text-align:center;color:#fda4af;font-size:13px;margin-top:20px;">' + L().connError + '</p>';
      }
    }

    function renderSearchResults() {
      const box = document.getElementById('searchResults');
      if (!searchBundle) return;
      const d = L();
      const localTracks = searchBundle.local_tracks || [];
      const onlineTracks = searchBundle.online_tracks || [];
      const artists = searchBundle.online_artists || [];
      const albums = searchBundle.online_albums || [];
      const totalSongs = localTracks.length + onlineTracks.length;

      // Actualizar chips de filtro
      searchFilterChips.style.display = 'flex';
      document.getElementById('chipSearchAll').textContent = d.searchAll;
      document.getElementById('chipSearchArtists').textContent = d.searchArtists(artists.length);
      document.getElementById('chipSearchSongs').textContent = d.searchSongs(totalSongs);
      document.getElementById('chipSearchAlbums').textContent = d.searchAlbums(albums.length);
      document.querySelectorAll('#searchFilterChips .chip').forEach((x) => {
        x.classList.toggle('active', x.dataset.stab === searchFilterTab);
      });

      box.innerHTML = '';

      if (searchBundle.online_error) {
        const errCard = document.createElement('div');
        errCard.className = 'glass-card';
        errCard.style.borderColor = 'rgba(251,191,36,0.45)';
        errCard.style.display = 'flex';
        errCard.style.alignItems = 'center';
        errCard.style.justifyContent = 'space-between';
        errCard.style.gap = '10px';
        const errTxt = document.createElement('span');
        errTxt.style.fontSize = '12px';
        errTxt.style.color = '#fde68a';
        errTxt.textContent = d.onlineSearchErr;
        const retryBtn = document.createElement('button');
        retryBtn.type = 'button';
        retryBtn.className = 'mini-pill';
        retryBtn.textContent = d.retry;
        retryBtn.onclick = () => runMobileSearch(searchBundle.query);
        errCard.appendChild(errTxt);
        errCard.appendChild(retryBtn);
        box.appendChild(errCard);
      }

      const showArtists = (searchFilterTab === 'all' || searchFilterTab === 'artists') && artists.length > 0;
      const showSongs = (searchFilterTab === 'all' || searchFilterTab === 'songs') && totalSongs > 0;
      const showAlbums = (searchFilterTab === 'all' || searchFilterTab === 'albums') && albums.length > 0;
      const cur = activeTrack();

      if (showArtists) {
        const h = document.createElement('div');
        h.className = 'sec-title';
        h.textContent = d.secArtists;
        box.appendChild(h);
        const slice = searchFilterTab === 'all' ? artists.slice(0, 5) : artists;
        slice.forEach((a) => box.appendChild(makeArtistRow(a)));
      }

      if (showSongs && localTracks.length > 0) {
        const h = document.createElement('div');
        h.className = 'sec-title';
        h.textContent = d.secLocalSongs(localTracks.length);
        box.appendChild(h);
        localTracks.forEach((tr, i) => box.appendChild(makeTrackRow(tr, localTracks, i, cur && cur.id === tr.id)));
      }

      if (showSongs && onlineTracks.length > 0) {
        const h = document.createElement('div');
        h.className = 'sec-title';
        h.textContent = d.secOnlineSongs(onlineTracks.length);
        box.appendChild(h);
        onlineTracks.forEach((tr, i) => box.appendChild(makeTrackRow(tr, onlineTracks, i, cur && cur.id === tr.id)));
      }

      if (showAlbums) {
        const h = document.createElement('div');
        h.className = 'sec-title';
        h.textContent = d.secAlbums;
        box.appendChild(h);
        const slice = searchFilterTab === 'all' ? albums.slice(0, 6) : albums;
        slice.forEach((al) => box.appendChild(makeAlbumRow(al)));
      }

      if (!showArtists && !showSongs && !showAlbums) {
        const empty = document.createElement('div');
        empty.style.textAlign = 'center';
        empty.style.padding = '28px 12px';
        const p = document.createElement('p');
        p.style.margin = '0 0 10px';
        p.style.fontSize = '13px';
        p.style.color = 'rgba(255,255,255,0.68)';
        p.textContent = d.searchNoMatch(searchBundle.query || '');
        const clr = document.createElement('button');
        clr.type = 'button';
        clr.className = 'mini-pill';
        clr.textContent = d.searchClear;
        clr.onclick = clearMobileSearch;
        empty.appendChild(p);
        empty.appendChild(clr);
        box.appendChild(empty);
      }
    }

    searchInputEl.addEventListener('input', (e) => {
      const q = e.target.value.trim();
      updateSearchClearBtn();
      clearTimeout(searchTimer);
      if (!q) {
        clearMobileSearch();
        return;
      }
      searchTimer = setTimeout(() => runMobileSearch(q), 320);
    });
    searchInputEl.addEventListener('keydown', (e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        clearTimeout(searchTimer);
        searchInputEl.blur();
        runMobileSearch(searchInputEl.value);
      }
    });

    // Dictado por Voz (Web Speech API configurado en inglés en-US para reconocer música y artistas)
    const btnVoiceMic = document.getElementById('btnVoiceMic');
    const voiceBanner = document.getElementById('voiceBanner');
    const voiceStatusText = document.getElementById('voiceStatusText');
    const voiceInterimEl = document.getElementById('voiceInterim');
    const voiceActionsRow = document.getElementById('voiceActionsRow');
    const voiceRecDot = document.getElementById('voiceRecDot');
    const searchBoxEl = document.getElementById('searchBox');

    function showVoiceNotice(message, actionsHtml = null) {
      voiceBanner.classList.remove('hidden');
      voiceBanner.classList.add('info-mode');
      voiceRecDot.style.display = 'none';
      voiceStatusText.textContent = L().navSearch;
      voiceInterimEl.textContent = message;
      document.getElementById('btnVoiceStop').textContent = L().voiceClose;
      voiceActionsRow.innerHTML = '';
      if (actionsHtml) voiceActionsRow.appendChild(actionsHtml);
    }

    function hideVoiceBanner() {
      voiceBanner.classList.add('hidden');
      voiceBanner.classList.remove('info-mode');
      voiceInterimEl.textContent = '';
      voiceActionsRow.innerHTML = '';
    }

    function stopVoiceRecognition(silent = false) {
      isListeningVoice = false;
      btnVoiceMic.classList.remove('listening');
      searchBoxEl.classList.remove('voice-active');
      if (speechRec) {
        const r = speechRec;
        speechRec = null;
        try { r.onresult = null; r.onerror = null; r.onend = null; r.abort(); } catch {}
      }
      if (!silent) hideVoiceBanner();
    }

    function startVoiceRecognition() {
      const d = L();
      if (!window.isSecureContext) {
        const link = document.createElement('a');
        link.className = 'mini-pill active';
        link.href = 'https://' + location.hostname + ':5281/' + (TOKEN ? '?t=' + encodeURIComponent(TOKEN) : '');
        link.textContent = d.voiceOpenHttps;
        showVoiceNotice(d.voiceNeedHttps, link);
        return;
      }
      const SR = window.SpeechRecognition || window.webkitSpeechRecognition;
      if (!SR) {
        showVoiceNotice(d.voiceUnsupported);
        return;
      }
      if (isListeningVoice) {
        stopVoiceRecognition(false);
        return;
      }

      voiceCapturedText = '';
      isListeningVoice = true;
      btnVoiceMic.classList.add('listening');
      searchBoxEl.classList.add('voice-active');
      voiceBanner.classList.remove('hidden', 'info-mode');
      voiceRecDot.style.display = 'inline-block';
      voiceStatusText.textContent = d.voiceListening;
      voiceInterimEl.textContent = d.voiceSpeakPrompt;
      document.getElementById('btnVoiceStop').textContent = d.voiceStop;
      voiceActionsRow.innerHTML = '';

      const rec = new SR();
      speechRec = rec;
      rec.lang = 'en-US';
      rec.interimResults = true;
      rec.maxAlternatives = 3;
      rec.continuous = false;

      let committed = false;
      const commitTranscript = (txt) => {
        const clean = String(txt || '').trim();
        if (!clean || committed) return;
        committed = true;
        stopVoiceRecognition(false);
        searchInputEl.value = clean;
        updateSearchClearBtn();
        searchFilterTab = 'all';
        showToast(L().voiceRecognized(clean));
        runMobileSearch(clean);
      };

      rec.onresult = (ev) => {
        let finalStr = '';
        let interimStr = '';
        for (let i = ev.resultIndex; i < ev.results.length; i++) {
          const res = ev.results[i];
          const text = (res[0] && res[0].transcript) ? res[0].transcript : '';
          if (res.isFinal) finalStr += text + ' ';
          else interimStr += text + ' ';
        }
        const live = (finalStr || interimStr).trim();
        if (live) {
          voiceCapturedText = live;
          voiceInterimEl.textContent = '"' + live + '"';
          searchInputEl.value = live;
          updateSearchClearBtn();
        }
        if (finalStr.trim()) {
          commitTranscript(finalStr.trim());
        }
      };

      rec.onerror = (ev) => {
        const code = ev && ev.error ? ev.error : '';
        stopVoiceRecognition(true);
        if (code === 'not-allowed' || code === 'service-not-allowed') {
          showVoiceNotice(L().voicePermDenied);
        } else if (code === 'no-speech') {
          showVoiceNotice(L().voiceNoSpeech);
        } else if (code === 'aborted') {
          hideVoiceBanner();
        } else {
          showVoiceNotice(L().voiceErrGeneric);
        }
      };

      rec.onend = () => {
        if (!committed && voiceCapturedText.trim()) {
          commitTranscript(voiceCapturedText.trim());
        } else if (isListeningVoice) {
          stopVoiceRecognition(false);
        }
      };

      try {
        rec.start();
      } catch {
        stopVoiceRecognition(true);
        showVoiceNotice(L().voiceErrGeneric);
      }
    }

    btnVoiceMic.onclick = () => {
      if (isListeningVoice) stopVoiceRecognition(false);
      else startVoiceRecognition();
    };
    document.getElementById('btnVoiceStop').onclick = () => {
      if (isListeningVoice) stopVoiceRecognition(false);
      else hideVoiceBanner();
    };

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
      renderPlayer();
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
