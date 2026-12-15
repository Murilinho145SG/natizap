#![cfg(target_os = "windows")]

mod clipboard;
mod destination_list;
mod dialog;
mod direct_manipulation;
mod direct_write;
mod directx_atlas;
mod directx_devices;
mod directx_renderer;
mod dispatcher;
mod display;
mod events;
mod keyboard;
mod platform;
mod system_notifications;
mod system_settings;
mod util;
mod vsync;
mod window;
mod wrapper;

pub(crate) use clipboard::*;
pub(crate) use destination_list::*;
// natizap: only `DirectWriteTextSystem` is re-exported from `direct_write`
// (see the `test-support` export below), not its whole surface.
#[cfg(not(feature = "test-support"))]
pub(crate) use direct_write::DirectWriteTextSystem;
pub(crate) use directx_atlas::*;
pub(crate) use directx_devices::*;
pub(crate) use directx_renderer::*;
pub(crate) use dispatcher::*;
pub(crate) use display::*;
pub(crate) use events::*;
pub(crate) use keyboard::*;
pub(crate) use platform::*;
pub(crate) use system_notifications::*;
pub(crate) use system_settings::*;
pub(crate) use util::*;
pub(crate) use vsync::*;
pub(crate) use window::*;
pub(crate) use wrapper::*;

pub use platform::WindowsPlatform;

// natizap: exported only for tests, so natizap-ui's right-to-left test can
// drive DirectWrite on Windows as it drives cosmic-text on Linux.
#[cfg(feature = "test-support")]
pub use direct_write::DirectWriteTextSystem;

pub(crate) use windows::Win32::Foundation::HWND;
