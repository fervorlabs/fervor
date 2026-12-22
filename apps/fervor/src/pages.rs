//! Pages and cards of the launcher's window that have a file of their own.

mod controls;
mod crash;
mod health;
mod saves;
mod settings;

pub use controls::ControlsView;
pub use saves::SavesView;
pub use settings::SettingsView;
