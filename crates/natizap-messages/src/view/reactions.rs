//! Who reacted to a message, and with what: everyone, or one emoji's
//! people. This account's own reaction is taken back from here.

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClickEvent, Context, Pixels, Point, SharedString, Stateful, Window, anchored,
    deferred, div, px, rgb,
};
use natizap_protocol::ChatId;
use natizap_ui::motion::rise_in;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Tr as _, fill};

use super::message_menu::MessagePopup;
use super::{ConversationView, ProfileRequested};
use crate::authors::Participant;
use crate::items::Bubble;
use crate::poll_view::{Faces, face};

const WIDTH: f32 = 300.0;
const MOST_HEIGHT: f32 = 360.0;

impl ConversationView {
    /// Shows at `position` who reacted to message `id`: with `emoji`, or
    /// everyone.
    pub(crate) fn show_reactions(
        &mut self,
        id: SharedString,
        emoji: Option<SharedString>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.close_popups(cx);
        self.message_popup = Some(MessagePopup::Reactions(id, emoji, position));
        cx.notify();
    }

    /// The people who reacted to `bubble`, with `emoji` when one is chosen;
    /// `None` once every reaction was taken back.
    pub(super) fn reactions_list(
        &self,
        bubble: &Bubble,
        emoji: Option<&SharedString>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if bubble.reactions.is_empty() {
            return None;
        }
        let theme = *cx.theme();
        // An emoji nobody holds any more gives way to everyone.
        let chosen = emoji.filter(|emoji| bubble.reactions.iter().any(|c| c.emoji == **emoji));
        let faces = self.faces_of(bubble.reactions.iter().flat_map(|chip| &chip.by), cx);
        let total: usize = bubble.reactions.iter().map(|chip| chip.by.len()).sum();
        let everyone = fill(cx.tr("All {count}"), &[("count", &total.to_string())]);
        let mut tabs = vec![(None, SharedString::from(everyone))];
        tabs.extend(bubble.reactions.iter().map(|chip| {
            let label = format!("{} {}", chip.emoji, chip.by.len());
            (Some(chip.emoji.clone()), label.into())
        }));
        let tabs = tabs.into_iter().map(|(emoji, label)| {
            let active = emoji.as_ref() == chosen;
            let id = bubble.id.clone();
            tab(label, active, theme).on_click(cx.listener(move |view, _, _, cx| {
                view.show_reactions(id.clone(), emoji.clone(), position, cx);
            }))
        });
        let tabs: Vec<_> = tabs.collect();
        let mut people: Vec<(&SharedString, &Participant)> = bubble
            .reactions
            .iter()
            .filter(|chip| chosen.is_none_or(|chosen| chip.emoji == *chosen))
            .flat_map(|chip| chip.by.iter().map(move |person| (&chip.emoji, person)))
            .collect();
        people.sort_by_key(|(_, person)| person.id.is_some());
        let rows: Vec<_> = people
            .into_iter()
            .enumerate()
            .map(|(place, (emoji, person))| {
                person_row(place, person, emoji, &faces, theme, cx)
                    .on_click(self.reaction_clicked(bubble, person, emoji, cx))
            })
            .collect();
        let view = cx.weak_entity();
        let panel = div()
            .occlude()
            .on_mouse_down_out(move |_, _, cx| {
                let _ = view.update(cx, Self::close_message_popup);
            })
            .w(px(WIDTH))
            .max_h(px(MOST_HEIGHT))
            .flex()
            .flex_col()
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .text_color(rgb(theme.text))
            .child(
                div()
                    .id("reaction-tabs")
                    .flex_none()
                    .flex()
                    .gap_1()
                    .p_2()
                    .overflow_x_scroll()
                    .children(tabs),
            )
            .child(
                div()
                    .id("reaction-people")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_1()
                    .pb_1()
                    .children(rows),
            );
        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.0))
                    .child(rise_in("reactions-in", panel, 6.0)),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }

    /// What a click on `person`'s row does: takes this account's own
    /// reaction back, or shows that person's profile.
    fn reaction_clicked(
        &self,
        bubble: &Bubble,
        person: &Participant,
        emoji: &SharedString,
        cx: &Context<Self>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let (bubble, emoji) = (bubble.clone(), emoji.clone());
        let profile = person.id.as_ref().map(|id| ProfileRequested {
            chat: self.phone_address(id, cx),
            seen_as: id.clone(),
            title: person.name.trim_start_matches("~ ").to_owned().into(),
            verified: false,
        });
        cx.listener(move |view, _, _, cx| {
            view.close_message_popup(cx);
            match &profile {
                Some(profile) => cx.emit(profile.clone()),
                None => view.react(&bubble, &emoji, cx),
            }
        })
    }

    /// The phone-number address of `person` in the open group, when it is
    /// known, as a LID tells less; else `person`.
    fn phone_address(&self, person: &ChatId, cx: &App) -> ChatId {
        self.log
            .read(cx)
            .group(self.pane)
            .and_then(|group| group.phones.iter().find(|(address, _)| address == person))
            .map_or_else(|| person.clone(), |(_, phone)| phone.clone())
    }
}

/// An emoji to narrow the list to, or everyone.
fn tab(label: SharedString, active: bool, theme: Theme) -> Stateful<gpui::Div> {
    div()
        .id(label.clone())
        .flex_none()
        .px_2p5()
        .py_1()
        .rounded(theme.capsule())
        .text_size(px(13.0))
        .text_color(rgb(if active { theme.text } else { theme.muted }))
        .when(active, |tab| tab.bg(rgb(theme.raised)))
        .hover(|tab| tab.bg(rgb(theme.raised)))
        .cursor_pointer()
        .child(label)
}

/// Someone who reacted, and their emoji.
fn person_row(
    place: usize,
    person: &Participant,
    emoji: &SharedString,
    faces: &Faces,
    theme: Theme,
    cx: &App,
) -> Stateful<gpui::Div> {
    div()
        .id(("reaction-person", place))
        .flex()
        .items_center()
        .gap_3()
        .px_2()
        .py_1p5()
        .rounded(theme.corner(8.0))
        .cursor_pointer()
        .hover(|row| row.bg(rgb(theme.raised)))
        .child(face(person, faces, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .text_size(px(14.0))
                .child(div().truncate().child(person.called(cx)))
                .when(person.id.is_none(), |name| {
                    name.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(rgb(theme.muted))
                            .child(cx.tr("Click to remove")),
                    )
                }),
        )
        .child(div().flex_none().text_size(px(20.0)).child(emoji.clone()))
}
