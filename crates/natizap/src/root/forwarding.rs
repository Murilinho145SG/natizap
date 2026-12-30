//! Forwarding messages and channel posts: the chats' picker asks where to,
//! and the message log sends them.

use gpui::prelude::*;
use gpui::{Context, Entity, Window};
use natizap_chats::{ChatPicker, ChatsPicked, PickerDismissed};
use natizap_messages::{ForwardRequested, MessageLog};
use natizap_ui::Tr as _;

use super::Root;

impl Root {
    /// Answers the conversations' forward requests with the chat picker.
    pub(super) fn follow_forwards(
        messages: &Entity<MessageLog>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe_in(
            messages,
            window,
            |root, _, request: &ForwardRequested, window, cx| {
                root.forward_through_picker(request.clone(), window, cx);
            },
        )
        .detach();
    }

    /// Asks which chats `request`'s messages go to, handing those chosen
    /// to the message log.
    pub(super) fn forward_through_picker(
        &mut self,
        request: ForwardRequested,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (chats, pictures) = (self.chats.clone(), self.pictures.clone());
        let picker = cx.new(|cx| {
            let picker = ChatPicker::new(cx.tr("Forward to"), chats, pictures, window, cx);
            match request.caption() {
                Some(caption) => picker.with_caption(caption, window, cx),
                None => picker,
            }
        });
        cx.subscribe(&picker, move |root, picker, ChatsPicked(chats), cx| {
            let request = match picker.read(cx).caption(cx) {
                Some(caption) => request.clone().with_caption(&caption),
                None => request.clone(),
            };
            root.messages
                .update(cx, |log, cx| log.forward(&request, chats.clone(), cx));
            root.picker = None;
            cx.notify();
        })
        .detach();
        cx.subscribe(&picker, |root, _, _: &PickerDismissed, cx| {
            root.picker = None;
            cx.notify();
        })
        .detach();
        self.picker = Some(picker);
        cx.notify();
    }
}
