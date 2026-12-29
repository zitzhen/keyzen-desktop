//! Keyzen Desktop library: sync network client, settings storage and the QML
//! backend object used by the native shell.

pub mod backend;
pub mod client;
pub mod settings;
pub mod qml_resources;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
