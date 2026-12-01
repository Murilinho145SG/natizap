//! Choosing several messages to act on together, as the phone's "Select":
//! each click marks or unmarks one, and a bar in place of the composer
//! copies, stars, forwards or deletes them all.

use std::collections::HashSet;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, ClipboardItem, Context, Div, MouseButton, SharedString, WeakEntity, Window,
    div, px, rgb, svg,
};
use natizap_ui::Tr as _;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{AlertDialog, Button, ButtonVariant, Icon, fill};

use super::{ConversationView, author_name};
use crate::items::{Body, Bubble, Item};
use crate::log::MessageLog;
use crate::selection::{text_of, transcript};

/// The messages marked, while choosing.
#[derive(Debug, Clone, Default)]
pub(super) struct Marking {
    ids: HashSet<SharedString>,
    /// Asking how to delete them.
    deleting: bool,
}

impl Marking {
    /// Whether message `id` is marked.
    pub(super) fn holds(&self, id: &str) -> bool {
        self.ids.contains(id)
    }
}

impl ConversationView {
    /// Starts choosing messages, with `id` marked.
    pub(crate) fn start_marking(&mut self, id: SharedString, cx: &mut Context<Self>) {
        self.selection = None;
        self.marking = Some(Marking {
            ids: HashSet::from([id]),
            deleting: false,
        });
        cx.notify();
    }

    /// Stops choosing. Returns whether messages were being chosen.
    pub(super) fn end_marking(&mut self, cx: &mut Context<Self>) -> bool {
        let was = self.marking.take().is_some();
        if was {
            cx.notify();
        }
        was
    }

    /// Marks message `id`, or unmarks it; unmarking the last one stops
    /// choosing.
    fn toggle_mark(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let Some(marking) = self.marking.as_mut() else {
            return;
        };
        if !marking.ids.remove(id) {
            marking.ids.insert(id.clone());
        }
        if marking.ids.is_empty() {
            self.marking = None;
        }
        cx.notify();
    }

    /// The marked messages, top to bottom.
    fn marked(&self, cx: &App) -> Vec<Bubble> {
        let Some(marking) = &self.marking else {
            return Vec::new();
        };
        self.log
            .read(cx)
            .items(self.pane)
            .iter()
            .filter_map(|item| match item {
                Item::Bubble(bubble) if marking.holds(&bubble.id) => Some(bubble.as_ref().clone()),
                _ => None,
            })
            .collect()
    }

    /// The marked messages' text, ready to paste.
    fn copy_marked(&mut self, cx: &mut Context<Self>) {
        let marked = self.marked(cx);
        let chat = self
            .log
            .read(cx)
            .open_chat(self.pane)
            .map_or_default(|chat| chat.title.clone());
        let parts: Vec<(&Bubble, &str)> = marked
            .iter()
            .filter_map(|bubble| Some((bubble, text_of(bubble)?)))
            .collect();
        if let Some(text) = transcript(&parts, |bubble| author_name(bubble, &chat, cx)) {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
        }
        self.end_marking(cx);
    }

    /// Stars them all, or unstars them when all are starred already.
    fn star_marked(&mut self, cx: &mut Context<Self>) {
        let marked = self.marked(cx);
        let star = !marked.iter().all(|bubble| bubble.starred);
        self.log.update(cx, |log, cx| {
            for bubble in marked.iter().filter(|bubble| bubble.starred != star) {
                let sender = bubble.participant.clone();
                log.set_starred(
                    self.pane,
                    bubble.id.to_string(),
                    bubble.from_me,
                    sender.as_ref(),
                    star,
                    cx,
                );
            }
        });
        self.end_marking(cx);
    }

    fn forward_marked(&mut self, cx: &mut Context<Self>) {
        let forwarded = self
            .marked(cx)
            .iter()
            .filter(|bubble| !matches!(bubble.body, Body::Deleted))
            .map(Bubble::forwarded)
            .collect();
        MessageLog::request_forward(&self.log, forwarded, cx);
        self.end_marking(cx);
    }

    fn delete_marked(&mut self, for_everyone: bool, cx: &mut Context<Self>) {
        let marked = self.marked(cx);
        self.log.update(cx, |log, cx| {
            for bubble in marked {
                let id = bubble.id.to_string();
                if for_everyone {
                    log.delete_for_everyone(self.pane, id, cx);
                } else {
                    log.delete_for_me(
                        self.pane,
                        id,
                        bubble.from_me,
                        bubble.participant.as_ref(),
                        cx,
                    );
                }
            }
        });
        self.end_marking(cx);
    }

    /// `row`, the message `id` as the list draws it, with a round check
    /// before it while choosing; a click anywhere on it marks or unmarks
    /// it instead of doing what it would.
    pub(super) fn markable(
        row: AnyElement,
        id: &SharedString,
        marked: bool,
        view: &WeakEntity<Self>,
        theme: Theme,
    ) -> AnyElement {
        let (view, id) = (view.clone(), id.clone());
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_3()
            .pl_2()
            .rounded_lg()
            .cursor_pointer()
            .when(marked, |row| row.bg(theme.selection))
            // Caught on the way down, so links, media and menus inside the
            // message do not take the click.
            .capture_any_mouse_down(move |event, _, cx| {
                cx.stop_propagation();
                if event.button == MouseButton::Left {
                    let _ = view.update(cx, |view, cx| view.toggle_mark(&id, cx));
                }
            })
            .child(check(marked, theme))
            .child(div().flex_1().min_w_0().child(row))
            .into_any_element()
    }

    /// The bar in place of the composer while choosing.
    pub(super) fn marking_bar(&self, cx: &mut Context<Self>) -> Option<Div> {
        let marking = self.marking.as_ref()?;
        let theme = *cx.theme();
        let marked = self.marked(cx);
        let any_text = marked.iter().any(|bubble| text_of(bubble).is_some());
        let action = |id: &'static str, icon: Icon, tip: &'static str| {
            Button::new(id)
                .icon(icon)
                .variant(ButtonVariant::Ghost)
                .round()
                .tooltip(tip)
        };
        Some(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap_2()
                .px_4()
                .py_3()
                .bg(rgb(theme.panel))
                .border_t_1()
                .border_color(rgb(theme.line))
                .child(
                    action("marking-close", Icon::Close, cx.tr("Cancel")).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.end_marking(cx);
                        },
                    )),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(14.0))
                        .text_color(rgb(theme.text))
                        .child(match marking.ids.len() {
                            1 => cx.tr("1 selected").to_owned(),
                            count => {
                                fill(cx.tr("{count} selected"), &[("count", &count.to_string())])
                            }
                        }),
                )
                .when(any_text, |bar| {
                    bar.child(
                        action("marking-copy", Icon::Copy, cx.tr("Copy"))
                            .on_click(cx.listener(|this, _, _, cx| this.copy_marked(cx))),
                    )
                })
                .child(
                    action("marking-star", Icon::Star, cx.tr("Star"))
                        .on_click(cx.listener(|this, _, _, cx| this.star_marked(cx))),
                )
                .child(
                    action("marking-forward", Icon::Forward, cx.tr("Forward"))
                        .on_click(cx.listener(|this, _, _, cx| this.forward_marked(cx))),
                )
                .child(
                    action("marking-delete", Icon::Trash, cx.tr("Delete")).on_click(cx.listener(
                        |this, _, _, cx| {
                            if let Some(marking) = this.marking.as_mut() {
                                marking.deleting = true;
                                cx.notify();
                            }
                        },
                    )),
                ),
        )
    }

    /// Asks how to delete the marked messages: for everyone only when all
    /// are this account's own and not deleted yet.
    pub(super) fn marking_dialog(&self, cx: &mut Context<Self>) -> Option<AlertDialog> {
        if !self.marking.as_ref()?.deleting {
            return None;
        }
        let marked = self.marked(cx);
        let view = cx.weak_entity();
        let close = {
            let view = view.clone();
            move |_: &mut Window, cx: &mut App| {
                let _ = view.update(cx, |view, cx| {
                    if let Some(marking) = view.marking.as_mut() {
                        marking.deleting = false;
                        cx.notify();
                    }
                });
            }
        };
        let all_mine = marked
            .iter()
            .all(|bubble| bubble.from_me && !matches!(bubble.body, Body::Deleted));
        let title = match marked.len() {
            1 => cx.tr("Delete message?").to_owned(),
            count => fill(
                cx.tr("Delete {count} messages?"),
                &[("count", &count.to_string())],
            ),
        };
        let mut dialog = AlertDialog::new(title, close.clone())
            .description(cx.tr(if all_mine {
                "Delete them for everyone in this chat, or only from your devices."
            } else {
                "They are deleted from your devices; others still see them."
            }))
            .action(cx.tr("Cancel"), ButtonVariant::Ghost, close);
        {
            let view = view.clone();
            dialog = dialog.action(
                cx.tr("Delete for me"),
                ButtonVariant::Secondary,
                move |_, cx| {
                    let _ = view.update(cx, |view, cx| view.delete_marked(false, cx));
                },
            );
        }
        if all_mine {
            dialog = dialog.action(
                cx.tr("Delete for everyone"),
                ButtonVariant::Danger,
                move |_, cx| {
                    let _ = view.update(cx, |view, cx| view.delete_marked(true, cx));
                },
            );
        }
        Some(dialog)
    }
}

/// A round check: filled in the accent when marked.
fn check(marked: bool, theme: Theme) -> Div {
    div()
        .size(px(20.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(rgb(if marked { theme.accent } else { theme.muted }))
        .when(marked, |check| {
            check.bg(rgb(theme.accent)).child(
                svg()
                    .path(Icon::Check.path())
                    .size(px(12.0))
                    .text_color(rgb(theme.accent_ink)),
            )
        })
}
