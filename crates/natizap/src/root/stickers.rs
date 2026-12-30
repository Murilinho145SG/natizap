//! Stickers between features: the favorites the stickers crate keeps, the
//! picker it draws inside the conversation, and the stickers people send
//! that the conversation offers to keep.

use gpui::prelude::*;
use gpui::{Context, Entity, Window};
use natizap_messages::{
    ConversationView, MessageLog, Pane, StickerFavoriteToggled, StickerPackWanted,
};
use natizap_stickers::{
    PackChooser, PackChooserClosed, StickerPicked, StickerPicker, StickerShelf,
};

use super::Root;

impl Root {
    /// Hands the conversation the sticker picker, sends what is picked,
    /// tells it which stickers are favorites, keeps the ones it asks to
    /// and asks which packs a sticker goes in.
    pub(super) fn share_stickers(
        shelf: &Entity<StickerShelf>,
        conversation: &Entity<ConversationView>,
        pane: Pane,
        messages: &Entity<MessageLog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let picker = cx.new(|cx| StickerPicker::new(shelf.clone(), cx));
        conversation.update(cx, |conversation, _| {
            conversation.set_sticker_picker(picker.clone().into());
        });

        // The tray stays open after a sticker is sent, as on the phone, to
        // send another.
        let (sending, files) = (messages.clone(), shelf.clone());
        let replying = conversation.downgrade();
        cx.subscribe(&picker, move |_, _, StickerPicked(kept), cx| {
            let kept = kept.clone();
            // A sticker still downloading shows from where it will land.
            let file = kept
                .file
                .unwrap_or_else(|| files.read(cx).file_for(&kept.sticker));
            let reply = replying
                .update(cx, ConversationView::take_reply)
                .ok()
                .flatten();
            let (sticker, sound_file) = (kept.sticker, kept.sound_file);
            sending.update(cx, |log, cx| {
                log.send_sticker(pane, sticker, Some(file), sound_file, reply, cx);
            });
        })
        .detach();

        // Weak: the pane's conversation goes when its pane closes.
        let telling = conversation.downgrade();
        cx.observe(shelf, move |_, shelf, cx| {
            let hashes = shelf.read(cx).hashes();
            let _ = telling.update(cx, |conversation, cx| {
                conversation.set_favorite_stickers(hashes, cx);
            });
        })
        .detach();

        let packing = shelf.clone();
        cx.subscribe_in(
            conversation,
            window,
            move |root, _, wanted: &StickerPackWanted, window, cx| {
                let (shelf, wanted) = (packing.clone(), wanted.clone());
                let chooser =
                    cx.new(|cx| PackChooser::new(shelf, wanted.sticker, wanted.file, window, cx));
                cx.subscribe(&chooser, |root, _, _: &PackChooserClosed, cx| {
                    root.pack_chooser = None;
                    cx.notify();
                })
                .detach();
                root.pack_chooser = Some(chooser);
                cx.notify();
            },
        )
        .detach();

        let keeping = shelf.clone();
        cx.subscribe(
            conversation,
            move |_, _, toggled: &StickerFavoriteToggled, cx| {
                let toggled = toggled.clone();
                keeping.update(cx, |shelf, cx| {
                    shelf.set_favorite(toggled.sticker, toggled.file, toggled.favorite, cx);
                });
            },
        )
        .detach();
    }
}
