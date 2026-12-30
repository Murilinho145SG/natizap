//! Packs: groups of stickers made here, each with a name and an author.
//! They stay on this computer; WhatsApp syncs only the favorites.

use std::path::PathBuf;

use gpui::{Context, SharedString};
use natizap_protocol::Sticker;

use super::{KeptSticker, StickerShelf, Write};
use crate::store::StoredPack;

/// Which pack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PackId(pub(super) i64);

/// Stickers kept together.
#[derive(Debug, Clone)]
pub struct Pack {
    /// Which one it is.
    pub id: PackId,
    /// What it is called.
    pub name: SharedString,
    /// Who made its stickers; empty when not said.
    pub author: SharedString,
    /// Its stickers, oldest first, each once.
    pub stickers: Vec<KeptSticker>,
}

impl Pack {
    /// Whether it has the sticker `hash`.
    #[must_use]
    pub fn holds(&self, hash: &str) -> bool {
        self.stickers.iter().any(|kept| kept.sticker.hash == hash)
    }

    fn stored(&self) -> StoredPack {
        StoredPack {
            id: self.id.0,
            name: self.name.to_string(),
            author: self.author.to_string(),
            stickers: self
                .stickers
                .iter()
                .map(|kept| kept.sticker.clone())
                .collect(),
        }
    }
}

impl StickerShelf {
    /// The packs, oldest first.
    #[must_use]
    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    /// Every sticker kept, among the favorites or in a pack, newest
    /// favorites first, each once.
    #[must_use]
    pub fn every_sticker(&self) -> Vec<&KeptSticker> {
        let mut seen = std::collections::HashSet::new();
        self.favorites()
            .chain(
                self.packs
                    .iter()
                    .flat_map(|pack| pack.stickers.iter().rev()),
            )
            .filter(|kept| seen.insert(kept.sticker.hash.as_str()))
            .collect()
    }

    /// Makes an empty pack.
    pub fn make_pack(&mut self, name: &str, author: &str, cx: &mut Context<Self>) -> PackId {
        let last = self.packs.iter().map(|pack| pack.id.0).max();
        let id = PackId(last.map_or(1, |last| last + 1));
        self.packs.push(Pack {
            id,
            name: name.to_owned().into(),
            author: author.to_owned().into(),
            stickers: Vec::new(),
        });
        self.pack_changed(id, cx);
        id
    }

    /// Calls the pack `id` by another name and author.
    pub fn rename_pack(&mut self, id: PackId, name: &str, author: &str, cx: &mut Context<Self>) {
        if let Some(pack) = self.packs.iter_mut().find(|pack| pack.id == id) {
            pack.name = name.to_owned().into();
            pack.author = author.to_owned().into();
        }
        self.pack_changed(id, cx);
    }

    /// Deletes the pack `id`; its stickers stay wherever else they are.
    pub fn delete_pack(&mut self, id: PackId, cx: &mut Context<Self>) {
        self.packs.retain(|pack| pack.id != id);
        self.write(Write::PackGone(id));
        cx.notify();
    }

    /// Puts `sticker` in the pack `id`, or takes it out. `file` is where it
    /// already is on disk, when a message brought it.
    pub fn set_in_pack(
        &mut self,
        id: PackId,
        sticker: Sticker,
        file: Option<PathBuf>,
        inside: bool,
        cx: &mut Context<Self>,
    ) {
        let hash = sticker.hash.clone();
        let kept = inside.then(|| self.with_files(sticker));
        let Some(pack) = self.packs.iter_mut().find(|pack| pack.id == id) else {
            return;
        };
        match kept {
            // Once in each pack, however often it is saved there.
            Some(_) if pack.holds(&hash) => return,
            Some(kept) => pack.stickers.push(kept),
            None => pack.stickers.retain(|kept| kept.sticker.hash != hash),
        }
        self.pack_changed(id, cx);
        if inside {
            if let Some(file) = file {
                self.copy_in(hash, file, cx);
            }
            self.fetch_missing(cx);
        }
    }

    /// Shows the packs the store kept.
    pub(super) fn show_packs(&mut self, packs: Vec<StoredPack>, cx: &mut Context<Self>) {
        self.packs = packs
            .into_iter()
            .map(|pack| Pack {
                id: PackId(pack.id),
                name: pack.name.into(),
                author: pack.author.into(),
                stickers: pack
                    .stickers
                    .into_iter()
                    .map(|sticker| self.with_files(sticker))
                    .collect(),
            })
            .collect();
        cx.notify();
    }

    /// Keeps every pack on disk as it is now.
    pub(super) fn keep_packs(&self) {
        for pack in &self.packs {
            self.write(Write::Pack(pack.stored()));
        }
    }

    fn pack_changed(&self, id: PackId, cx: &mut Context<Self>) {
        if let Some(pack) = self.packs.iter().find(|pack| pack.id == id) {
            self.write(Write::Pack(pack.stored()));
        }
        cx.notify();
    }
}
