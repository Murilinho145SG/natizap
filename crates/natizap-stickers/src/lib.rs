//! Stickers: the account's favorites, read from WhatsApp and kept on disk,
//! the packs made here, and the picker to send one from.
//!
//! [`StickerShelf`] keeps the favorites in sync with the phone, the packs,
//! and the files of both downloaded; [`StickerPicker`] shows them to pick
//! one, emitting [`StickerPicked`]; [`PackChooser`] asks which packs a
//! sticker goes in; [`StickerMaker`] makes one of a photo, or of another
//! sticker, with words and a sound if wanted.

mod frames;
mod i18n;
mod maker;
mod making;
mod packing;
mod picker;
mod playing;
mod shelf;
mod store;
mod words;

pub use i18n::PT_BR;
pub use maker::{StickerMade, StickerMaker, StickerMakerClosed, StickerMakerWanted};
pub use packing::{PackChooser, PackChooserClosed};
pub use picker::{StickerPicked, StickerPicker};
pub use shelf::{KeptSticker, Pack, PackId, StickerShelf};
