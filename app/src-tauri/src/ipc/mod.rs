//! The narrow, typed surface between the UI and the core (ADR-0012).

pub mod auto_sync;
pub mod biometric_service;
pub mod commands;
pub mod device_settings;
pub mod dto;
pub mod error;
pub mod folder_service;
#[cfg(test)]
mod no_secrets;
mod picker_excuse;
#[cfg(test)]
mod registration;
pub mod service;
pub mod sync_file;
pub mod sync_service;
#[cfg(test)]
mod sync_service_tests;
