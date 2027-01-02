//! Shared, Tauri-free core library for Aether native and lite desktop editions.

pub mod backup;
pub mod diagnostics;
pub mod elevation;
pub mod engine;
pub mod sidecar;
pub mod smart;
pub mod sysproxy;
pub mod updater;

pub use backup::{
    parse_backup, serialize_backup, AetherBackup, BackupGroup, BackupRoute, BACKUP_FORMAT_VERSION,
};
pub use diagnostics::DiagnosticsResult;
pub use engine::{
    AetherEngine, AppTrafficStat, EngineSnapshot, SimpleConnection, SimpleGroup, SimpleProfile,
    SimpleRoute,
};
pub use sidecar::{SidecarInfo, SidecarManager, SidecarState, SidecarStatus};
pub use smart::foreground_process_name;
pub use sysproxy::SysProxyManager;
pub use updater::{UpdateInfo, UpdateProgress};
