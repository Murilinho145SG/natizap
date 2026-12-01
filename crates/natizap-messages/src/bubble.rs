//! How each row of a conversation looks.

use gpui::prelude::*;
use gpui::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, Div, FontWeight, Hsla, MouseButton,
    SharedString, Stateful, WeakEntity, div, point, px, relative, rgb, svg,
};
use natizap_protocol::{ContentKind, Extra, Forwarding};
use natizap_ui::motion::ease_out;
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, avatar};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use crate::authors::Author;
use crate::call_bubble::call_body;
use crate::extra_view::{render_buttons, render_extra};
use crate::items::{Body, Bubble, Item, MediaView, QuotePreview};
use crate::log::Transcript;
use crate::media_view::render_media;
use crate::message::Delivery;
use crate::poll_view::Faces;
use crate::quote::{name_and_phone, quoted};
use crate::rich_text::{TextFocus, rich_text};
use crate::selection::selectable;
use crate::view::transcript_line;
use crate::view::{ConversationView, ProfileRequested};
use crate::voice::VoiceUi;

mod actions;
mod pictures;

use actions::{hover_actions, quick_reactions, reaction_chips};
use pictures::{album_bubble, picture_bubble, sticker_bubble};

/// How attachments show in this draw: the voice note playing, and the
/// downloads under way and how far along each is, by message id.
pub(crate) struct Attachments {
    pub(crate) voice: VoiceUi,
    pub(crate) downloads: HashMap<String, f32>,
    /// The pictures of people who voted on polls.
    pub(crate) faces: Faces,
    /// The theme drawn in.
    pub(crate) theme: Theme,
    /// What voice notes say, by message id.
    pub(crate) transcripts: Arc<HashMap<String, Transcript>>,
}

impl Attachments {
    fn progress(&self, media: &MediaView) -> Option<f32> {
        self.downloads.get(&media.fetch.message_id).copied()
    }
}
use crate::voice_view::render_voice;

/// Size of a group sender's picture beside their messages.
const SENDER_PICTURE: f32 = 28.0;

/// Quick reactions offered on every bubble, as in WhatsApp.
pub(crate) const QUICK_REACTIONS: [&str; 6] = ["👍", "❤️", "😂", "😮", "😢", "🙏"];

/// How long a message gone to stays lit up.
pub(crate) const LIT_FOR: Duration = Duration::from_millis(1600);

/// A bubble just gone to: its rim glows in the accent and fades back,
/// marking where the eye should land without moving anything around it.
fn lit_up(id: &str, shape: Div, theme: Theme) -> AnyElement {
    shape
        .with_animation(
            SharedString::from(format!("lit-{id}")),
            Animation::new(LIT_FOR).with_easing(ease_out),
            move |shape, delta| {
                let mut rim: Hsla = rgb(theme.accent).into();
                rim.a = 1.0 - delta;
                let mut glow = rim;
                glow.a = 0.5 * (1.0 - delta);
                shape.border_color(rim).shadow(vec![BoxShadow {
                    color: glow,
                    offset: point(px(0.0), px(0.0)),
                    blur_radius: px(16.0),
                    spread_radius: px(1.0),
                    inset: false,
                }])
            },
        )
        .into_any_element()
}

/// A day's name, as it heads the day's messages.
pub(crate) fn day_pill(label: SharedString, theme: Theme) -> Div {
    div()
        .px_3()
        .py_1()
        .rounded_full()
        .bg(rgb(theme.panel))
        .text_size(px(12.0))
        .text_color(rgb(theme.muted))
        .child(label)
}

pub(crate) fn render_item(
    item: &Item,
    view: &WeakEntity<ConversationView>,
    reacting: Option<&SharedString>,
    shown: &Attachments,
    focus: &TextFocus,
    picture: Option<PathBuf>,
    lit: bool,
) -> AnyElement {
    let theme = shown.theme;
    match item {
        Item::Day(label) => div()
            .w_full()
            .flex()
            .justify_center()
            .pt_4()
            .pb_2()
            .child(day_pill(label.clone(), theme))
            .into_any_element(),
        Item::Bubble(bubble) => render_bubble(
            bubble,
            view,
            reacting.is_some_and(|id| *id == bubble.id),
            shown,
            focus,
            picture,
            lit,
        ),
    }
}

fn render_bubble(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    reacting: bool,
    shown: &Attachments,
    focus: &TextFocus,
    picture: Option<PathBuf>,
    lit: bool,
) -> AnyElement {
    let theme = shown.theme;
    // In groups, others' messages make room on the left for their sender's
    // picture, shown beside the first of a burst, as on the phone.
    let gutter = bubble
        .sender
        .as_ref()
        .filter(|_| !bubble.from_me)
        .map(|sender| {
            div().w(px(SENDER_PICTURE)).flex_none().self_start().when(
                bubble.author.is_some(),
                |gutter| {
                    gutter.child(
                        div()
                            .id(SharedString::from(format!("sender-{}", bubble.id)))
                            .cursor_pointer()
                            .hover(|picture| picture.opacity(0.8))
                            .on_click(open_author(sender, view))
                            .child(avatar(
                                sender.id.as_str(),
                                sender.name.trim_start_matches("~ "),
                                picture,
                                px(SENDER_PICTURE),
                            )),
                    )
                },
            )
        });
    let message = div()
        .max_w(relative(0.72))
        .flex()
        .flex_col()
        .gap_0p5()
        .when(bubble.from_me, Styled::items_end)
        .when(!bubble.from_me, Styled::items_start)
        .child({
            let shape = shape(bubble, view, shown, focus).max_w_full();
            if lit {
                lit_up(&bubble.id, shape, theme)
            } else {
                shape.into_any_element()
            }
        })
        .when(!bubble.reactions.is_empty(), |message| {
            message.child(reaction_chips(bubble, theme))
        });
    let actions = if reacting {
        quick_reactions(bubble, view, theme).into_any_element()
    } else if focus.choosing {
        div().into_any_element()
    } else {
        hover_actions(bubble, view).into_any_element()
    };
    let menu = {
        let (view, id) = (view.clone(), bubble.id.clone());
        move |event: &gpui::MouseDownEvent, _: &mut gpui::Window, cx: &mut App| {
            let _ = view.update(cx, |view, cx| {
                view.open_message_menu(id.clone(), event.position, cx);
            });
        }
    };
    div()
        .id(bubble.id.clone())
        .group("bubble")
        .on_mouse_down(MouseButton::Right, menu)
        .w_full()
        .flex()
        .items_center()
        .gap_1()
        .pt(px(if bubble.starts_burst { 8.0 } else { 2.0 }))
        .when(bubble.from_me, Styled::justify_end)
        .children(gutter)
        .map(|row| {
            // Actions sit on the open side of the bubble.
            if bubble.from_me {
                row.child(actions).child(message)
            } else {
                row.child(message).child(actions)
            }
        })
        .into_any_element()
}

/// The bubble itself: author, attachment, quote, content and time.
/// A business's buttons, which go under the text and time.
fn buttons_under(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    theme: Theme,
) -> Option<Div> {
    match &bubble.body {
        Body::Content {
            extra: Some(Extra::Buttons(buttons)),
            ..
        } => Some(render_buttons(
            &bubble.id,
            buttons,
            &bubble.reply,
            view,
            theme,
        )),
        _ => None,
    }
}

/// The bubble's time, with its edited mark, star and ticks.
fn meta(bubble: &Bubble, theme: Theme) -> Div {
    div()
        .flex()
        .items_center()
        .justify_end()
        .gap_1p5()
        .text_size(px(11.0))
        .text_color(rgb(theme.muted))
        .when(
            matches!(bubble.body, Body::Content { edited: true, .. }),
            |meta| meta.child("edited"),
        )
        .when(bubble.starred, |meta| {
            meta.child(
                svg()
                    .path(Icon::Star.path())
                    .size(px(12.0))
                    .text_color(rgb(theme.muted)),
            )
        })
        .child(bubble.time.clone())
        // A call was not sent: it has no ticks.
        .when(
            bubble.from_me && !matches!(bubble.body, Body::Call { .. }),
            |meta| meta.child(delivery_mark(bubble.delivery, theme)),
        )
}

/// What a text bubble holds above its time: a deleted note, a call, or its shared contacts or poll, attachment name and text.
fn body(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    shown: &Attachments,
    focus: &TextFocus,
) -> Div {
    let theme = shown.theme;
    match &bubble.body {
        Body::Deleted => div()
            .italic()
            .text_color(rgb(theme.muted))
            .child("This message was deleted"),
        Body::Call { video, details } => call_body(&bubble.id, *video, *details, view, theme),
        Body::Content {
            media, text, extra, ..
        } => div()
            .flex()
            .flex_col()
            .gap_0p5()
            .children(extra.as_ref().and_then(|extra| {
                render_extra(
                    &bubble.id,
                    extra,
                    bubble.poll.as_ref(),
                    &shown.faces,
                    view,
                    theme,
                )
            }))
            .children(media.map(|media| {
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme.muted))
                    .child(media)
            }))
            .map(|body| {
                let (shown, hits) = match text {
                    Some(text) => {
                        let (shown, hits) = rich_text(&bubble.id, text, view, focus, theme);
                        (Some(shown), hits)
                    }
                    None => (None, Vec::new()),
                };
                if focus.choosing {
                    body.children(shown)
                } else {
                    selectable(body.children(shown), hits, view)
                }
            }),
    }
}

fn shape(
    bubble: &Bubble,
    view: &WeakEntity<ConversationView>,
    shown: &Attachments,
    focus: &TextFocus,
) -> Div {
    let theme = shown.theme;
    let meta = meta(bubble, theme);
    // A voice note carries no text, so its time and ticks sit inside the
    // player instead of on a line of their own, as on the phone.
    let voice_note = bubble.media.as_ref().filter(|media| {
        matches!(
            media.fetch.kind,
            ContentKind::VoiceMessage | ContentKind::Audio
        )
    });
    if let Some(media) = voice_note {
        let downloading = shown.progress(media);
        // Only voice notes are said to be transcribed; audio files are
        // often music.
        let transcript = (media.fetch.kind == ContentKind::VoiceMessage)
            .then(|| {
                transcript_line(
                    media,
                    shown.transcripts.get(&media.fetch.message_id),
                    view,
                    theme,
                )
            })
            .flatten();
        return padded(bubble, view, theme)
            .child(render_voice(
                media,
                &shown.voice,
                downloading,
                meta,
                view,
                theme,
            ))
            .children(transcript);
    }
    if let Some(sticker) = bubble
        .media
        .as_ref()
        .filter(|media| media.fetch.kind == ContentKind::Sticker)
    {
        return sticker_bubble(bubble, sticker, meta, view, shown.progress(sticker), theme);
    }
    let picture = bubble
        .media
        .as_ref()
        .filter(|media| matches!(media.fetch.kind, ContentKind::Photo | ContentKind::Video));
    if let Some(media) = picture.filter(|_| !bubble.album.is_empty()) {
        return album_bubble(bubble, media, meta, view, focus, shown);
    }
    if let Some(media) = picture {
        return picture_bubble(
            bubble,
            media,
            meta,
            view,
            focus,
            shown.progress(media),
            theme,
        );
    }

    let body = body(bubble, view, shown, focus);

    padded(bubble, view, theme)
        .children(
            bubble
                .media
                .as_ref()
                .map(|media| render_media(media, view, shown.progress(media), theme)),
        )
        .children(
            bubble
                .quote
                .as_ref()
                .map(|quote| jump_to_quoted(quote, view, theme)),
        )
        // Time sits beside short text and drops below text that fills the
        // bubble, as in WhatsApp.
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_end()
                .gap_x_2()
                // Without a max width the text keeps its unwrapped width and
                // overflows the bubble.
                .child(body.min_w_0().max_w_full())
                .child(meta.ml_auto().pb(px(1.0))),
        )
        .children(buttons_under(bubble, view, theme))
}

/// [`frame`] with the room text needs around it.
fn padded(bubble: &Bubble, view: &WeakEntity<ConversationView>, theme: Theme) -> Div {
    frame(bubble, theme)
        .gap_1()
        .px(px(10.0))
        .py(px(6.0))
        .children(author(bubble, view, theme))
        .children(forwarded(bubble, theme))
}

/// "Forwarded", or "Forwarded many times", as the phone marks them.
fn forwarded(bubble: &Bubble, theme: Theme) -> Option<Div> {
    let label = match bubble.forwarding? {
        Forwarding::Once => "Forwarded",
        Forwarding::Often => "Forwarded many times",
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap_1()
            .text_size(px(12.5))
            .italic()
            .text_color(rgb(theme.muted))
            .child(
                svg()
                    .path(Icon::Forward.path())
                    .size(px(13.0))
                    .text_color(rgb(theme.muted)),
            )
            .child(label),
    )
}

/// The bubble's background and corners.
fn frame(bubble: &Bubble, theme: Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(14.0))
        .bg(rgb(if bubble.from_me {
            theme.outgoing
        } else {
            theme.raised
        }))
        .map(|surface| theme.glass(surface))
        .text_size(px(14.5))
        .line_height(relative(1.4))
        .map(|shape| match (bubble.starts_burst, bubble.from_me) {
            // The corner nearest the sender stays sharp on a burst's first
            // bubble, pointing at who said it.
            (true, true) => shape.rounded_tr(px(4.0)),
            (true, false) => shape.rounded_tl(px(4.0)),
            _ => shape,
        })
}

/// Asks for `author`'s profile.
fn open_author(
    author: &Author,
    view: &WeakEntity<ConversationView>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static {
    let request = ProfileRequested {
        chat: author.profile.clone(),
        seen_as: author.id.clone(),
        title: author.name.trim_start_matches("~ ").to_owned().into(),
        verified: false,
    };
    let view = view.clone();
    move |_, _, cx| {
        cx.stop_propagation();
        let request = request.clone();
        let _ = view.update(cx, |_, cx| cx.emit(request));
    }
}

/// The quoted message's block; clicking it goes to the quoted message.
fn jump_to_quoted(
    quote: &QuotePreview,
    view: &WeakEntity<ConversationView>,
    theme: Theme,
) -> Stateful<Div> {
    let (id, view) = (quote.id.clone(), view.clone());
    quoted(quote, theme)
        .id(SharedString::from(format!("quote-{id}")))
        .cursor_pointer()
        .hover(|quote| quote.opacity(0.85))
        .active(|quote| quote.opacity(0.7))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            let _ = view.update(cx, |view, cx| view.go_to_message(&id, cx));
        })
}

/// Who wrote a group message: their name in their color, and their
/// number on the right beside a chosen name. Their name opens their
/// profile.
fn author(bubble: &Bubble, view: &WeakEntity<ConversationView>, theme: Theme) -> Option<Div> {
    bubble.author.as_ref().map(|author| {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .id(SharedString::from(format!("author-{}", bubble.id)))
                    .cursor_pointer()
                    .hover(Styled::underline)
                    .on_click(open_author(author, view))
                    .child(name_and_phone(
                        author.name.clone(),
                        author.color.of(theme),
                        author.phone.clone(),
                        theme,
                    )),
            )
            .children(author.role.clone().map(|role| {
                div()
                    .text_size(px(12.0))
                    .text_color(rgb(theme.muted))
                    .child(role)
            }))
    })
}

/// Where a sent message stands, as WhatsApp shows it: a clock while
/// sending, one check when sent, two when delivered, tinted once read.
fn delivery_mark(delivery: Delivery, theme: Theme) -> AnyElement {
    let (icon, color) = match delivery {
        Delivery::Failed => {
            return div()
                .flex()
                .items_center()
                .gap_1()
                .text_color(rgb(theme.alert))
                .child(
                    svg()
                        .path(Icon::Alert.path())
                        .size(px(13.0))
                        .text_color(rgb(theme.alert)),
                )
                .child("Not sent")
                .into_any_element();
        }
        Delivery::Sending => (Icon::Clock, theme.muted),
        Delivery::Sent => (Icon::Check, theme.muted),
        Delivery::Delivered => (Icon::Checks, theme.muted),
        Delivery::Read => (Icon::Checks, theme.mint),
    };
    svg()
        .path(icon.path())
        .size(px(15.0))
        .text_color(rgb(color))
        .into_any_element()
}
