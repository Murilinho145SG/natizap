//! The stickers kept, to pick one to send, in a grid the conversation
//! shows in its composer's tray, beside the emoji: the favorites, those of
//! each kind, and the packs, each a chip over the grid. A right click
//! shows a sticker large before it is sent.

use gpui::prelude::*;
use gpui::{
    App, ClickEvent, Context, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, ObjectFit, SharedString, Stateful, Window, div, img, px, rgb, svg,
};
use natizap_protocol::Sticker;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{
    AlertDialog, Button, ButtonSize, ButtonVariant, Icon, Tooltip, Tr as _, dialog, fill,
};
use natizap_ui::{PictureSize, pictures};

use crate::maker::StickerMakerWanted;
use crate::packing::{PackChooser, PackChooserClosed, PackForm, PackFormClosed};
use crate::shelf::{KeptSticker, Pack, PackId, StickerShelf};

/// Side of a sticker in the grid: five to a row of the tray.
const CELL: f32 = 62.0;
/// Space between stickers.
const GAP: f32 = 6.0;
/// Side of a sticker shown large.
const LARGE: f32 = 280.0;

/// The user picked a sticker to send.
#[derive(Debug, Clone)]
pub struct StickerPicked(pub KeptSticker);

/// Which stickers the grid shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Shown {
    #[default]
    Favorites,
    /// Every sticker kept that plays no sound.
    Silent,
    /// Every sticker kept that plays one.
    Sounding,
    Pack(PackId),
}

impl Shown {
    /// Those `kept` it shows, newest first.
    fn stickers(self, kept: &StickerShelf) -> Vec<KeptSticker> {
        let of_kind = |sounding: bool| {
            kept.every_sticker()
                .into_iter()
                .filter(|one| one.sticker.sound.is_some() == sounding)
                .cloned()
                .collect()
        };
        match self {
            Self::Favorites => kept.favorites().cloned().collect(),
            Self::Silent => of_kind(false),
            Self::Sounding => of_kind(true),
            Self::Pack(id) => kept
                .packs()
                .iter()
                .find(|pack| pack.id == id)
                .map_or_else(Vec::new, |pack| {
                    pack.stickers.iter().rev().cloned().collect()
                }),
        }
    }

    /// What is said in place of an empty grid.
    fn empty(self) -> &'static str {
        match self {
            Self::Favorites => {
                "No favorites yet. Click a sticker in a chat and add it to your favorites."
            }
            Self::Silent => "No stickers without sound yet.",
            Self::Sounding => "No stickers with sound yet.",
            Self::Pack(_) => {
                "This pack is empty. Right-click a sticker, here or in a chat, to keep it here."
            }
        }
    }
}

/// What the picker shows over the window.
#[derive(Debug)]
enum Over {
    /// A sticker, large.
    Sticker(Box<KeptSticker>),
    Choosing(Entity<PackChooser>),
    Naming(Entity<PackForm>),
    /// Asking before deleting a pack.
    Deleting(PackId),
}

/// The grid of stickers. Emits [`StickerPicked`].
#[derive(Debug)]
pub struct StickerPicker {
    shelf: Entity<StickerShelf>,
    shown: Shown,
    over: Option<Over>,
    /// Takes the keyboard for a sticker shown large, so Escape closes it
    /// rather than the tray.
    focus: FocusHandle,
    /// What had the keyboard before something showed over the window.
    before: Option<FocusHandle>,
}

impl EventEmitter<StickerPicked> for StickerPicker {}
impl EventEmitter<StickerMakerWanted> for StickerPicker {}

impl StickerPicker {
    /// Shows `shelf`'s stickers, following their changes.
    pub fn new(shelf: Entity<StickerShelf>, cx: &mut Context<Self>) -> Self {
        cx.observe(&shelf, |_, _, cx| cx.notify()).detach();
        Self {
            shelf,
            shown: Shown::default(),
            over: None,
            focus: cx.focus_handle(),
            before: None,
        }
    }

    /// The pack on show, if one is.
    fn pack(&self, cx: &App) -> Option<Pack> {
        let Shown::Pack(id) = self.shown else {
            return None;
        };
        let packs = self.shelf.read(cx).packs();
        packs.iter().find(|pack| pack.id == id).cloned()
    }

    /// Shows `over` over the window, minding who had the keyboard.
    fn show_over(&mut self, over: Over, window: &mut Window, cx: &mut Context<Self>) {
        if self.over.is_none() {
            self.before = window.focused(cx);
        }
        // The forms focus their own fields.
        if !matches!(over, Over::Naming(_)) {
            window.focus(&self.focus, cx);
        }
        self.over = Some(over);
        cx.notify();
    }

    fn close_over(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.over = None;
        if let Some(before) = self.before.take() {
            window.focus(&before, cx);
        }
        cx.notify();
    }

    /// Names a new pack, or renames `pack`, showing it after.
    fn name_pack(&mut self, pack: Option<&Pack>, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.shelf.clone();
        let before = window.focused(cx);
        let form = cx.new(|cx| PackForm::new(kept, pack, window, cx));
        cx.subscribe_in(
            &form,
            window,
            |picker, _, closed: &PackFormClosed, window, cx| {
                if let Some(pack) = closed.0 {
                    picker.shown = Shown::Pack(pack);
                }
                picker.close_over(window, cx);
            },
        )
        .detach();
        self.show_over(Over::Naming(form), window, cx);
        self.before = before;
    }

    fn choose_packs(&mut self, sticker: Sticker, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.shelf.clone();
        // Asked from a sticker shown large, which already minded the
        // keyboard.
        let chooser = cx.new(|cx| PackChooser::new(kept, sticker, None, window, cx));
        cx.subscribe_in(
            &chooser,
            window,
            |picker, _, _: &PackChooserClosed, window, cx| {
                picker.close_over(window, cx);
            },
        )
        .detach();
        self.over = Some(Over::Choosing(chooser));
        cx.notify();
    }
}

impl Render for StickerPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let pack = self.pack(cx);
        // Its pack was deleted, from another chat's tray perhaps.
        if matches!(self.shown, Shown::Pack(_)) && pack.is_none() {
            self.shown = Shown::Favorites;
        }
        let stickers = self.shown.stickers(self.shelf.read(cx));
        // Unframed: it fills the tray it is shown in.
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(theme.text))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.over.is_some() {
                    cx.stop_propagation();
                    this.close_over(window, cx);
                }
            }))
            .child(self.chips(cx))
            .children(pack.map(|pack| Self::pack_heading(&pack, cx)))
            .child(
                div()
                    .id("sticker-picker")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .px_3()
                    .pt_1()
                    .pb_3()
                    .when(stickers.is_empty(), |grid| {
                        grid.child(
                            div()
                                .pb_2()
                                .text_size(px(13.0))
                                .text_color(rgb(theme.muted))
                                .child(cx.tr(self.shown.empty())),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(GAP))
                            .child(maker_cell(cx))
                            .children(
                                stickers
                                    .into_iter()
                                    .enumerate()
                                    .map(|(index, kept)| cell(index, kept, cx)),
                            ),
                    ),
            )
            .children(self.over(window, cx))
    }
}

impl StickerPicker {
    /// The favorites, the kinds and the packs to choose from, and the way
    /// to a new pack.
    fn chips(&self, cx: &mut Context<Self>) -> Div {
        let kinds = [
            (Shown::Favorites, Some(Icon::Star), cx.tr("Favorites")),
            (Shown::Silent, Some(Icon::Sticker), cx.tr("Without sound")),
            (Shown::Sounding, Some(Icon::Waveform), cx.tr("With sound")),
        ]
        .map(|(shown, icon, label)| (shown, icon, SharedString::from(label)));
        let packs: Vec<_> = self
            .shelf
            .read(cx)
            .packs()
            .iter()
            .map(|pack| (Shown::Pack(pack.id), None, pack.name.clone()))
            .collect();
        let chips: Vec<_> = kinds
            .into_iter()
            .chain(packs)
            .enumerate()
            .map(|(index, (shown, icon, label))| self.chip(index, shown, icon, label, cx))
            .collect();
        div()
            .flex_none()
            .px_3()
            .pt_3()
            .pb_2()
            .flex()
            .items_center()
            .gap_1()
            .child(
                // Scrolls sideways past the packs that fit.
                div()
                    .id("sticker-chips")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap_1()
                    .overflow_x_scroll()
                    .children(chips),
            )
            .child(
                Button::new("sticker-new-pack")
                    .icon(Icon::Plus)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("New pack"))
                    .on_click(cx.listener(|this, _, window, cx| this.name_pack(None, window, cx))),
            )
    }

    /// A kind shows its name only while it is the one on show, leaving the
    /// room to the packs.
    fn chip(
        &self,
        index: usize,
        shown: Shown,
        icon: Option<Icon>,
        label: SharedString,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = *cx.theme();
        let on = self.shown == shown;
        let ink = if on { theme.text } else { theme.muted };
        div()
            .id(("sticker-chip", index))
            .flex_none()
            .max_w(px(160.0))
            .h(px(28.0))
            .px_2p5()
            .flex()
            .items_center()
            .gap_1p5()
            .rounded(theme.capsule())
            .text_size(px(13.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgb(ink))
            .cursor_pointer()
            .when(on, |chip| chip.bg(rgb(theme.raised)))
            .hover(|chip| chip.text_color(rgb(theme.text)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.shown = shown;
                cx.notify();
            }))
            .children(icon.map(|icon| {
                svg()
                    .path(icon.path())
                    .size(px(14.0))
                    .flex_none()
                    .text_color(rgb(ink))
            }))
            .when(icon.is_some() && !on, |chip| {
                chip.tooltip(Tooltip::text(label.clone()))
            })
            .when(icon.is_none() || on, |chip| {
                chip.child(div().min_w_0().truncate().child(label))
            })
    }

    /// The pack on show: its name and author, renaming and deleting it.
    fn pack_heading(pack: &Pack, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let (id, renaming) = (pack.id, pack.clone());
        let about = if pack.author.is_empty() {
            cx.tr("Only on this computer").to_owned()
        } else {
            format!("{} · {}", pack.author, cx.tr("Only on this computer"))
        };
        div()
            .flex_none()
            .px_3()
            .pb_1()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(about),
            )
            .child(
                Button::new("pack-rename")
                    .icon(Icon::Edit)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Rename pack"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.name_pack(Some(&renaming), window, cx);
                    })),
            )
            .child(
                Button::new("pack-delete")
                    .icon(Icon::Trash)
                    .size(ButtonSize::Small)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Delete pack"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.show_over(Over::Deleting(id), window, cx);
                    })),
            )
    }

    /// What shows over the window, if anything.
    fn over(&self, window: &Window, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        Some(match self.over.as_ref()? {
            Over::Sticker(kept) => self.large(kept, window, cx),
            Over::Choosing(chooser) => chooser.clone().into_any_element(),
            Over::Naming(form) => form.clone().into_any_element(),
            Over::Deleting(id) => {
                let id = *id;
                let name = self.pack(cx)?.name;
                let picker = cx.weak_entity();
                let close = move |window: &mut Window, cx: &mut App| {
                    let _ = picker.update(cx, |picker, cx| picker.close_over(window, cx));
                };
                let picker = cx.weak_entity();
                AlertDialog::new(
                    fill(cx.tr("Delete {name}?"), &[("name", &name)]),
                    close.clone(),
                )
                .description(cx.tr(
                    "Its stickers that are in no other pack nor among the favorites go with it.",
                ))
                .action(cx.tr("Cancel"), ButtonVariant::Ghost, close)
                .action(
                    cx.tr("Delete pack"),
                    ButtonVariant::Danger,
                    move |window, cx| {
                        let _ = picker.update(cx, |picker, cx| {
                            picker
                                .shelf
                                .update(cx, |shelf, cx| shelf.delete_pack(id, cx));
                            picker.close_over(window, cx);
                        });
                    },
                )
                .into_any_element()
            }
        })
    }

    /// A sticker shown large, to see it before it is sent, with what else
    /// can be done with it.
    fn large(
        &self,
        kept: &KeptSticker,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let theme = *cx.theme();
        let hash = &kept.sticker.hash;
        let favorite = self
            .shelf
            .read(cx)
            .favorites()
            .any(|known| known.sticker.hash == *hash);
        let (sending, starring, packing) =
            (kept.clone(), kept.sticker.clone(), kept.sticker.clone());
        let actions = div()
            .flex()
            .gap_2()
            .when(kept.sendable(), |actions| {
                actions.child(
                    Button::new("sticker-send")
                        .icon(Icon::Send)
                        .label(cx.tr("Send"))
                        .variant(ButtonVariant::Primary)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.emit(StickerPicked(sending.clone()));
                            this.close_over(window, cx);
                        })),
                )
            })
            .child(
                Button::new("sticker-star")
                    .icon(Icon::Star)
                    .label(cx.tr(if favorite {
                        "Remove from favorites"
                    } else {
                        "Add to favorites"
                    }))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let sticker = starring.clone();
                        this.shelf.update(cx, |shelf, cx| {
                            shelf.set_favorite(sticker, None, !favorite, cx);
                        });
                    })),
            )
            .child(
                Button::new("sticker-pack")
                    .icon(Icon::Plus)
                    .label(cx.tr("Keep in packs"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.choose_packs(packing.clone(), window, cx);
                    })),
            );
        let content = div()
            .id("sticker-preview")
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .gap_4()
            .child(
                div()
                    .size(px(LARGE))
                    .child(picture(kept, "large", 48.0, cx)),
            )
            .child(actions);
        let picker = cx.weak_entity();
        dialog(
            window,
            content,
            move |window, cx| {
                let _ = picker.update(cx, |picker, cx| picker.close_over(window, cx));
            },
            theme,
        )
        .into_any_element()
    }
}

/// The sticker, filling what holds it, or its mark while it is not here.
/// `place` tells apart the places one shows in, so an animated one plays.
fn picture(kept: &KeptSticker, place: &str, mark: f32, cx: &App) -> Div {
    let theme = *cx.theme();
    let frame = div().size_full().flex().items_center().justify_center();
    match kept.file.clone() {
        Some(file) => frame.child(
            pictures(PictureSize::Sticker).size_full().child(
                img(file)
                    .id(SharedString::from(format!("{place}-{}", kept.sticker.hash)))
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            ),
        ),
        // Still downloading, or one only the phone still has.
        None => frame.child(
            svg()
                .path(Icon::Sticker.path())
                .size(px(mark))
                .text_color(rgb(theme.muted)),
        ),
    }
}

/// The way to a sticker made here, before those kept.
fn maker_cell(cx: &mut Context<StickerPicker>) -> Stateful<Div> {
    let theme = *cx.theme();
    div()
        .id("sticker-make")
        .size(px(CELL))
        .flex()
        .items_center()
        .justify_center()
        .rounded(theme.corner(8.0))
        .bg(rgb(theme.raised))
        .cursor_pointer()
        .hover(|cell| cell.bg(rgb(theme.line)))
        .tooltip(Tooltip::text(cx.tr("Create sticker")))
        .on_click(cx.listener(|_, _, _, cx| cx.emit(StickerMakerWanted::default())))
        .child(
            svg()
                .path(Icon::Plus.path())
                .size(px(20.0))
                .text_color(rgb(theme.muted)),
        )
}

/// A sticker to pick: the sticker itself, lit on hover.
fn cell(index: usize, kept: KeptSticker, cx: &mut Context<StickerPicker>) -> Stateful<Div> {
    let theme = *cx.theme();
    let (sendable, sounding) = (kept.sendable(), kept.sticker.sound.is_some());
    let shown = picture(&kept, "kept", 24.0, cx);
    let previewed = kept.clone();
    div()
        .id(("kept-sticker", index))
        .relative()
        .size(px(CELL))
        .p_1()
        .rounded(theme.corner(8.0))
        .child(shown)
        .when(sounding, |cell| {
            cell.child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .p_0p5()
                    .rounded(theme.capsule())
                    .bg(rgb(theme.panel))
                    .child(
                        svg()
                            .path(Icon::Waveform.path())
                            .size(px(12.0))
                            .text_color(rgb(theme.text)),
                    ),
            )
        })
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                let over = Over::Sticker(Box::new(previewed.clone()));
                this.show_over(over, window, cx);
            }),
        )
        .when(sendable, |cell| {
            cell.cursor_pointer()
                .hover(|cell| cell.bg(rgb(theme.raised)))
                .active(|cell| cell.bg(rgb(theme.deep)))
                .on_click(cx.listener(move |_, _, _, cx| {
                    cx.emit(StickerPicked(kept.clone()));
                }))
        })
        .when(!sendable, |cell| {
            cell.opacity(0.4).tooltip(Tooltip::text(cx.tr(
                "Only your phone still has this one. Send it once from your phone, in any chat, to have it here.",
            )))
        })
}
