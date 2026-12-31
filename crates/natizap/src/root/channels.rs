//! The Channels place: the channels followed beside, the open one's posts
//! in the chat's area.

use gpui::prelude::*;
use gpui::{Context, Window};
use natizap_channels::{
    ChannelFeed, ChannelPlayRequested, ChannelsPane, PhoneRequested, PostForwardRequested,
};
use natizap_messages::ForwardRequested;
use natizap_player::PlayerView;

use super::{Place, Root};

impl Root {
    /// Shows the Channels place in place of the chat list.
    pub(super) fn show_channels_place(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.places.channels.is_none() {
            let book = self.channels.clone();
            let list = cx.new(|cx| ChannelsPane::new(book.clone(), window, cx));
            let feed = cx.new(|cx| ChannelFeed::new(book.clone(), cx));
            cx.subscribe_in(
                &feed,
                window,
                |root, feed, play: &ChannelPlayRequested, _, cx| {
                    let volume = root.shared.volume.clone();
                    let player = cx.new(|cx| PlayerView::new(&play.file, volume, cx));
                    feed.update(cx, |feed, cx| {
                        feed.show_player(play.post, player.into(), cx);
                    });
                },
            )
            .detach();
            cx.subscribe_in(
                &feed,
                window,
                |root, _, PostForwardRequested(post), window, cx| {
                    let request = ForwardRequested::of(post.clone());
                    root.forward_through_picker(request, window, cx);
                },
            )
            .detach();
            cx.subscribe(&feed, |root, _, PhoneRequested(person), cx| {
                root.open_planned(person, cx);
            })
            .detach();
            // The chat's area follows the channel opened in the list.
            cx.observe(&book, |_, _, cx| cx.notify()).detach();
            self.places.channels = Some((list, feed));
        }
        self.own_shown = false;
        self.turn_to(Place::Channels, cx);
        cx.notify();
    }
}
