use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Once;

/// Tracks whether Aether enabled the Windows system proxy during this process lifetime,
/// allowing synchronous cleanup on panic or abnormal shutdown without disturbing user settings.
static SYSPROXY_ENABLED_BY_US: AtomicBool = AtomicBool::new(false);
static PANIC_HOOK_ONCE: Once = Once::new();

#[cfg(windows)]
const INTERNET_SETTINGS_SUBKEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Internet Settings";

#[cfg(windows)]
const PROXY_OVERRIDE_VALUE: &str = "localhost;127.*;10.*;172.16.*;172.17.*;172.18.*;172.19.*;172.20.*;172.21.*;172.22.*;172.23.*;172.24.*;172.25.*;172.26.*;172.27.*;172.28.*;172.29.*;172.30.*;172.31.*;192.168.*;<local>";

#[derive(Clone, Default)]
pub struct SysProxyManager;

impl SysProxyManager {
    pub fn new() -> Self {
        Self
    }

    pub fn enable(&self, port: u16) -> Result<(), String> {
        enable_impl(port)
    }

    pub fn disable(&self) -> Result<(), String> {
        disable_impl()
    }

    pub fn is_enabled(&self) -> bool {
        is_enabled_impl()
    }
}

pub fn emergency_disable_sync() {
    if SYSPROXY_ENABLED_BY_US.swap(false, Ordering::SeqCst) {
        let _ = set_proxy_enable_only(false);
    }
}

pub fn install_panic_cleanup_hook() {
    PANIC_HOOK_ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            emergency_disable_sync();
            prev(info);
        }));
    });
}

#[cfg(windows)]
fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

#[cfg(windows)]
fn notify_internet_settings_changed() {
    use windows_sys::Win32::Networking::WinInet::{
        InternetSetOptionW, INTERNET_OPTION_REFRESH, INTERNET_OPTION_SETTINGS_CHANGED,
    };

    unsafe {
        InternetSetOptionW(
            std::ptr::null(),
            INTERNET_OPTION_SETTINGS_CHANGED,
            std::ptr::null(),
            0,
        );
        InternetSetOptionW(std::ptr::null(), INTERNET_OPTION_REFRESH, std::ptr::null(), 0);
    }
}

#[cfg(windows)]
fn open_internet_settings(
    access: windows_sys::Win32::System::Registry::REG_SAM_FLAGS,
) -> Result<windows_sys::Win32::System::Registry::HKEY, String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegOpenKeyExW, HKEY, HKEY_CURRENT_USER};

    let subkey = to_wide_null(INTERNET_SETTINGS_SUBKEY);
    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, access, &mut hkey) };
    if status != ERROR_SUCCESS {
        return Err(format!(
            "RegOpenKeyExW(Internet Settings) failed with error {status}"
        ));
    }
    Ok(hkey)
}

#[cfg(windows)]
fn reg_set_dword(
    hkey: windows_sys::Win32::System::Registry::HKEY,
    name: &str,
    value: u32,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegSetValueExW, REG_DWORD};

    let name_w = to_wide_null(name);
    let bytes = value.to_ne_bytes();
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_DWORD,
            bytes.as_ptr(),
            bytes.len() as u32,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({name}) failed with error {status}"));
    }
    Ok(())
}

#[cfg(windows)]
fn reg_set_sz(
    hkey: windows_sys::Win32::System::Registry::HKEY,
    name: &str,
    value: &str,
) -> Result<(), String> {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegSetValueExW, REG_SZ};

    let name_w = to_wide_null(name);
    let value_w = to_wide_null(value);
    let byte_len = (value_w.len() * std::mem::size_of::<u16>()) as u32;
    let status = unsafe {
        RegSetValueExW(
            hkey,
            name_w.as_ptr(),
            0,
            REG_SZ,
            value_w.as_ptr() as *const u8,
            byte_len,
        )
    };
    if status != ERROR_SUCCESS {
        return Err(format!("RegSetValueExW({name}) failed with error {status}"));
    }
    Ok(())
}

#[cfg(windows)]
struct RegKeyGuard(windows_sys::Win32::System::Registry::HKEY);

#[cfg(windows)]
impl Drop for RegKeyGuard {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Registry::RegCloseKey;
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

#[cfg(windows)]
fn enable_impl(port: u16) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::KEY_SET_VALUE;

    let hkey = RegKeyGuard(open_internet_settings(KEY_SET_VALUE)?);
    let proxy_server = format!("127.0.0.1:{port}");

    reg_set_sz(hkey.0, "ProxyServer", &proxy_server)?;
    reg_set_sz(hkey.0, "ProxyOverride", PROXY_OVERRIDE_VALUE)?;
    reg_set_dword(hkey.0, "ProxyEnable", 1)?;

    SYSPROXY_ENABLED_BY_US.store(true, Ordering::SeqCst);
    notify_internet_settings_changed();
    Ok(())
}

#[cfg(windows)]
fn set_proxy_enable_only(enabled: bool) -> Result<(), String> {
    use windows_sys::Win32::System::Registry::KEY_SET_VALUE;

    let hkey = RegKeyGuard(open_internet_settings(KEY_SET_VALUE)?);
    reg_set_dword(hkey.0, "ProxyEnable", if enabled { 1 } else { 0 })?;
    notify_internet_settings_changed();
    Ok(())
}

#[cfg(windows)]
fn disable_impl() -> Result<(), String> {
    let result = set_proxy_enable_only(false);
    if result.is_ok() {
        SYSPROXY_ENABLED_BY_US.store(false, Ordering::SeqCst);
    }
    result
}

#[cfg(windows)]
fn is_enabled_impl() -> bool {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{
        RegQueryValueExW, KEY_QUERY_VALUE, REG_DWORD, REG_VALUE_TYPE,
    };

    let Ok(hkey) = open_internet_settings(KEY_QUERY_VALUE) else {
        return false;
    };
    let hkey = RegKeyGuard(hkey);

    let name_w = to_wide_null("ProxyEnable");
    let mut value_type: REG_VALUE_TYPE = 0;
    let mut data: u32 = 0;
    let mut data_len: u32 = std::mem::size_of::<u32>() as u32;

    let status = unsafe {
        RegQueryValueExW(
            hkey.0,
            name_w.as_ptr(),
            std::ptr::null(),
            &mut value_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_len,
        )
    };

    status == ERROR_SUCCESS && value_type == REG_DWORD && data != 0
}

#[cfg(not(windows))]
fn enable_impl(_port: u16) -> Result<(), String> {
    SYSPROXY_ENABLED_BY_US.store(true, Ordering::SeqCst);
    Ok(())
}

#[cfg(not(windows))]
fn set_proxy_enable_only(_enabled: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(not(windows))]
fn disable_impl() -> Result<(), String> {
    SYSPROXY_ENABLED_BY_US.store(false, Ordering::SeqCst);
    Ok(())
}

#[cfg(not(windows))]
fn is_enabled_impl() -> bool {
    SYSPROXY_ENABLED_BY_US.load(Ordering::SeqCst)
}
