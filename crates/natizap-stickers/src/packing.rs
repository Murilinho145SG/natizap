//! Asking which packs a sticker goes in, and naming a pack.

use std::path::PathBuf;

use gpui::Focusable as _;
use gpui::prelude::*;
use gpui::{
    App, Context, Div, Entity, EventEmitter, FontWeight, KeyDownEvent, SharedString, Stateful,
    Window, div, px, rgb, svg,
};
use natizap_protocol::Sticker;
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};
use natizap_ui::{Button, ButtonVariant, Icon, Submitted, TextInput, Tr as _, dialog};

use crate::shelf::{Pack, PackId, StickerShelf};

/// Said wherever packs are made: only the favorites reach the phone.
const STAYS_HERE: &str = "Packs stay on this computer. Favorites also show on your phone.";

/// The user is done choosing packs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackChooserClosed;

/// Asks, over the dimmed window, which packs a sticker is kept in; each
/// press takes effect at once. Emits [`PackChooserClosed`].
#[derive(Debug)]
pub struct PackChooser {
    shelf: Entity<StickerShelf>,
    sticker: Sticker,
    /// Where the sticker already is on disk, when it is.
    file: Option<PathBuf>,
    /// Naming a new pack for it, while that is asked.
    form: Option<Entity<PackForm>>,
}

impl EventEmitter<PackChooserClosed> for PackChooser {}

impl PackChooser {
    /// Asks where to keep `sticker`, at `file` when it is already on disk.
    /// With no pack yet, it goes straight to naming the first.
    pub fn new(
        shelf: Entity<StickerShelf>,
        sticker: Sticker,
        file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&shelf, |_, _, cx| cx.notify()).detach();
        let first = shelf.read(cx).packs().is_empty();
        let mut chooser = Self {
            shelf,
            sticker,
            file,
            form: None,
        };
        if first {
            chooser.name_pack(window, cx);
        }
        chooser
    }

    fn name_pack(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let kept = self.shelf.clone();
        let form = cx.new(|cx| PackForm::new(kept, None, window, cx));
        cx.subscribe(&form, |chooser, _, closed: &PackFormClosed, cx| {
            chooser.form = None;
            if let Some(pack) = closed.0 {
                chooser.put(pack, true, cx);
            }
            // Backing out of the first pack leaves nothing to choose.
            if chooser.shelf.read(cx).packs().is_empty() {
                cx.emit(PackChooserClosed);
            }
            cx.notify();
        })
        .detach();
        self.form = Some(form);
        cx.notify();
    }

    fn put(&self, pack: PackId, inside: bool, cx: &mut Context<Self>) {
        let (sticker, file) = (self.sticker.clone(), self.file.clone());
        self.shelf.update(cx, |shelf, cx| {
            shelf.set_in_pack(pack, sticker, file, inside, cx);
        });
    }

    fn pack_row(&self, index: usize, pack: &Pack, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = *cx.theme();
        let (id, inside) = (pack.id, pack.holds(&self.sticker.hash));
        div()
            .id(("pack-choice", index))
            .px_3()
            .py_2()
            .flex()
            .items_center()
            .gap_3()
            .rounded(theme.corner(8.0))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(theme.raised)))
            .on_click(cx.listener(move |this, _, _, cx| this.put(id, !inside, cx)))
            .child(
                svg()
                    .path(if inside { Icon::Check } else { Icon::Sticker }.path())
                    .size(px(16.0))
                    .flex_none()
                    .text_color(rgb(if inside { theme.accent } else { theme.muted })),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().truncate().child(pack.name.clone()))
                    .when(!pack.author.is_empty(), |names| {
                        names.child(
                            div()
                                .truncate()
                                .text_size(px(12.5))
                                .text_color(rgb(theme.muted))
                                .child(pack.author.clone()),
                        )
                    }),
            )
    }
}

impl Render for PackChooser {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(form) = &self.form {
            return form.clone().into_any_element();
        }
        let theme = *cx.theme();
        let packs = self.shelf.read(cx).packs().to_vec();
        let rows: Vec<_> = packs
            .iter()
            .enumerate()
            .map(|(index, pack)| self.pack_row(index, pack, cx))
            .collect();
        let panel = panel("pack-chooser", theme)
            .child(heading(cx.tr("Keep in packs")))
            .child(
                div()
                    .id("pack-choices")
                    .max_h(px(280.0))
                    .overflow_y_scroll()
                    .children(rows),
            )
            .child(note(cx.tr(STAYS_HERE), theme))
            .child(
                div()
                    .flex()
                    .justify_between()
                    .child(
                        Button::new("pack-new")
                            .icon(Icon::Plus)
                            .label(cx.tr("New pack"))
                            .variant(ButtonVariant::Ghost)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.name_pack(window, cx)),
                            ),
                    )
                    .child(
                        Button::new("pack-done")
                            .label(cx.tr("Done"))
                            .variant(ButtonVariant::Primary)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PackChooserClosed))),
                    ),
            );
        let chooser = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = chooser.update(cx, |_, cx| cx.emit(PackChooserClosed));
        };
        dialog(window, panel, close, theme).into_any_element()
    }
}

/// The form is done: the pack it named, or `None` when backed out of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PackFormClosed(pub(crate) Option<PackId>);

/// Names a new pack, or renames one, over the dimmed window. Emits
/// [`PackFormClosed`].
#[derive(Debug)]
pub(crate) struct PackForm {
    shelf: Entity<StickerShelf>,
    /// The pack renamed; `None` for a new one.
    pack: Option<PackId>,
    name: Entity<TextInput>,
    author: Entity<TextInput>,
}

impl EventEmitter<PackFormClosed> for PackForm {}

impl PackForm {
    pub(crate) fn new(
        shelf: Entity<StickerShelf>,
        pack: Option<&Pack>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut field = |placeholder: &'static str, text: Option<SharedString>| {
            let input = cx.new(|cx| TextInput::new(placeholder, cx));
            if let Some(text) = text {
                input.update(cx, |input, cx| input.insert(&text, window, cx));
            }
            cx.observe(&input, |_, _, cx| cx.notify()).detach();
            cx.subscribe(&input, |form: &mut Self, _, Submitted(_), cx| form.done(cx))
                .detach();
            input
        };
        let name = field("Pack name", pack.map(|pack| pack.name.clone()));
        let author = field("Author (optional)", pack.map(|pack| pack.author.clone()));
        window.focus(&name.focus_handle(cx), cx);
        Self {
            shelf,
            pack: pack.map(|pack| pack.id),
            name,
            author,
        }
    }

    fn done(&self, cx: &mut Context<Self>) {
        let name = self.name.read(cx).text().trim().to_owned();
        let author = self.author.read(cx).text().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let pack = self.shelf.update(cx, |shelf, cx| match self.pack {
            Some(pack) => {
                shelf.rename_pack(pack, &name, &author, cx);
                pack
            }
            None => shelf.make_pack(&name, &author, cx),
        });
        cx.emit(PackFormClosed(Some(pack)));
    }
}

impl Render for PackForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let ready = !self.name.read(cx).text().trim().is_empty();
        let field = |input: &Entity<TextInput>| {
            div()
                .px_4()
                .py_2()
                .rounded(theme.capsule())
                .bg(rgb(theme.raised))
                .child(input.clone())
        };
        let (title, action) = if self.pack.is_some() {
            ("Rename pack", "Save")
        } else {
            ("New pack", "Create")
        };
        let panel = panel("pack-form", theme)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    cx.emit(PackFormClosed(None));
                }
            }))
            .child(heading(cx.tr(title)))
            .child(field(&self.name))
            .child(field(&self.author))
            .child(note(cx.tr(STAYS_HERE), theme))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("pack-cancel")
                            .label(cx.tr("Cancel"))
                            .variant(ButtonVariant::Ghost)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(PackFormClosed(None)))),
                    )
                    .child(
                        div().when(!ready, |save| save.opacity(0.5)).child(
                            Button::new("pack-save")
                                .label(cx.tr(action))
                                .variant(ButtonVariant::Primary)
                                .on_click(cx.listener(|this, _, _, cx| this.done(cx))),
                        ),
                    ),
            );
        let form = cx.weak_entity();
        let close = move |_: &mut Window, cx: &mut App| {
            let _ = form.update(cx, |_, cx| cx.emit(PackFormClosed(None)));
        };
        dialog(window, panel, close, theme)
    }
}

/// The glass the stickers' dialogs sit on.
pub(crate) fn panel(id: &'static str, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(360.0))
        .p_5()
        .flex()
        .flex_col()
        .gap_3()
        .rounded(theme.corner(12.0))
        .bg(rgb(theme.panel))
        .map(|surface| theme.glass(surface))
        .occlude()
        .text_size(px(14.5))
        .text_color(rgb(theme.text))
}

pub(crate) fn heading(text: &'static str) -> Div {
    div()
        .font_family(DISPLAY_FONT)
        .font_weight(FontWeight::BOLD)
        .text_size(px(18.0))
        .child(text)
}

fn note(text: &'static str, theme: Theme) -> Div {
    div()
        .text_size(px(12.5))
        .text_color(rgb(theme.muted))
        .child(text)
}
