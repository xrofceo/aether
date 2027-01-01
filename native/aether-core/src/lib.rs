//! Shared, Tauri-free core library for Aether native and lite desktop editions.

pub mod elevation;
pub mod engine;
pub mod sidecar;
pub mod smart;
pub mod sysproxy;
pub mod updater;

pub use engine::{
    AetherEngine, EngineSnapshot, SimpleConnection, SimpleGroup, SimpleProfile, SimpleRoute,
};
pub use sidecar::{SidecarInfo, SidecarManager, SidecarState, SidecarStatus};
pub use sysproxy::SysProxyManager;
pub use updater::{UpdateInfo, UpdateProgress};
