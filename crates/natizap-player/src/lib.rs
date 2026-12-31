//! The video player the media carousel, status updates and channels play
//! videos on.
//!
//! Decoding and sound come from `natizap-playback`; this crate draws the
//! pictures and the controls, and keeps how loud videos play.

mod controls;
mod i18n;
mod view;
mod volume;

pub use i18n::PT_BR;
pub use view::{PlayerView, Steered};
pub use volume::Volume;
