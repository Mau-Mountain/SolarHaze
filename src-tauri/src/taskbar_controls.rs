//! Botones nativos de miniatura en la barra de tareas de Windows 10/11 (ITaskbarList3)
//! + Gestión robusta de minimizado, restauración y foco en 1 clic (sin re-entrancia RefCell ni panics FFI).
//! Muestra 4 controles al pasar el ratón sobre SolarHaze en la barra de tareas (igual que Spotify):
//! [ Favorito ♡/♥ ]  [ Anterior ⏮ ]  [ Reproducir/Pausar ▶/⏸ ]  [ Siguiente ⏭ ]

use crate::logger::DiagLogger;
use crate::single_instance;
use std::sync::Arc;
use tauri::AppHandle;

#[cfg(windows)]
mod imp {
    use super::*;
    use serde_json::json;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use tauri::{Emitter, Manager};
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP, HDC,
    };
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, RemoveWindowSubclass, SetWindowSubclass, TaskbarList,
        THBF_DISABLED, THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, CreateIconIndirect, DestroyIcon, GetForegroundWindow, GetWindowLongPtrW,
        GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, RegisterWindowMessageW,
        SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow, GWL_STYLE, HICON,
        HTERROR, HWND_NOTOPMOST, HWND_TOPMOST, ICONINFO, SC_MINIMIZE, SC_RESTORE,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
        SW_RESTORE, SW_SHOW, WA_INACTIVE, WM_ACTIVATE, WM_COMMAND, WM_MENUCHAR, WM_NCDESTROY,
        WM_SETCURSOR, WM_SYSCOMMAND, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_SYSMENU,
    };

    const SUBCLASS_ID: usize = 0x5348_5442; // "SHTB"
    const BTN_FAVORITE: u32 = 1;
    const BTN_PREV: u32 = 2;
    const BTN_PLAY_PAUSE: u32 = 3;
    const BTN_NEXT: u32 = 4;

    // IDs de mensajes registrados en atómicos puros: thumbar_subclass_proc NUNCA necesita tocar RefCell en cada mensaje!
    static TB_CREATED_MSG: AtomicU32 = AtomicU32::new(0);
    static WAKE_MSG: AtomicU32 = AtomicU32::new(0);
    static IN_RESTORE: AtomicBool = AtomicBool::new(false);
    static IN_SYNC_BUTTONS: AtomicBool = AtomicBool::new(false);

    struct ThumbIcons {
        heart_outline: HICON,
        heart_filled: HICON,
        prev: HICON,
        play: HICON,
        pause: HICON,
        next: HICON,
    }

    impl Drop for ThumbIcons {
        fn drop(&mut self) {
            unsafe {
                let _ = DestroyIcon(self.heart_outline);
                let _ = DestroyIcon(self.heart_filled);
                let _ = DestroyIcon(self.prev);
                let _ = DestroyIcon(self.play);
                let _ = DestroyIcon(self.pause);
                let _ = DestroyIcon(self.next);
            }
        }
    }

    struct TaskbarUiState {
        hwnd: HWND,
        taskbar: ITaskbarList3,
        buttons_added: bool,
        icons: ThumbIcons,
        app: AppHandle,
        logger: Arc<DiagLogger>,
        is_playing: bool,
        is_favorite: bool,
        has_track: bool,
    }

    thread_local! {
        static TASKBAR_STATE: RefCell<Option<TaskbarUiState>> = const { RefCell::new(None) };
    }

    pub fn init(app: AppHandle, logger: Arc<DiagLogger>) {
        let app_for_main = app.clone();
        let logger_for_main = logger.clone();
        let _ = app.run_on_main_thread(move || {
            let Some(win) = app_for_main.get_webview_window("main") else {
                logger_for_main.warn("taskbar", "Ventana principal no encontrada para ThumbBar", None);
                return;
            };
            let raw_hwnd = match win.hwnd() {
                Ok(h) => HWND(h.0 as *mut c_void),
                Err(e) => {
                    logger_for_main.warn(
                        "taskbar",
                        "No se pudo obtener HWND principal",
                        Some(e.to_string()),
                    );
                    return;
                }
            };

            // Guardar HWND+PID para que cualquier intento de abrir otra instancia enfoque ésta al instante
            single_instance::register_main_hwnd(raw_hwnd.0 as isize);

            // Asegurar flags Win32 WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_SYSMENU (sin barra de título)
            // para que un solo clic en la barra de tareas de Windows 11 siempre minimice/restaure bien.
            unsafe {
                let cur_style = GetWindowLongPtrW(raw_hwnd, GWL_STYLE);
                let needed = (WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0 | WS_SYSMENU.0) as isize;
                if (cur_style & needed) != needed {
                    SetWindowLongPtrW(raw_hwnd, GWL_STYLE, cur_style | needed);
                    let _ = SetWindowPos(
                        raw_hwnd,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                    );
                }
            }

            let taskbar: ITaskbarList3 =
                match unsafe { CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) } {
                    Ok(tb) => tb,
                    Err(e) => {
                        logger_for_main.warn(
                            "taskbar",
                            "No se pudo crear ITaskbarList3",
                            Some(e.to_string()),
                        );
                        return;
                    }
                };

            if let Err(e) = unsafe { taskbar.HrInit() } {
                logger_for_main.warn("taskbar", "ITaskbarList3::HrInit falló", Some(e.to_string()));
                return;
            }

            let icons = match build_all_icons() {
                Ok(ic) => ic,
                Err(e) => {
                    logger_for_main.warn("taskbar", "No se pudieron crear íconos ThumbBar", Some(e));
                    return;
                }
            };

            let tb_created_msg = unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) };
            let wake_msg = single_instance::wake_message_id();
            TB_CREATED_MSG.store(tb_created_msg, Ordering::Relaxed);
            WAKE_MSG.store(wake_msg, Ordering::Relaxed);

            let state = TaskbarUiState {
                hwnd: raw_hwnd,
                taskbar,
                buttons_added: false,
                icons,
                app: app_for_main.clone(),
                logger: logger_for_main.clone(),
                is_playing: false,
                is_favorite: false,
                has_track: false,
            };

            TASKBAR_STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    *slot = Some(state);
                }
            });

            let installed = unsafe {
                SetWindowSubclass(raw_hwnd, Some(thumbar_subclass_proc), SUBCLASS_ID, 0).as_bool()
            };
            if !installed {
                logger_for_main.warn("taskbar", "SetWindowSubclass devolvió false", None);
            }

            // Registrar los 4 botones FUERA de cualquier préstamo RefCell
            sync_buttons_safe();

            // Reintento único a los 550 ms por si TaskbarButtonCreated llegó justo al mostrar la ventana
            let app_retry = app_for_main.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(std::time::Duration::from_millis(550)).await;
                let _ = app_retry.run_on_main_thread(|| {
                    let already_added = TASKBAR_STATE.with(|cell| {
                        cell.try_borrow()
                            .ok()
                            .and_then(|s| s.as_ref().map(|st| st.buttons_added))
                            .unwrap_or(true)
                    });
                    if !already_added {
                        sync_buttons_safe();
                    }
                });
            });
        });
    }

    pub fn update_state(app: &AppHandle, is_playing: bool, is_favorite: bool, has_track: bool) {
        let _ = app.run_on_main_thread(move || {
            let needs_sync = TASKBAR_STATE.with(|cell| {
                let Ok(mut slot) = cell.try_borrow_mut() else {
                    return false;
                };
                let Some(ref mut st) = *slot else {
                    return false;
                };
                if st.is_playing == is_playing
                    && st.is_favorite == is_favorite
                    && st.has_track == has_track
                    && st.buttons_added
                {
                    return false;
                }
                st.is_playing = is_playing;
                st.is_favorite = is_favorite;
                st.has_track = has_track;
                true
            });
            if needs_sync {
                // IMPORTANTE: sync_buttons_safe se llama SIN mantener préstamo de RefCell
                // porque COM ThumbBarUpdateButtons bombea el bucle de mensajes STA en Windows.
                sync_buttons_safe();
            }
        });
    }

    pub fn focus_main(app: &AppHandle) {
        let app_clone = app.clone();
        let _ = app.run_on_main_thread(move || {
            let hwnd_opt = TASKBAR_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|s| s.as_ref().map(|st| st.hwnd))
            });
            let target = hwnd_opt.or_else(|| {
                app_clone
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| HWND(h.0 as *mut c_void))
            });
            if let Some(hwnd) = target {
                unsafe {
                    force_restore_and_focus(hwnd);
                }
            }
        });
    }

    pub fn minimize_clean(app: &AppHandle) {
        let app_clone = app.clone();
        let _ = app.run_on_main_thread(move || {
            let hwnd_opt = TASKBAR_STATE.with(|cell| {
                cell.try_borrow()
                    .ok()
                    .and_then(|s| s.as_ref().map(|st| st.hwnd))
            });
            let target = hwnd_opt.or_else(|| {
                app_clone
                    .get_webview_window("main")
                    .and_then(|w| w.hwnd().ok())
                    .map(|h| HWND(h.0 as *mut c_void))
            });
            if let Some(hwnd) = target {
                unsafe {
                    let _ = PostMessageW(
                        Some(hwnd),
                        WM_SYSCOMMAND,
                        WPARAM(SC_MINIMIZE as usize),
                        LPARAM(0),
                    );
                }
            }
        });
    }

    /// Trae SolarHaze al frente limpiamente sin provocar pitidos de Windows ni secuestrar colas de Explorer.
    /// 1) Desminimiza si estaba icónico y prueba SetForegroundWindow nativo (funciona directo con AllowSetForegroundWindow).
    /// 2) Solo si Windows aún no puso SolarHaze en primer plano, hace un salto silencioso de Z-order con SWP_NOACTIVATE.
    unsafe fn force_restore_and_focus(hwnd: HWND) {
        if IN_RESTORE
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        if !IsWindowVisible(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_SHOW);
        }
        if IsIconic(hwnd).as_bool() {
            let _ = ShowWindow(hwnd, SW_RESTORE);
        }

        // Intento nativo limpio (sin AttachThreadInput ni pelea con Shell_TrayWnd)
        let _ = BringWindowToTop(hwnd);
        let got_fg = SetForegroundWindow(hwnd).as_bool();

        if !got_fg || GetForegroundWindow() != hwnd {
            // Respaldo silencioso de Z-order (SWP_NOACTIVATE evita disparos duplicados de WM_ACTIVATE/beeps)
            let z_flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, z_flags);
            let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, z_flags);

            let fg = GetForegroundWindow();
            let cur_tid = GetCurrentThreadId();
            let fg_tid = if !fg.0.is_null() && fg != hwnd {
                GetWindowThreadProcessId(fg, None)
            } else {
                0
            };
            let attached = fg_tid != 0
                && fg_tid != cur_tid
                && AttachThreadInput(fg_tid, cur_tid, true).as_bool();
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
            if attached {
                let _ = AttachThreadInput(fg_tid, cur_tid, false);
            }
        }

        IN_RESTORE.store(false, Ordering::SeqCst);
    }

    /// Sincroniza los 4 botones con explorer.exe SIN sostener ningún préstamo RefCell durante llamadas COM.
    fn sync_buttons_safe() {
        if IN_SYNC_BUTTONS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        // 1. Clonar snapshot mínimo dentro de try_borrow() y soltarlo de inmediato
        let snapshot = TASKBAR_STATE.with(|cell| {
            let Ok(guard) = cell.try_borrow() else {
                return None;
            };
            let st = guard.as_ref()?;
            Some((
                st.hwnd,
                st.taskbar.clone(),
                st.buttons_added,
                build_buttons(st),
                st.logger.clone(),
            ))
        });

        // 2. Ejecutar la llamada COM a explorer.exe completamente FUERA del RefCell
        if let Some((hwnd, taskbar, was_added, buttons, logger)) = snapshot {
            let mut now_added = was_added;
            let mut just_added = false;

            unsafe {
                if !was_added {
                    if taskbar.ThumbBarAddButtons(hwnd, &buttons).is_ok() {
                        now_added = true;
                        just_added = true;
                    }
                } else if taskbar.ThumbBarUpdateButtons(hwnd, &buttons).is_err() {
                    if taskbar.ThumbBarAddButtons(hwnd, &buttons).is_ok() {
                        now_added = true;
                    }
                }
            }

            // 3. Guardar el nuevo estado de forma segura
            if now_added != was_added {
                TASKBAR_STATE.with(|cell| {
                    if let Ok(mut slot) = cell.try_borrow_mut() {
                        if let Some(ref mut st) = *slot {
                            st.buttons_added = now_added;
                        }
                    }
                });
            }
            if just_added {
                logger.info(
                    "taskbar",
                    "Controles en miniatura de la barra de tareas activos (4 botones)",
                );
            }
        }

        IN_SYNC_BUTTONS.store(false, Ordering::SeqCst);
    }

    fn build_buttons(st: &TaskbarUiState) -> [THUMBBUTTON; 4] {
        let fav_icon = if st.is_favorite {
            st.icons.heart_filled
        } else {
            st.icons.heart_outline
        };
        let fav_tip = if st.is_favorite {
            "Quitar de favoritos"
        } else {
            "Añadir a favoritos"
        };
        let fav_flags = if st.has_track {
            THBF_ENABLED
        } else {
            THBF_DISABLED
        };

        let play_icon = if st.is_playing {
            st.icons.pause
        } else {
            st.icons.play
        };
        let play_tip = if st.is_playing {
            "Pausar"
        } else {
            "Reproducir"
        };

        [
            make_button(BTN_FAVORITE, fav_icon, fav_tip, fav_flags),
            make_button(BTN_PREV, st.icons.prev, "Anterior", THBF_ENABLED),
            make_button(BTN_PLAY_PAUSE, play_icon, play_tip, THBF_ENABLED),
            make_button(BTN_NEXT, st.icons.next, "Siguiente", THBF_ENABLED),
        ]
    }

    fn make_button(
        id: u32,
        icon: HICON,
        tooltip: &str,
        flags: windows::Win32::UI::Shell::THUMBBUTTONFLAGS,
    ) -> THUMBBUTTON {
        let mut tip_buf = [0u16; 260];
        for (i, ch) in tooltip.encode_utf16().take(259).enumerate() {
            tip_buf[i] = ch;
        }
        THUMBBUTTON {
            dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
            iId: id,
            iBitmap: 0,
            hIcon: icon,
            szTip: tip_buf,
            dwFlags: flags,
        }
    }

    unsafe extern "system" fn thumbar_subclass_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uidsubclass: usize,
        _dwrefdata: usize,
    ) -> LRESULT {
        // Blindaje absoluto anti-abort FFI: ningún panic puede cruzar extern "system"
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            handle_subclass_message(hwnd, msg, wparam, lparam, uidsubclass)
        }));
        match res {
            Ok(lres) => lres,
            Err(_) => DefSubclassProc(hwnd, msg, wparam, lparam),
        }
    }

    unsafe fn handle_subclass_message(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        uidsubclass: usize,
    ) -> LRESULT {
        if msg == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(thumbar_subclass_proc), uidsubclass);
            TASKBAR_STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    *slot = None;
                }
            });
            single_instance::clear_main_hwnd();
            return DefSubclassProc(hwnd, msg, wparam, lparam);
        }

        if msg == WM_COMMAND {
            let hiword = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if hiword == THBN_CLICKED {
                let btn_id = (wparam.0 & 0xFFFF) as u32;
                let action = match btn_id {
                    BTN_FAVORITE => Some("favorite"),
                    BTN_PREV => Some("prev"),
                    BTN_PLAY_PAUSE => Some("toggle"),
                    BTN_NEXT => Some("next"),
                    _ => None,
                };
                if let Some(act) = action {
                    // Clonar AppHandle y soltar préstamo ANTES de emitir el evento Tauri
                    let app_opt = TASKBAR_STATE.with(|cell| {
                        cell.try_borrow()
                            .ok()
                            .and_then(|s| s.as_ref().map(|st| st.app.clone()))
                    });
                    if let Some(app) = app_opt {
                        let _ = app.emit("taskbar-command", json!({ "action": act }));
                    }
                }
                return LRESULT(0);
            }
        }

        // Suprimir el "ding" (MessageBeep) de DefWindowProcW cuando un clic cae sobre HTERROR
        // durante transiciones de foco/minimizado o por teclas de menú en una ventana sin barra nativa.
        if msg == WM_SETCURSOR {
            let hit = (lparam.0 & 0xFFFF) as i16 as i32;
            if hit == HTERROR {
                return LRESULT(1);
            }
        }
        if msg == WM_MENUCHAR {
            // MNC_CLOSE (1 << 16): evita que Windows emita el pitido de tecla de menú no manejada
            return LRESULT(1isize << 16);
        }

        let wake_msg = WAKE_MSG.load(Ordering::Relaxed);
        if wake_msg != 0 && msg == wake_msg {
            force_restore_and_focus(hwnd);
            return LRESULT(1);
        }

        // Solo intervenir en WM_ACTIVATE si la ventana seguía minimizada (IsIconic) al recibir activación;
        // si ya era visible y Windows la está activando normalmente, no interferir ni pelear con la barra de tareas.
        if msg == WM_ACTIVATE {
            let active_state = (wparam.0 & 0xFFFF) as u32;
            if active_state != WA_INACTIVE && IsIconic(hwnd).as_bool() {
                let res = DefSubclassProc(hwnd, msg, wparam, lparam);
                if !IN_RESTORE.load(Ordering::Relaxed) && wake_msg != 0 {
                    let _ = PostMessageW(Some(hwnd), wake_msg, WPARAM(0), LPARAM(0));
                }
                return res;
            }
        }

        if msg == WM_SYSCOMMAND && (wparam.0 & 0xFFF0) == (SC_RESTORE as usize) {
            let res = DefSubclassProc(hwnd, msg, wparam, lparam);
            if IsIconic(hwnd).as_bool() && !IN_RESTORE.load(Ordering::Relaxed) && wake_msg != 0 {
                let _ = PostMessageW(Some(hwnd), wake_msg, WPARAM(0), LPARAM(0));
            }
            return res;
        }

        let tb_msg = TB_CREATED_MSG.load(Ordering::Relaxed);
        if tb_msg != 0 && msg == tb_msg {
            TASKBAR_STATE.with(|cell| {
                if let Ok(mut slot) = cell.try_borrow_mut() {
                    if let Some(ref mut st) = *slot {
                        st.buttons_added = false;
                    }
                }
            });
            sync_buttons_safe();
        }

        DefSubclassProc(hwnd, msg, wparam, lparam)
    }

    // ========================================================================
    // Generador vectorial 32x32 ARGB con supersampling 4x4 para HICONs nítidos
    // ========================================================================

    const ICON_SIZE: usize = 32;

    fn build_all_icons() -> Result<ThumbIcons, String> {
        let white = (255u8, 255u8, 255u8);
        let coral = (255u8, 92u8, 138u8); // Corazón rosa-coral SolarHaze

        let heart_outline = render_hicon(|x, y| {
            let d = sd_heart_px(x, y);
            if d.abs() <= 1.25 {
                Some(white)
            } else {
                None
            }
        })?;

        let heart_filled = render_hicon(|x, y| {
            if sd_heart_px(x, y) <= 0.15 {
                Some(coral)
            } else {
                None
            }
        })?;

        let prev = render_hicon(|x, y| {
            let bar = sd_rounded_box(x, y, 8.2, 16.0, 1.65, 8.5, 0.75) <= 0.0;
            let tri = point_in_triangle(x, y, 10.6, 16.0, 24.4, 7.6, 24.4, 24.4);
            if bar || tri {
                Some(white)
            } else {
                None
            }
        })?;

        let play = render_hicon(|x, y| {
            if point_in_triangle(x, y, 9.6, 6.2, 9.6, 25.8, 25.6, 16.0) {
                Some(white)
            } else {
                None
            }
        })?;

        let pause = render_hicon(|x, y| {
            let left = sd_rounded_box(x, y, 11.2, 16.0, 2.65, 9.2, 1.0) <= 0.0;
            let right = sd_rounded_box(x, y, 20.8, 16.0, 2.65, 9.2, 1.0) <= 0.0;
            if left || right {
                Some(white)
            } else {
                None
            }
        })?;

        let next = render_hicon(|x, y| {
            let tri = point_in_triangle(x, y, 7.6, 7.6, 7.6, 24.4, 21.4, 16.0);
            let bar = sd_rounded_box(x, y, 23.8, 16.0, 1.65, 8.5, 0.75) <= 0.0;
            if tri || bar {
                Some(white)
            } else {
                None
            }
        })?;

        Ok(ThumbIcons {
            heart_outline,
            heart_filled,
            prev,
            play,
            pause,
            next,
        })
    }

    fn sd_rounded_box(px: f32, py: f32, cx: f32, cy: f32, hx: f32, hy: f32, r: f32) -> f32 {
        let qx = (px - cx).abs() - (hx - r);
        let qy = (py - cy).abs() - (hy - r);
        let ox = qx.max(0.0);
        let oy = qy.max(0.0);
        (ox * ox + oy * oy).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn point_in_triangle(
        px: f32,
        py: f32,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        x3: f32,
        y3: f32,
    ) -> bool {
        let sign = |ax: f32, ay: f32, bx: f32, by: f32, cx: f32, cy: f32| -> f32 {
            (ax - cx) * (by - cy) - (bx - cx) * (ay - cy)
        };
        let d1 = sign(px, py, x1, y1, x2, y2);
        let d2 = sign(px, py, x2, y2, x3, y3);
        let d3 = sign(px, py, x3, y3, x1, y1);
        let has_neg = d1 < 0.0 || d2 < 0.0 || d3 < 0.0;
        let has_pos = d1 > 0.0 || d2 > 0.0 || d3 > 0.0;
        !(has_neg && has_pos)
    }

    /// SDF exacto de corazón (Inigo Quilez) escalado en píxeles de un lienzo 32x32
    fn sd_heart_px(px: f32, py: f32) -> f32 {
        let scale = 17.5_f32;
        let ax = ((px - 16.0) / scale).abs();
        let yy = (16.0 - py) / scale + 0.56;
        let d_norm = if yy + ax > 1.0 {
            let dx = ax - 0.25;
            let dy = yy - 0.75;
            (dx * dx + dy * dy).sqrt() - std::f32::consts::FRAC_1_SQRT_2 * 0.5
        } else {
            let d1x = ax;
            let d1y = yy - 1.0;
            let d1 = d1x * d1x + d1y * d1y;
            let t = 0.5 * (ax + yy).max(0.0);
            let d2x = ax - t;
            let d2y = yy - t;
            let d2 = d2x * d2x + d2y * d2y;
            d1.min(d2).sqrt() * (ax - yy).signum()
        };
        d_norm * scale
    }

    fn render_hicon<F>(sample_fn: F) -> Result<HICON, String>
    where
        F: Fn(f32, f32) -> Option<(u8, u8, u8)>,
    {
        let mut bgra = vec![0u8; ICON_SIZE * ICON_SIZE * 4];
        const SUB: usize = 4;
        const INV_SAMPLES: f32 = 1.0 / ((SUB * SUB) as f32);

        for y in 0..ICON_SIZE {
            for x in 0..ICON_SIZE {
                let mut r_sum = 0.0_f32;
                let mut g_sum = 0.0_f32;
                let mut b_sum = 0.0_f32;
                let mut hits = 0_u32;

                for sy in 0..SUB {
                    for sx in 0..SUB {
                        let fx = x as f32 + (sx as f32 + 0.5) / (SUB as f32);
                        let fy = y as f32 + (sy as f32 + 0.5) / (SUB as f32);
                        if let Some((r, g, b)) = sample_fn(fx, fy) {
                            r_sum += r as f32;
                            g_sum += g as f32;
                            b_sum += b as f32;
                            hits += 1;
                        }
                    }
                }

                if hits > 0 {
                    let alpha_f = hits as f32 * INV_SAMPLES;
                    let a = (alpha_f * 255.0).round().clamp(0.0, 255.0) as u8;
                    let inv_h = 1.0 / (hits as f32);
                    let r = (r_sum * inv_h).round().clamp(0.0, 255.0) as u8;
                    let g = (g_sum * inv_h).round().clamp(0.0, 255.0) as u8;
                    let b = (b_sum * inv_h).round().clamp(0.0, 255.0) as u8;
                    let idx = (y * ICON_SIZE + x) * 4;
                    bgra[idx] = b;
                    bgra[idx + 1] = g;
                    bgra[idx + 2] = r;
                    bgra[idx + 3] = a;
                }
            }
        }

        create_hicon_from_bgra(&bgra, ICON_SIZE as i32, ICON_SIZE as i32)
    }

    fn create_hicon_from_bgra(bgra: &[u8], w: i32, h: i32) -> Result<HICON, String> {
        unsafe {
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };

            let mut bits: *mut c_void = std::ptr::null_mut();
            let hbm_color: HBITMAP =
                CreateDIBSection(Some(HDC::default()), &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                    .map_err(|e| format!("CreateDIBSection falló: {e}"))?;

            if bits.is_null() {
                let _ = DeleteObject(hbm_color.into());
                return Err("CreateDIBSection devolvió puntero nulo".into());
            }

            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());

            let mask_bytes = vec![0u8; ((w as usize + 15) / 16) * 2 * (h as usize)];
            let hbm_mask: HBITMAP =
                CreateBitmap(w, h, 1, 1, Some(mask_bytes.as_ptr() as *const c_void));

            let icon_info = ICONINFO {
                fIcon: true.into(),
                xHotspot: 0,
                yHotspot: 0,
                hbmMask: hbm_mask,
                hbmColor: hbm_color,
            };

            let hicon_res = CreateIconIndirect(&icon_info);
            let _ = DeleteObject(hbm_color.into());
            let _ = DeleteObject(hbm_mask.into());

            hicon_res.map_err(|e| format!("CreateIconIndirect falló: {e}"))
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn test_generate_taskbar_hicons() {
            let icons = build_all_icons().expect("all 6 taskbar HICONs must generate cleanly");
            assert!(!icons.heart_outline.is_invalid());
            assert!(!icons.heart_filled.is_invalid());
            assert!(!icons.prev.is_invalid());
            assert!(!icons.play.is_invalid());
            assert!(!icons.pause.is_invalid());
            assert!(!icons.next.is_invalid());
            drop(icons);
        }
    }
}

pub fn init_taskbar_controls(app: AppHandle, logger: Arc<DiagLogger>) {
    #[cfg(windows)]
    imp::init(app, logger);
    #[cfg(not(windows))]
    let _ = (app, logger);
}

pub fn update_taskbar_state(app: &AppHandle, is_playing: bool, is_favorite: bool, has_track: bool) {
    #[cfg(windows)]
    imp::update_state(app, is_playing, is_favorite, has_track);
    #[cfg(not(windows))]
    let _ = (app, is_playing, is_favorite, has_track);
}

pub fn focus_main_window(app: &AppHandle) {
    #[cfg(windows)]
    imp::focus_main(app);
    #[cfg(not(windows))]
    {
        use tauri::Manager;
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.unminimize();
            let _ = win.show();
            let _ = win.set_focus();
        }
    }
}

pub fn minimize_window_clean(app: &AppHandle) {
    #[cfg(windows)]
    imp::minimize_clean(app);
    #[cfg(not(windows))]
    {
        use tauri::Manager;
        if let Some(win) = app.get_webview_window("main") {
            let _ = win.minimize();
        }
    }
}
