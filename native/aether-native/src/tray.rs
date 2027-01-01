//! Native Win32 system tray icon running on a dedicated background thread.
//!
//! Keeping the hidden message window and `Shell_NotifyIconW` calls off the UI
//! thread ensures the `eframe` render loop is never blocked by context menus
//! or shell notifications.

/// Commands emitted from the system tray icon and context menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    /// Toggle main window visibility (left-click or "Show / Hide Aether").
    ShowHide,
    /// Connect or disconnect the active VPN profile.
    ToggleConnect,
    /// Pick and connect to the lowest-latency profile.
    AutoBest,
    /// Quit the application completely.
    Quit,
}

#[cfg(windows)]
mod imp {
    use super::TrayCommand;
    use std::ffi::c_void;
    use std::mem::{size_of, zeroed};
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicIsize, Ordering};
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread::{self, JoinHandle};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleW};
    use windows_sys::Win32::UI::Shell::{
        ExtractIconExW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
        NIM_MODIFY, NOTIFYICONDATAW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetWindowLongPtrW,
        IsWindowVisible, LoadIconW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassExW,
        RegisterWindowMessageW, SetForegroundWindow, SetWindowLongPtrW, ShowWindow,
        TrackPopupMenu, TranslateMessage, UnregisterClassW, CREATESTRUCTW, GWLP_USERDATA, HICON,
        IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, LR_LOADFROMFILE, MF_SEPARATOR, MF_STRING,
        MSG, SW_HIDE, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
        TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_DESTROY, WM_LBUTTONDBLCLK,
        WM_LBUTTONUP, WM_NCCREATE, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW, WS_POPUP,
    };

    const TRAY_CLASS_NAME: &str = "AetherNativeTrayWindow";
    const TRAY_ICON_ID: u32 = 1;
    const DEFAULT_TOOLTIP: &str = "Aether";

    const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
    const WM_UPDATE_TOOLTIP: u32 = WM_APP + 2;

    const CMD_SHOW_HIDE: usize = 1001;
    const CMD_TOGGLE_CONNECT: usize = 1002;
    const CMD_AUTO_BEST: usize = 1003;
    const CMD_QUIT: usize = 1004;

    type WakeCb = Arc<dyn Fn() + Send + Sync>;

    struct TrayState {
        tx: Sender<TrayCommand>,
        tooltip: Arc<Mutex<String>>,
        main_hwnd: Arc<AtomicIsize>,
        wake_cb: Arc<Mutex<Option<WakeCb>>>,
        icon: HICON,
        owns_icon: bool,
        icon_added: bool,
        taskbar_created_msg: u32,
    }

    /// Handle to the background Win32 system tray thread.
    ///
    /// Dropping this handle removes the tray icon (`NIM_DELETE`), destroys the
    /// hidden message window, and joins the background thread.
    pub struct TrayHandle {
        rx: Receiver<TrayCommand>,
        hwnd: isize,
        tooltip: Arc<Mutex<String>>,
        main_hwnd: Arc<AtomicIsize>,
        wake_cb: Arc<Mutex<Option<WakeCb>>>,
        thread: Option<JoinHandle<()>>,
    }

    impl TrayHandle {
        /// Starts the background tray thread and registers the notification icon.
        pub fn start() -> Option<TrayHandle> {
            let (cmd_tx, cmd_rx) = mpsc::channel();
            let (ready_tx, ready_rx) = mpsc::sync_channel::<Option<isize>>(1);
            let tooltip = Arc::new(Mutex::new(DEFAULT_TOOLTIP.to_string()));
            let main_hwnd = Arc::new(AtomicIsize::new(0));
            let wake_cb: Arc<Mutex<Option<WakeCb>>> = Arc::new(Mutex::new(None));
            let thread_tooltip = Arc::clone(&tooltip);
            let thread_main_hwnd = Arc::clone(&main_hwnd);
            let thread_wake_cb = Arc::clone(&wake_cb);

            let thread = thread::Builder::new()
                .name("aether-tray".to_string())
                .spawn(move || {
                    run_tray_loop(cmd_tx, thread_tooltip, thread_main_hwnd, thread_wake_cb, ready_tx)
                })
                .ok()?;

            let hwnd = ready_rx.recv().ok().flatten()?;
            Some(TrayHandle {
                rx: cmd_rx,
                hwnd,
                tooltip,
                main_hwnd,
                wake_cb,
                thread: Some(thread),
            })
        }

        /// Registers the main window HWND so Show/Hide works instantaneously
        /// even while the UI event loop is asleep on a hidden window.
        pub fn set_main_hwnd(&self, hwnd: isize) {
            self.main_hwnd.store(hwnd, Ordering::Release);
        }

        /// Registers a callback to wake the UI render loop on any tray action.
        pub fn set_wake_callback(&self, cb: WakeCb) {
            if let Ok(mut guard) = self.wake_cb.lock() {
                *guard = Some(cb);
            }
        }

        /// Returns the next pending tray command without blocking.
        pub fn poll(&self) -> Option<TrayCommand> {
            self.rx.try_recv().ok()
        }

        /// Updates the tray icon hover tooltip asynchronously.
        pub fn set_tooltip(&self, text: &str) {
            if let Ok(mut guard) = self.tooltip.lock() {
                if *guard == text {
                    return;
                }
                guard.clear();
                guard.push_str(text);
            }
            if self.hwnd != 0 {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_UPDATE_TOOLTIP, 0, 0);
                }
            }
        }
    }

    impl Drop for TrayHandle {
        fn drop(&mut self) {
            if self.hwnd != 0 {
                unsafe {
                    PostMessageW(self.hwnd as HWND, WM_CLOSE, 0, 0);
                }
                self.hwnd = 0;
            }
            if let Some(join) = self.thread.take() {
                let _ = join.join();
            }
        }
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn current_exe_path() -> Option<PathBuf> {
        let mut buf = vec![0u16; 1024];
        let len = unsafe { GetModuleFileNameW(null_mut(), buf.as_mut_ptr(), buf.len() as u32) };
        if len == 0 || len as usize >= buf.len() {
            return None;
        }
        buf.truncate(len as usize);
        Some(PathBuf::from(String::from_utf16_lossy(&buf)))
    }

    fn load_tray_icon() -> (HICON, bool) {
        unsafe {
            // 1. Prefer an explicit icon.ico sitting beside the executable.
            if let Some(exe_path) = current_exe_path() {
                if let Some(dir) = exe_path.parent() {
                    let ico_path = dir.join("icon.ico");
                    if ico_path.is_file() {
                        let wide = to_wide(&ico_path.to_string_lossy());
                        let h = LoadImageW(
                            null_mut(),
                            wide.as_ptr(),
                            IMAGE_ICON,
                            16,
                            16,
                            LR_LOADFROMFILE | LR_DEFAULTCOLOR,
                        );
                        if !h.is_null() {
                            return (h as HICON, true);
                        }
                    }
                }

                // 2. Extract the embedded icon directly from the running executable.
                let wide_exe = to_wide(&exe_path.to_string_lossy());
                let mut large: HICON = null_mut();
                let mut small: HICON = null_mut();
                let extracted = ExtractIconExW(wide_exe.as_ptr(), 0, &mut large, &mut small, 1);
                if extracted > 0 {
                    if !small.is_null() {
                        if !large.is_null() {
                            DestroyIcon(large);
                        }
                        return (small, true);
                    }
                    if !large.is_null() {
                        return (large, true);
                    }
                }
            }

            // 3. Fallback to the system default icon (shared handle; do not destroy).
            (LoadIconW(null_mut(), IDI_APPLICATION), false)
        }
    }

    fn fill_notify_data(hwnd: HWND, icon: HICON, tooltip: &str) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = icon;

        let wide: Vec<u16> = tooltip.encode_utf16().collect();
        let max_chars = nid.szTip.len().saturating_sub(1);
        let len = wide.len().min(max_chars);
        nid.szTip[..len].copy_from_slice(&wide[..len]);
        nid.szTip[len] = 0;
        nid
    }

    fn add_icon(hwnd: HWND, state: &mut TrayState) -> bool {
        let tip = state
            .tooltip
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| DEFAULT_TOOLTIP.to_string());
        let nid = fill_notify_data(hwnd, state.icon, &tip);
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) != 0 };
        state.icon_added = ok;
        ok
    }

    fn modify_tooltip(hwnd: HWND, state: &TrayState) {
        if !state.icon_added {
            return;
        }
        let tip = state
            .tooltip
            .lock()
            .map(|g| g.clone())
            .unwrap_or_else(|_| DEFAULT_TOOLTIP.to_string());
        let nid = fill_notify_data(hwnd, state.icon, &tip);
        unsafe {
            Shell_NotifyIconW(NIM_MODIFY, &nid);
        }
    }

    fn remove_icon(hwnd: HWND, state: &mut TrayState) {
        if !state.icon_added {
            return;
        }
        let mut nid: NOTIFYICONDATAW = unsafe { zeroed() };
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = TRAY_ICON_ID;
        unsafe {
            Shell_NotifyIconW(NIM_DELETE, &nid);
        }
        state.icon_added = false;
    }

    fn fire_wake(wake_cb: &Arc<Mutex<Option<WakeCb>>>) {
        if let Ok(guard) = wake_cb.lock() {
            if let Some(cb) = guard.as_ref() {
                cb();
            }
        }
    }

    fn toggle_main_window_win32(main_hwnd: isize) {
        if main_hwnd == 0 {
            return;
        }
        let h = main_hwnd as HWND;
        unsafe {
            if IsWindowVisible(h) != 0 {
                ShowWindow(h, SW_HIDE);
            } else {
                ShowWindow(h, SW_SHOW);
                ShowWindow(h, SW_RESTORE);
                SetForegroundWindow(h);
            }
        }
    }

    fn dispatch_cmd(state: &TrayState, cmd: TrayCommand) {
        let mh = state.main_hwnd.load(Ordering::Acquire);
        if cmd == TrayCommand::ShowHide {
            toggle_main_window_win32(mh);
        }
        let _ = state.tx.send(cmd);
        fire_wake(&state.wake_cb);
        if cmd == TrayCommand::Quit && mh != 0 {
            unsafe {
                ShowWindow(mh as HWND, SW_SHOW);
                PostMessageW(mh as HWND, WM_CLOSE, 0, 0);
            }
        }
    }

    fn show_context_menu(hwnd: HWND, state: &TrayState) {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return;
            }

            let show_label = to_wide("Show / Hide Aether");
            let connect_label = to_wide("Connect / Disconnect");
            let auto_label = to_wide("Auto Best");
            let quit_label = to_wide("Quit");

            AppendMenuW(menu, MF_STRING, CMD_SHOW_HIDE, show_label.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_TOGGLE_CONNECT, connect_label.as_ptr());
            AppendMenuW(menu, MF_STRING, CMD_AUTO_BEST, auto_label.as_ptr());
            AppendMenuW(menu, MF_SEPARATOR, 0, null());
            AppendMenuW(menu, MF_STRING, CMD_QUIT, quit_label.as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);

            SetForegroundWindow(hwnd);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);

            let cmd = match selected as usize {
                CMD_SHOW_HIDE => Some(TrayCommand::ShowHide),
                CMD_TOGGLE_CONNECT => Some(TrayCommand::ToggleConnect),
                CMD_AUTO_BEST => Some(TrayCommand::AutoBest),
                CMD_QUIT => Some(TrayCommand::Quit),
                _ => None,
            };
            if let Some(cmd) = cmd {
                dispatch_cmd(state, cmd);
            }
        }
    }

    unsafe extern "system" fn tray_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if msg == WM_NCCREATE {
            let cs = &*(lparam as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }

        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TrayState;
        if ptr.is_null() {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let state = &mut *ptr;

        if state.taskbar_created_msg != 0 && msg == state.taskbar_created_msg {
            let _ = add_icon(hwnd, state);
            return 0;
        }

        match msg {
            WM_TRAY_CALLBACK => {
                let event = (lparam & 0xFFFF) as u32;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => {
                        dispatch_cmd(state, TrayCommand::ShowHide);
                    }
                    WM_RBUTTONUP => {
                        show_context_menu(hwnd, state);
                    }
                    _ => {}
                }
                0
            }
            WM_UPDATE_TOOLTIP => {
                modify_tooltip(hwnd, state);
                0
            }
            WM_CLOSE => {
                remove_icon(hwnd, state);
                DestroyWindow(hwnd);
                0
            }
            WM_DESTROY => {
                remove_icon(hwnd, state);
                if state.owns_icon && !state.icon.is_null() {
                    DestroyIcon(state.icon);
                    state.icon = null_mut();
                    state.owns_icon = false;
                }
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    fn run_tray_loop(
        tx: Sender<TrayCommand>,
        tooltip: Arc<Mutex<String>>,
        main_hwnd: Arc<AtomicIsize>,
        wake_cb: Arc<Mutex<Option<WakeCb>>>,
        ready_tx: mpsc::SyncSender<Option<isize>>,
    ) {
        let hinstance = unsafe { GetModuleHandleW(null()) };
        let class_name = to_wide(TRAY_CLASS_NAME);
        let taskbar_msg_name = to_wide("TaskbarCreated");
        let taskbar_created_msg = unsafe { RegisterWindowMessageW(taskbar_msg_name.as_ptr()) };

        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(tray_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..unsafe { zeroed() }
        };

        let atom = unsafe { RegisterClassExW(&wc) };
        if atom == 0 {
            let _ = ready_tx.send(None);
            return;
        }

        let (icon, owns_icon) = load_tray_icon();
        let mut state = Box::new(TrayState {
            tx,
            tooltip,
            main_hwnd,
            wake_cb,
            icon,
            owns_icon,
            icon_added: false,
            taskbar_created_msg,
        });
        let state_ptr: *mut TrayState = &mut *state;

        // Hidden top-level WS_POPUP window (rather than HWND_MESSAGE) so it
        // receives `TaskbarCreated` broadcasts if explorer.exe restarts.
        let hwnd = unsafe {
            CreateWindowExW(
                0,
                class_name.as_ptr(),
                class_name.as_ptr(),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                hinstance,
                state_ptr as *const c_void,
            )
        };

        if hwnd.is_null() {
            if state.owns_icon && !state.icon.is_null() {
                unsafe {
                    DestroyIcon(state.icon);
                }
            }
            unsafe {
                UnregisterClassW(class_name.as_ptr(), hinstance);
            }
            let _ = ready_tx.send(None);
            return;
        }

        if !add_icon(hwnd, &mut state) {
            unsafe {
                DestroyWindow(hwnd);
                UnregisterClassW(class_name.as_ptr(), hinstance);
            }
            let _ = ready_tx.send(None);
            return;
        }

        let _ = ready_tx.send(Some(hwnd as isize));

        let mut msg: MSG = unsafe { zeroed() };
        loop {
            let ret = unsafe { GetMessageW(&mut msg, null_mut(), 0, 0) };
            if ret <= 0 {
                break;
            }
            unsafe {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        unsafe {
            UnregisterClassW(class_name.as_ptr(), hinstance);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::TrayCommand;

    pub struct TrayHandle;

    impl TrayHandle {
        pub fn start() -> Option<TrayHandle> {
            None
        }

        pub fn poll(&self) -> Option<TrayCommand> {
            None
        }

        pub fn set_tooltip(&self, _text: &str) {}
    }
}

pub use imp::TrayHandle;
