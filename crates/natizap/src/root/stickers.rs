//! Stickers between features: the favorites the stickers crate keeps, the
//! picker it draws inside the conversation, and the stickers people send
//! that the conversation offers to keep.

use gpui::prelude::*;
use gpui::{App, Context, Entity, WeakEntity, Window};
use natizap_messages::{
    ConversationView, MessageLog, Pane, StickerFavoriteToggled, StickerOfPhotoWanted,
    StickerPackWanted,
};
use natizap_stickers::{
    KeptSticker, PackChooser, PackChooserClosed, StickerMade, StickerMaker, StickerMakerClosed,
    StickerMakerWanted, StickerPicked, StickerPicker, StickerShelf,
};

use super::Root;

/// Where the stickers picked or made in one conversation go.
#[derive(Clone)]
pub(super) struct StickerOutlet {
    shelf: Entity<StickerShelf>,
    messages: Entity<MessageLog>,
    /// Weak: the pane's conversation goes when its pane closes.
    conversation: WeakEntity<ConversationView>,
    pane: Pane,
}

impl StickerOutlet {
    /// Sends `kept` to the chat, as the reply being written if there is
    /// one.
    fn send(&self, kept: KeptSticker, cx: &mut App) {
        // Closed since the sticker was started: no chat is its own to take.
        let Ok(reply) = self.conversation.update(cx, ConversationView::take_reply) else {
            return;
        };
        // A sticker still downloading shows from where it will land.
        let file = kept
            .file
            .unwrap_or_else(|| self.shelf.read(cx).file_for(&kept.sticker));
        let (sticker, sound_file) = (kept.sticker, kept.sound_file);
        self.messages.update(cx, |log, cx| {
            log.send_sticker(self.pane, sticker, Some(file), sound_file, reply, cx);
        });
    }
}

impl Root {
    /// Shows the dialog making a sticker, sent through `outlet`.
    fn make_sticker(
        &mut self,
        wanted: StickerMakerWanted,
        outlet: StickerOutlet,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let keeping = outlet.shelf.clone();
        let maker = cx.new(|cx| StickerMaker::new(keeping, wanted, window, cx));
        cx.subscribe(&maker, move |_, _, StickerMade(kept), cx| {
            outlet.send(kept.clone(), cx);
        })
        .detach();
        cx.subscribe(&maker, |root, _, _: &StickerMakerClosed, cx| {
            root.sticker_dialog = None;
            cx.notify();
        })
        .detach();
        self.sticker_dialog = Some(maker.into());
        cx.notify();
    }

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
        let outlet = StickerOutlet {
            shelf: shelf.clone(),
            messages: messages.clone(),
            conversation: conversation.downgrade(),
            pane,
        };
        let sending = outlet.clone();
        cx.subscribe(&picker, move |_, _, StickerPicked(kept), cx| {
            sending.send(kept.clone(), cx);
        })
        .detach();
        let making = outlet.clone();
        cx.subscribe_in(
            &picker,
            window,
            move |root, _, wanted: &StickerMakerWanted, window, cx| {
                root.make_sticker(wanted.clone(), making.clone(), window, cx);
            },
        )
        .detach();
        cx.subscribe_in(
            conversation,
            window,
            move |root, _, wanted: &StickerOfPhotoWanted, window, cx| {
                let wanted = StickerMakerWanted {
                    picture: Some(wanted.picture.clone()),
                };
                root.make_sticker(wanted, outlet.clone(), window, cx);
            },
        )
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
                    root.sticker_dialog = None;
                    cx.notify();
                })
                .detach();
                root.sticker_dialog = Some(chooser.into());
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
