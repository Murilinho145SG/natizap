//! The video player the media carousel plays videos on.
//!
//! Decoding and sound come from `natizap-playback`; this crate draws the
//! pictures and the controls.

mod i18n;
mod view;

pub use i18n::PT_BR;
pub use view::PlayerView;
