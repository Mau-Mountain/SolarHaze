//! Guardia nativa de instancia única (Windows Named Mutex + Named Pipe headless / Unix domain socket).
//! Garantiza que solo exista 1 proceso SolarHaze vivo (cero servidores duplicados):
//! - Si el usuario abre SolarHaze.exe mientras está corriendo en segundo plano (incluso sin ventana WebView2),
//!   la 1ª instancia despierta al instante, recrea o enfoca la ventana principal y la 2ª sale en <15 ms.
//! - Si una 2ª instancia llega con `--background`, sale en silencio sin abrir ventana.

use std::path::PathBuf;

#[cfg(windows)]
mod imp {
    use super::*;
    use std::ffi::c_void;
    use std::fs::OpenOptions;
    use std::io::{Read, Write};
    use windows::core::w;
    use windows::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, WPARAM,
    };
    use windows::Win32::System::Threading::{CreateMutexW, GetCurrentProcessId};
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, IsWindow, PostMessageW,
        RegisterWindowMessageW, SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG,
    };

    const WAKE_PIPE_NAME: &str = r"\\.\pipe\SolarHaze_Wake_v1";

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

    fn write_instance_state(raw_hwnd: isize) {
        let path = lock_file_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let pid = unsafe { GetCurrentProcessId() };
        let _ = std::fs::write(&path, format!("{raw_hwnd}:{pid}"));
    }

    /// Intenta tomar el lock de instancia única.
    /// - Si es la primera instancia -> registra su PID y devuelve `Some(guard)`.
    /// - Si ya existe otra instancia:
    ///   * con `--background`: sale en silencio (`None`) sin molestar al usuario.
    ///   * normal: despierta/recrea/enfoca la ventana de la 1ª instancia y devuelve `None`.
    pub fn acquire_or_focus_existing(started_in_background: bool) -> Option<SingleInstanceGuard> {
        let lock_file = lock_file_path();
        unsafe {
            let handle = match CreateMutexW(None, false, w!("Local\\SolarHaze_SingleInstance_Mutex_v1")) {
                Ok(h) => h,
                Err(_) => {
                    write_instance_state(0);
                    return Some(SingleInstanceGuard {
                        mutex: HANDLE::default(),
                        lock_file,
                    });
                }
            };

            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = CloseHandle(handle);
                if !started_in_background {
                    wake_existing_instance(&lock_file);
                }
                return None;
            }

            // Registrar inmediatamente 0:PID para que AllowSetForegroundWindow funcione incluso en --background
            write_instance_state(0);
            Some(SingleInstanceGuard {
                mutex: handle,
                lock_file,
            })
        }
    }

    pub fn register_main_hwnd(raw_hwnd: isize) {
        write_instance_state(raw_hwnd);
    }

    pub fn clear_main_hwnd() {
        write_instance_state(0);
    }

    fn read_saved_hwnd_pid(lock_file: &PathBuf) -> Option<(isize, u32)> {
        let text = std::fs::read_to_string(lock_file).ok()?;
        let mut parts = text.trim().split(':');
        let h_val = parts.next()?.parse::<isize>().ok()?;
        let saved_pid = parts.next()?.parse::<u32>().ok()?;
        Some((h_val, saved_pid))
    }

    fn try_wake_via_pipe() -> bool {
        if let Ok(mut pipe) = OpenOptions::new().read(true).write(true).open(WAKE_PIPE_NAME) {
            if pipe.write_all(b"WAKE\n").is_ok() {
                let _ = pipe.flush();
                let mut ack = [0u8; 8];
                let _ = pipe.read(&mut ack);
                return true;
            }
        }
        false
    }

    unsafe fn wake_existing_instance(lock_file: &PathBuf) {
        let wake_msg = wake_message_id();

        // 1. Conceder permiso de primer plano a la instancia primaria usando su PID guardado
        if let Some((_, saved_pid)) = read_saved_hwnd_pid(lock_file) {
            if saved_pid != 0 {
                let _ = AllowSetForegroundWindow(saved_pid);
            }
        }

        // 2. Despertar por Named Pipe (funciona tanto con ventana viva como en modo bandeja sin WebView2)
        for attempt in 0..14 {
            if let Some((_, saved_pid)) = read_saved_hwnd_pid(lock_file) {
                if saved_pid != 0 {
                    let _ = AllowSetForegroundWindow(saved_pid);
                }
            }
            if try_wake_via_pipe() {
                return;
            }
            // Respaldo inmediato si ya existe ventana HWND (ej. versión anterior o arranque temprano)
            if let Some((hwnd, pid)) = find_running_solarhaze_window(lock_file) {
                if pid != 0 {
                    let _ = AllowSetForegroundWindow(pid);
                }
                if wake_msg != 0 {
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
                    return;
                }
            }
            if attempt < 13 {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }

        // Último recurso
        if wake_msg != 0 {
            let _ = PostMessageW(Some(HWND_BROADCAST), wake_msg, WPARAM(0), LPARAM(0));
        }
    }

    unsafe fn find_running_solarhaze_window(lock_file: &PathBuf) -> Option<(HWND, u32)> {
        if let Some((h_val, saved_pid)) = read_saved_hwnd_pid(lock_file) {
            if h_val != 0 {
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

        if let Ok(hwnd) = FindWindowW(None, w!("SolarHaze")) {
            if !hwnd.0.is_null() && IsWindow(Some(hwnd)).as_bool() {
                let mut real_pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut real_pid));
                return Some((hwnd, real_pid));
            }
        }
        None
    }

    /// Escucha en segundo plano peticiones de apertura desde nuevas invocaciones de SolarHaze.exe.
    /// Funciona 100 % incluso cuando WebView2 está cerrado (modo bandeja / --background).
    pub fn start_wake_listener(_guard: &SingleInstanceGuard, app: tauri::AppHandle) {
        tauri::async_runtime::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            use tokio::net::windows::named_pipe::ServerOptions;

            let mut server = match ServerOptions::new()
                .first_pipe_instance(true)
                .create(WAKE_PIPE_NAME)
            {
                Ok(s) => s,
                Err(_) => match ServerOptions::new().create(WAKE_PIPE_NAME) {
                    Ok(s) => s,
                    Err(_) => return,
                },
            };

            loop {
                if server.connect().await.is_err() {
                    tokio::time::sleep(std::time::Duration::from_millis(120)).await;
                    continue;
                }
                let mut connected = server;
                server = match ServerOptions::new().create(WAKE_PIPE_NAME) {
                    Ok(s) => s,
                    Err(_) => break,
                };
                let app_c = app.clone();
                tokio::spawn(async move {
                    let mut buf = [0u8; 32];
                    let _ = tokio::time::timeout(
                        std::time::Duration::from_millis(400),
                        connected.read(&mut buf),
                    )
                    .await;
                    crate::show_or_recreate_main_window(&app_c);
                    // Breve margen para que SetForegroundWindow aproveche AllowSetForegroundWindow
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    let _ = connected.write_all(b"OK\n").await;
                    let _ = connected.flush().await;
                });
            }
        });
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::sync::Mutex;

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
    pub fn acquire_or_focus_existing(started_in_background: bool) -> Option<SingleInstanceGuard> {
        let sock_path = socket_path();
        if let Ok(mut stream) = UnixStream::connect(&sock_path) {
            if !started_in_background {
                let _ = stream.write_all(b"WAKE\n");
                let _ = stream.flush();
            }
            return None;
        }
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

    #[allow(dead_code)]
    pub fn clear_main_hwnd() {}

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
                    crate::show_or_recreate_main_window(&app);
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
    pub fn acquire_or_focus_existing(_started_in_background: bool) -> Option<SingleInstanceGuard> {
        Some(SingleInstanceGuard)
    }
    #[allow(dead_code)]
    pub fn register_main_hwnd(_raw_hwnd: isize) {}
    #[allow(dead_code)]
    pub fn clear_main_hwnd() {}
    pub fn start_wake_listener(_guard: &SingleInstanceGuard, _app: tauri::AppHandle) {}
}

#[allow(unused_imports)]
pub use imp::{
    acquire_or_focus_existing, clear_main_hwnd, register_main_hwnd, start_wake_listener,
    wake_message_id, SingleInstanceGuard,
};
