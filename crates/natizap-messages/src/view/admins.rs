//! A group only its admins write in: what shows in place of the composer,
//! and its admins, each a click away from a chat of their own.

use gpui::prelude::*;
use gpui::{Context, Stateful, anchored, deferred, div, px, rgb};
use natizap_ui::motion::rise_in;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Tr as _, avatar};

use super::{ChatRequested, ConversationView};

const WIDTH: f32 = 300.0;
const MOST_HEIGHT: f32 = 320.0;

impl ConversationView {
    /// Why this account cannot write here, when only admins may and it is
    /// not one, and a way to write to one of them.
    pub(super) fn admins_only_notice(&self, cx: &mut Context<Self>) -> Option<Stateful<gpui::Div>> {
        let theme = *cx.theme();
        let group = self.log.read(cx).group(self.pane)?;
        if !group.admins_only || group.own_admin {
            return None;
        }
        let notice = if group.community_announcements {
            "Only community admins can send messages"
        } else {
            "Only admins can send messages"
        };
        // WhatsApp may keep a community's admins from its members.
        let known = !self.log.read(cx).admins(self.pane, cx).is_empty();
        Some(
            div()
                .id("composer")
                .flex_none()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_2()
                .px_4()
                .py_4()
                .text_size(px(13.5))
                .text_color(rgb(theme.muted))
                .child(cx.tr(notice))
                .when(known, |bar| {
                    bar.child(
                        div()
                            .id("message-admin")
                            .text_color(rgb(theme.link))
                            .cursor_pointer()
                            .hover(|link| link.opacity(0.8))
                            .on_click(cx.listener(|this, event: &gpui::ClickEvent, _, cx| {
                                this.close_popups(cx);
                                this.admins_at = Some(event.position());
                                cx.notify();
                            }))
                            .child(cx.tr("Message an admin")),
                    )
                }),
        )
    }

    /// The open group's admins, while listed: a click opens a chat with one.
    pub(super) fn admins_list(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let position = self.admins_at?;
        let theme = *cx.theme();
        let admins = self.log.read(cx).admins(self.pane, cx);
        let rows: Vec<_> = admins
            .into_iter()
            .enumerate()
            .map(|(place, admin)| {
                let picture = self
                    .pictures
                    .update(cx, |pictures, cx| pictures.picture(&admin.address, cx));
                let request = ChatRequested {
                    person: admin.chat,
                    title: Some(admin.name.trim_start_matches("~ ").to_owned().into()),
                };
                div()
                    .id(("admin", place))
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_1p5()
                    .rounded(theme.corner(8.0))
                    .cursor_pointer()
                    .hover(|row| row.bg(rgb(theme.raised)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.close_popups(cx);
                        cx.emit(request.clone());
                    }))
                    .child(avatar(
                        admin.address.as_str(),
                        &admin.name,
                        picture,
                        px(36.0),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(14.0))
                            .child(div().truncate().child(admin.name))
                            .children(admin.phone.map(|phone| {
                                div()
                                    .truncate()
                                    .text_size(px(12.0))
                                    .text_color(rgb(theme.muted))
                                    .child(phone)
                            })),
                    )
            })
            .collect();
        let view = cx.weak_entity();
        let panel = div()
            .id("admins")
            .occlude()
            .on_mouse_down_out(move |_, _, cx| {
                let _ = view.update(cx, Self::close_popups);
            })
            .w(px(WIDTH))
            .max_h(px(MOST_HEIGHT))
            .overflow_y_scroll()
            .p_1()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .text_color(rgb(theme.text))
            .children(rows);
        // Rises from the click, as the notice sits at the window's foot.
        Some(
            deferred(
                anchored()
                    .anchor(gpui::Anchor::BottomLeft)
                    .position(position)
                    .snap_to_window_with_margin(px(8.0))
                    .child(rise_in("admins-in", panel, 6.0)),
            )
            .with_priority(1),
        )
    }
}
