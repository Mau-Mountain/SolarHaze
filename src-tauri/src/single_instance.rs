//! Guardia nativa de instancia única en Windows (Win32 Named Mutex + despertar/enfocar ventana existente).
//! Garantiza que, aunque el usuario haga clic varias veces en SolarHaze.exe, solo exista 1 instancia viva
//! y que la ventana abierta se desminimice y pase al frente de inmediato en el primer clic.

use std::path::PathBuf;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use windows::core::w;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM,
    };
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, IsWindow, PostMessageW,
        RegisterWindowMessageW, SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG,
    };

    pub struct SingleInstanceGuard {
        mutex: HANDLE,
        lock_file: PathBuf,
    }

    // HANDLE de un Named Mutex de Win32 es seguro para mover/compartir hasta cerrar al salir
    unsafe impl Send for SingleInstanceGuard {}
    unsafe impl Sync for SingleInstanceGuard {}

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.lock_file);
            unsafe {
                if !self.mutex.is_invalid() {
                    let _ = CloseHandle(self.mutex);
                }
            }
        }
    }

    pub fn wake_message_id() -> u32 {
        unsafe { RegisterWindowMessageW(w!("SolarHaze_WakeAndFocus_v1")) }
    }

    fn lock_file_path() -> PathBuf {
        let app_data = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        app_data.join("SolarHaze").join("instance.hwnd")
    }

    /// Intenta tomar el lock de instancia única.
    /// - Si es la primera instancia -> devuelve `Some(guard)` que debe mantenerse vivo hasta salir.
    /// - Si ya existe otra instancia -> la despierta/desminimiza y la trae al frente, devolviendo `None`.
    pub fn acquire_or_focus_existing() -> Option<SingleInstanceGuard> {
        let lock_file = lock_file_path();
        unsafe {
            let handle = match CreateMutexW(None, false, w!("Local\\SolarHaze_SingleInstance_Mutex_v1")) {
                Ok(h) => h,
                Err(_) => {
                    // Fallback seguro si el SO impide crear el mutex
                    return Some(SingleInstanceGuard {
                        mutex: HANDLE::default(),
                        lock_file,
                    });
                }
            };

            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                wake_existing_instance(&lock_file);
                return None;
            }

            Some(SingleInstanceGuard {
                mutex: handle,
                lock_file,
            })
        }
    }

    pub fn register_main_hwnd(raw_hwnd: isize) {
        let path = lock_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let pid = unsafe { GetCurrentProcessId() };
        let _ = std::fs::write(&path, format!("{raw_hwnd}:{pid}"));
    }

    unsafe fn wake_existing_instance(lock_file: &PathBuf) {
        let wake_msg = wake_message_id();

        // Si el usuario hizo doble/triple clic rápido mientras la 1ª instancia aún creaba la ventana,
        // esperar brevemente hasta 500 ms a que aparezca su HWND.
        for attempt in 0..10 {
            if let Some((hwnd, pid)) = find_running_solarhaze_window(lock_file) {
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
                if wake_msg != 0 {
                    // SendMessageTimeoutW mantiene viva la 2ª instancia los ~5 ms que tarda la 1ª
                    // en ejecutar SetForegroundWindow con el permiso otorgado por AllowSetForegroundWindow,
                    // evitando rechazos de foco y pitidos del sistema.
                    let mut result: usize = 0;
                    let _ = SendMessageTimeoutW(
                        hwnd,
                        wake_msg,
                        WPARAM(0),
                        LPARAM(0),
                        SMTO_ABORTIFHUNG,
                        1500,
                        Some(&mut result),
                    );
                }
                return;
            }
            if attempt < 9 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }

        // Último recurso: difundir el mensaje registrado para que la instancia primaria lo reciba
        if wake_msg != 0 {
            let _ = PostMessageW(Some(HWND_BROADCAST), wake_msg, WPARAM(0), LPARAM(0));
        }
    }

    unsafe fn find_running_solarhaze_window(lock_file: &PathBuf) -> Option<(HWND, u32)> {
        // 1. Leer HWND:PID exacto guardado por la instancia primaria
        if let Ok(text) = std::fs::read_to_string(lock_file) {
            let mut parts = text.trim().split(':');
            if let (Some(h_str), Some(p_str)) = (parts.next(), parts.next()) {
                if let (Ok(h_val), Ok(saved_pid)) = (h_str.parse::<isize>(), p_str.parse::<u32>()) {
                    let hwnd = HWND(h_val as *mut c_void);
                    if IsWindow(Some(hwnd)).as_bool() {
                        let mut real_pid = 0u32;
                        GetWindowThreadProcessId(hwnd, Some(&mut real_pid));
                        if real_pid != 0 && real_pid == saved_pid {
                            return Some((hwnd, real_pid));
                        }
                    }
                }
            }
        }

        // 2. Respaldo por título exacto de la ventana principal
        if let Ok(hwnd) = FindWindowW(None, w!("SolarHaze")) {
            if !hwnd.0.is_null() && IsWindow(Some(hwnd)).as_bool() {
                let mut real_pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut real_pid));
                return Some((hwnd, real_pid));
            }
        }
        None
    }
    pub fn start_wake_listener(_guard: &SingleInstanceGuard, _app: tauri::AppHandle) {}
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::Mutex;
    use tauri::Manager;

    pub struct SingleInstanceGuard {
        listener: Mutex<Option<UnixListener>>,
        sock_path: PathBuf,
    }

    impl Drop for SingleInstanceGuard {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.sock_path);
        }
    }

    fn socket_path() -> PathBuf {
        if let Ok(dir) = std::env::var("XDG_RUNTIME_DIR") {
            let trimmed = dir.trim();
            if !trimmed.is_empty() {
                return PathBuf::from(trimmed).join("solarhaze-instance.sock");
            }
        }
        PathBuf::from("/tmp/solarhaze-instance.sock")
    }

    #[allow(dead_code)]
    pub fn wake_message_id() -> u32 {
        0
    }

    /// Guardia nativa de instancia única en Linux/Unix mediante socket de dominio Unix.
    /// Si SolarHaze ya está corriendo, envía "WAKE" a la instancia activa para traerla al frente y sale.
    pub fn acquire_or_focus_existing() -> Option<SingleInstanceGuard> {
        let sock_path = socket_path();
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            let _ = stream.write_all(b"WAKE\n");
            let _ = stream.flush();
            return None;
        }
        // Limpiar socket huérfano si una ejecución previa se cerró abruptamente
        if sock_path.exists() {
            let _ = std::fs::remove_file(&sock_path);
        }
        let listener = UnixListener::bind(&sock_path).ok();
        Some(SingleInstanceGuard {
            listener: Mutex::new(listener),
            sock_path,
        })
    }

    #[allow(dead_code)]
    pub fn register_main_hwnd(_raw_hwnd: isize) {}

    pub fn start_wake_listener(guard: &SingleInstanceGuard, app: tauri::AppHandle) {
        let listener = guard.listener.lock().ok().and_then(|mut g| g.take());
        let Some(listener) = listener else {
            return;
        };
        std::thread::spawn(move || {
            for incoming in listener.incoming() {
                if let Ok(mut stream) = incoming {
                    let mut buf = [0u8; 16];
                    let _ = stream.read(&mut buf);
                    let app_c = app.clone();
                    let _ = app.run_on_main_thread(move || {
                        if let Some(win) = app_c.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.unminimize();
                            let _ = win.set_focus();
                        }
                    });
                }
            }
        });
    }
}

#[cfg(not(any(windows, unix)))]
mod imp {
    pub struct SingleInstanceGuard;
    #[allow(dead_code)]
    pub fn wake_message_id() -> u32 {
        0
    }
    pub fn acquire_or_focus_existing() -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
    #[allow(dead_code)]
    pub fn register_main_hwnd(_raw_hwnd: isize) {}
    pub fn start_wake_listener(_guard: &SingleInstanceGuard, _app: tauri::AppHandle) {}
}

#[allow(unused_imports)]
pub use imp::{
    acquire_or_focus_existing, register_main_hwnd, start_wake_listener, wake_message_id,
    SingleInstanceGuard,
};
