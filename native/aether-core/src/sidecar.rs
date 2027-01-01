use serde::{Deserialize, Serialize};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use core_client::{load_key_file, ClientConfig, CoreClient, DEFAULT_PORT, PROTOCOL_VERSION};
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

const SHARED_APP_ID: &str = "app.aether.vpn";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(20);
const READY_POLL_INTERVAL: Duration = Duration::from_millis(250);
const SHUTDOWN_RPC_TIMEOUT: Duration = Duration::from_secs(3);
const SHUTDOWN_EXIT_TIMEOUT: Duration = Duration::from_millis(2500);
const MIN_REAL_BINARY_BYTES: u64 = 1024;
const CORE_BUSY_MESSAGE: &str =
    "Core directory is busy — close another running Aether edition first";

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidecarState {
    Stopped,
    Starting,
    Running,
    Stopping,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SidecarInfo {
    pub state: SidecarState,
    pub pid: Option<u32>,
    pub rpc_port: u16,
    pub protocol_version: u8,
    pub job_object_active: bool,
    pub mock_mode: bool,
    pub last_error: Option<String>,
    pub binaries_present: bool,
}

pub type SidecarStatus = SidecarInfo;

impl Default for SidecarInfo {
    fn default() -> Self {
        Self {
            state: SidecarState::Stopped,
            pid: None,
            rpc_port: DEFAULT_PORT,
            protocol_version: PROTOCOL_VERSION,
            job_object_active: false,
            mock_mode: false,
            last_error: None,
            binaries_present: false,
        }
    }
}

/// Owned handle to a Win32 Job Object configured with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE`.
///
/// Storing the raw `HANDLE` as `isize` keeps the wrapper `Send + Sync` so it can live
/// safely inside async runtime state and guarantee child termination on process exit or drop.
#[cfg(windows)]
struct WinJobObject(isize);

#[cfg(windows)]
impl WinJobObject {
    fn create_kill_on_close() -> Result<Self, String> {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::JobObjects::{
            CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        };

        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return Err("CreateJobObjectW returned null handle".to_string());
            }

            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;

            let ok = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                &info as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION as *const core::ffi::c_void,
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );

            if ok == 0 {
                let err = std::io::Error::last_os_error();
                CloseHandle(job);
                return Err(format!("SetInformationJobObject failed: {err}"));
            }

            Ok(Self(job as isize))
        }
    }

    fn assign_process_handle(
        &self,
        process_handle: std::os::windows::io::RawHandle,
    ) -> Result<(), String> {
        use windows_sys::Win32::Foundation::HANDLE;
        use windows_sys::Win32::System::JobObjects::AssignProcessToJobObject;

        let ok = unsafe { AssignProcessToJobObject(self.0 as HANDLE, process_handle as HANDLE) };
        if ok == 0 {
            let err = std::io::Error::last_os_error();
            return Err(format!("AssignProcessToJobObject failed: {err}"));
        }
        Ok(())
    }
}

#[cfg(windows)]
impl Drop for WinJobObject {
    fn drop(&mut self) {
        use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
        if self.0 != 0 {
            unsafe {
                CloseHandle(self.0 as HANDLE);
            }
            self.0 = 0;
        }
    }
}

#[cfg(not(windows))]
struct WinJobObject;

struct RunningSidecar {
    child: Option<Child>,
    job: Option<WinJobObject>,
}

impl Drop for RunningSidecar {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = child.start_kill();
        }
        let _ = self.job.take();
    }
}

struct ClientCache {
    client: CoreClient,
    config: ClientConfig,
    data_dir: PathBuf,
}

#[derive(Clone)]
pub struct SidecarManager {
    status: Arc<RwLock<SidecarInfo>>,
    runtime: Arc<Mutex<Option<RunningSidecar>>>,
    client_cache: Arc<RwLock<Option<ClientCache>>>,
}

impl Default for SidecarManager {
    fn default() -> Self {
        Self::new()
    }
}

impl SidecarManager {
    pub fn new() -> Self {
        Self {
            status: Arc::new(RwLock::new(SidecarInfo::default())),
            runtime: Arc::new(Mutex::new(None)),
            client_cache: Arc::new(RwLock::new(None)),
        }
    }

    pub fn status(&self) -> SidecarInfo {
        self.status
            .read()
            .map(|guard| guard.clone())
            .unwrap_or_default()
    }

    pub fn client(&self) -> Result<CoreClient, String> {
        self.client_cache
            .read()
            .map_err(|_| "sidecar client lock poisoned".to_string())?
            .as_ref()
            .map(|cache| cache.client.clone())
            .ok_or_else(|| "VPN core is not running".to_string())
    }

    pub fn client_config(&self) -> Option<ClientConfig> {
        self.client_cache
            .read()
            .ok()
            .and_then(|guard| guard.as_ref().map(|cache| cache.config.clone()))
    }

    pub fn data_dir(&self) -> Option<PathBuf> {
        self.client_cache
            .read()
            .ok()
            .and_then(|guard| guard.as_ref().map(|cache| cache.data_dir.clone()))
    }

    pub async fn start(&self) -> Result<SidecarInfo, String> {
        // Fast path: if already running and child is still alive, return existing status.
        {
            let mut runtime_guard = self.runtime.lock().await;
            if let Some(running) = runtime_guard.as_mut() {
                if let Some(child) = running.child.as_mut() {
                    if matches!(child.try_wait(), Ok(None)) {
                        return Ok(self.status());
                    }
                }
                runtime_guard.take();
            }
        }

        let Some(bin_dir) = resolve_binaries_dir() else {
            let msg = "VPN core binaries directory not found".to_string();
            self.set_status(SidecarInfo {
                state: SidecarState::Failed,
                pid: None,
                rpc_port: DEFAULT_PORT,
                protocol_version: PROTOCOL_VERSION,
                job_object_active: false,
                mock_mode: true,
                last_error: Some(msg.clone()),
                binaries_present: false,
            });
            return Err(msg);
        };

        let binaries_present = binaries_look_real(&bin_dir);
        if !binaries_present {
            let msg = format!(
                "Core binaries missing or invalid in {}",
                bin_dir.display()
            );
            self.set_status(SidecarInfo {
                state: SidecarState::Failed,
                pid: None,
                rpc_port: DEFAULT_PORT,
                protocol_version: PROTOCOL_VERSION,
                job_object_active: false,
                mock_mode: true,
                last_error: Some(msg.clone()),
                binaries_present: false,
            });
            return Err(msg);
        }

        let data_dir = shared_core_data_dir()?;

        self.set_status(SidecarInfo {
            state: SidecarState::Starting,
            pid: None,
            rpc_port: DEFAULT_PORT,
            protocol_version: PROTOCOL_VERSION,
            job_object_active: false,
            mock_mode: false,
            last_error: None,
            binaries_present: true,
        });

        match spawn_and_wait(&bin_dir, &data_dir).await {
            Ok((child, job, client, config, status)) => {
                {
                    let mut cache_guard = self
                        .client_cache
                        .write()
                        .map_err(|_| "sidecar client lock poisoned".to_string())?;
                    *cache_guard = Some(ClientCache {
                        client,
                        config,
                        data_dir,
                    });
                }

                {
                    let mut runtime_guard = self.runtime.lock().await;
                    *runtime_guard = Some(RunningSidecar {
                        child: Some(child),
                        job,
                    });
                }

                self.set_status(status.clone());
                Ok(status)
            }
            Err(err) => {
                if let Ok(mut cache_guard) = self.client_cache.write() {
                    *cache_guard = None;
                }
                self.set_status(SidecarInfo {
                    state: SidecarState::Failed,
                    pid: None,
                    rpc_port: DEFAULT_PORT,
                    protocol_version: PROTOCOL_VERSION,
                    job_object_active: false,
                    mock_mode: false,
                    last_error: Some(err.clone()),
                    binaries_present: true,
                });
                Err(err)
            }
        }
    }

    pub async fn restart(&self) -> Result<SidecarInfo, String> {
        self.shutdown().await;
        self.start().await
    }

    pub async fn shutdown(&self) {
        self.update_status(|s| s.state = SidecarState::Stopping);

        let client = self
            .client_cache
            .write()
            .ok()
            .and_then(|mut guard| guard.take().map(|c| c.client));

        let mut running = self.runtime.lock().await.take();
        if let Some(ref mut proc_state) = running {
            terminate_process(&mut proc_state.child, client.as_ref()).await;
            drop(proc_state.job.take());
        }

        self.update_status(|s| {
            s.state = SidecarState::Stopped;
            s.pid = None;
            s.job_object_active = false;
        });
    }

    fn set_status(&self, new_status: SidecarInfo) {
        if let Ok(mut guard) = self.status.write() {
            *guard = new_status;
        }
    }

    fn update_status<F: FnOnce(&mut SidecarInfo)>(&self, f: F) {
        if let Ok(mut guard) = self.status.write() {
            f(&mut guard);
        }
    }
}

/// Returns `%LOCALAPPDATA%\app.aether.vpn` so all three editions share data & updates.
pub fn shared_app_data_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .map(|p| PathBuf::from(p).join("AppData").join("Local"))
        })
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")))
        .ok_or_else(|| "failed to resolve LOCALAPPDATA directory".to_string())?;
    Ok(strip_verbatim_prefix(&base.join(SHARED_APP_ID)))
}

/// Returns `%LOCALAPPDATA%\app.aether.vpn\aether_core`.
pub fn shared_core_data_dir() -> Result<PathBuf, String> {
    Ok(strip_verbatim_prefix(
        &shared_app_data_dir()?.join("aether_core"),
    ))
}

/// Checks whether `aether_core` appears empty/uninitialized while a legacy
/// data directory (`throne-data`) exists alongside it.
/// Never modifies or deletes any files.
pub fn detect_legacy_data_notice(data_dir: &Path) -> Option<String> {
    let parent = data_dir.parent()?;
    let legacy_dir = parent.join("throne-data");
    let legacy_has_data = legacy_dir.is_dir()
        && std::fs::read_dir(&legacy_dir)
            .ok()
            .and_then(|mut it| it.next())
            .is_some();
    if !legacy_has_data {
        return None;
    }

    let core_config_dir = data_dir.join("config");
    let core_has_data = core_config_dir.is_dir()
        && std::fs::read_dir(&core_config_dir)
            .ok()
            .and_then(|mut it| it.next())
            .is_some();
    if core_has_data {
        return None;
    }

    Some(
        "Legacy Aether Core data folder detected while aether_core is empty; existing data was left untouched."
            .to_string(),
    )
}

#[cfg(windows)]
fn process_is_core_instance(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, STILL_ACTIVE};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return std::io::Error::last_os_error().raw_os_error()
                == Some(ERROR_ACCESS_DENIED as i32);
        }

        let mut exit_code: u32 = 0;
        let alive = GetExitCodeProcess(handle, &mut exit_code) != 0
            && exit_code == STILL_ACTIVE as u32;
        if !alive {
            CloseHandle(handle);
            return false;
        }

        let mut buf = vec![0u16; 1024];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);

        if ok == 0 || len == 0 {
            return true;
        }

        let full_path = String::from_utf16_lossy(&buf[..len as usize]);
        let name = Path::new(&full_path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        name == "throne.exe" || name == "thronecore.exe"
    }
}

#[cfg(not(windows))]
fn process_is_core_instance(_pid: u32) -> bool {
    false
}

fn lock_holder_busy(data_dir: &Path) -> bool {
    let lock_path = data_dir.join("config").join(".lock");
    if !lock_path.exists() {
        return false;
    }

    match std::fs::read_to_string(&lock_path) {
        Ok(contents) => {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&contents) {
                if let Some(pid) = val.get("pid").and_then(serde_json::Value::as_u64) {
                    if let Ok(pid_u32) = u32::try_from(pid) {
                        if process_is_core_instance(pid_u32) {
                            return true;
                        }
                    }
                }
            }
            false
        }
        Err(err) => {
            #[cfg(windows)]
            {
                use windows_sys::Win32::Foundation::ERROR_SHARING_VIOLATION;
                if err.raw_os_error() == Some(ERROR_SHARING_VIOLATION as i32) {
                    return true;
                }
            }
            let _ = err;
            false
        }
    }
}

/// Strips Windows extended-length verbatim path prefixes (`\\?\` and `\\?\UNC\`)
/// so external executables, `current_dir`, and `wintun.dll`
/// always receive standard Win32 paths.
pub fn strip_verbatim_prefix(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let raw = path.to_string_lossy();
        if let Some(unc_rest) = raw.strip_prefix(r"\\?\UNC\") {
            return PathBuf::from(format!(r"\\{unc_rest}"));
        }
        if let Some(local_rest) = raw.strip_prefix(r"\\?\") {
            return PathBuf::from(local_rest);
        }
    }
    path.to_path_buf()
}

pub fn resolve_binaries_dir() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::with_capacity(6);

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(strip_verbatim_prefix(&exe_dir.join("binaries")));
            candidates.push(strip_verbatim_prefix(exe_dir));
            candidates.push(strip_verbatim_prefix(
                &exe_dir.join("..").join("src-tauri").join("binaries"),
            ));
            candidates.push(strip_verbatim_prefix(
                &exe_dir
                    .join("..")
                    .join("..")
                    .join("..")
                    .join("src-tauri")
                    .join("binaries"),
            ));
        }
    }

    candidates.push(strip_verbatim_prefix(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("src-tauri")
            .join("binaries"),
    ));

    if let Some(real) = candidates.iter().find(|dir| binaries_look_real(dir)) {
        return Some(real.clone());
    }

    candidates.into_iter().find(|dir| dir.is_dir())
}

pub fn binaries_look_real(bin_dir: &Path) -> bool {
    let is_real_file = |name: &str| {
        std::fs::metadata(bin_dir.join(name))
            .map(|meta| meta.is_file() && meta.len() > MIN_REAL_BINARY_BYTES)
            .unwrap_or(false)
    };

    is_real_file("Throne.exe") && is_real_file("ThroneCore.exe")
}

fn select_rpc_port() -> Result<u16, String> {
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", DEFAULT_PORT)) {
        let port = listener
            .local_addr()
            .map_err(|err| format!("failed to read bound port: {err}"))?
            .port();
        return Ok(port);
    }

    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|err| format!("failed to allocate ephemeral loopback port: {err}"))?;
    let port = listener
        .local_addr()
        .map_err(|err| format!("failed to read ephemeral port: {err}"))?
        .port();
    Ok(port)
}

async fn spawn_and_wait(
    bin_dir: &Path,
    data_dir: &Path,
) -> Result<
    (
        Child,
        Option<WinJobObject>,
        CoreClient,
        ClientConfig,
        SidecarInfo,
    ),
    String,
> {
    let bin_dir = strip_verbatim_prefix(bin_dir);
    let data_dir = strip_verbatim_prefix(data_dir);

    tokio::fs::create_dir_all(&data_dir).await.map_err(|err| {
        format!(
            "failed to create data dir {}: {err}",
            data_dir.display()
        )
    })?;

    if lock_holder_busy(&data_dir) {
        return Err(CORE_BUSY_MESSAGE.to_string());
    }

    let rpc_port = select_rpc_port()?;
    let core_exe = strip_verbatim_prefix(&bin_dir.join("Throne.exe"));
    let listen_addr = format!("127.0.0.1:{rpc_port}");

    let mut cmd = Command::new(&core_exe);
    cmd.current_dir(&bin_dir)
        .arg("--headless")
        .arg("--data-dir")
        .arg(&data_dir)
        .arg("--api-listen")
        .arg(&listen_addr)
        .arg("--restart-mode")
        .arg("exit")
        .arg("--no-resume")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|err| format!("failed to spawn {}: {err}", core_exe.display()))?;

    let pid = child.id();

    #[cfg(windows)]
    let (job, job_object_active) = match WinJobObject::create_kill_on_close() {
        Ok(job_obj) => {
            if let Some(raw_handle) = child.raw_handle() {
                if job_obj.assign_process_handle(raw_handle).is_ok() {
                    (Some(job_obj), true)
                } else {
                    (Some(job_obj), false)
                }
            } else {
                (Some(job_obj), false)
            }
        }
        Err(_) => (None, false),
    };

    #[cfg(not(windows))]
    let (job, job_object_active): (Option<WinJobObject>, bool) = (None, false);

    let key_path = data_dir.join("config").join("api.key");
    let wait_result = wait_for_ready(&mut child, &key_path, rpc_port, &data_dir).await;

    match wait_result {
        Ok((client, config)) => {
            let status = SidecarInfo {
                state: SidecarState::Running,
                pid,
                rpc_port,
                protocol_version: PROTOCOL_VERSION,
                job_object_active,
                mock_mode: false,
                last_error: None,
                binaries_present: true,
            };
            Ok((child, job, client, config, status))
        }
        Err(err) => {
            let mut opt_child = Some(child);
            terminate_process(&mut opt_child, None).await;
            drop(job);
            Err(err)
        }
    }
}

async fn wait_for_ready(
    child: &mut Child,
    key_path: &Path,
    rpc_port: u16,
    data_dir: &Path,
) -> Result<(CoreClient, ClientConfig), String> {
    let deadline = Instant::now() + STARTUP_TIMEOUT;
    let mut cached_client: Option<(CoreClient, ClientConfig)> = None;
    let mut last_err = String::from("waiting for api.key");

    while Instant::now() < deadline {
        if let Some(exit_status) = child
            .try_wait()
            .map_err(|err| format!("failed to poll core exit status: {err}"))?
        {
            if lock_holder_busy(data_dir) {
                return Err(CORE_BUSY_MESSAGE.to_string());
            }
            return Err(format!(
                "Aether Core exited prematurely during startup with {exit_status}. If another Aether edition is open, close it first."
            ));
        }

        if cached_client.is_none() {
            match load_key_file(key_path) {
                Ok(key) => {
                    let config = ClientConfig::localhost(rpc_port, key);
                    let client = CoreClient::new(config.clone());
                    cached_client = Some((client, config));
                }
                Err(err) => {
                    last_err = format!(
                        "waiting for valid api.key at {}: {err}",
                        key_path.display()
                    );
                }
            }
        }

        if let Some((ref client, ref config)) = cached_client {
            match client.get_status().await {
                Ok(_) => return Ok((client.clone(), config.clone())),
                Err(err) => {
                    last_err = format!(
                        "waiting for core RPC readiness on 127.0.0.1:{rpc_port}: {err}"
                    );
                }
            }
        }

        tokio::time::sleep(READY_POLL_INTERVAL).await;
    }

    Err(format!(
        "timed out after {}s waiting for core RPC ({last_err})",
        STARTUP_TIMEOUT.as_secs()
    ))
}

async fn terminate_process(child: &mut Option<Child>, client: Option<&CoreClient>) {
    if let Some(rpc_client) = client {
        let _ = tokio::time::timeout(SHUTDOWN_RPC_TIMEOUT, rpc_client.shutdown()).await;
    }

    if let Some(proc_child) = child.as_mut() {
        let exited = tokio::time::timeout(SHUTDOWN_EXIT_TIMEOUT, proc_child.wait()).await;
        if !matches!(exited, Ok(Ok(_))) {
            let _ = proc_child.start_kill();
            let _ = tokio::time::timeout(Duration::from_secs(2), proc_child.wait()).await;
        }
    }

    child.take();
}
