pub use sen614_core::{error, services};

pub mod config;
pub mod core;
pub mod fusion;
pub mod i18n;
pub mod ui;

pub const DISPLAY_NAME: &str = concat!("Sen614 ", env!("CARGO_PKG_VERSION"), " \"Hermes\"");
