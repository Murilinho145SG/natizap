//! The settings window: categories down a sidebar, the chosen one's page
//! beside them. Each feature brings its page; the window only arranges.

use gpui::prelude::*;
use gpui::{
    Action, AnyView, App, Context, EventEmitter, FontWeight, SharedString, Window, div, px, rgb,
    svg,
};

use crate::assets::Icon;
use crate::components::button::{Button, ButtonVariant};
use crate::components::dialog::dialog;
use crate::i18n::Tr as _;
use crate::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};

/// The user closed the settings.
#[derive(Debug, Clone, Copy)]
pub struct SettingsClosed;

/// One category of settings: its place in the sidebar and its page.
pub struct SettingsPage {
    icon: Icon,
    title: SharedString,
    view: AnyView,
}

impl std::fmt::Debug for SettingsPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsPage")
            .field("title", &self.title)
            .finish_non_exhaustive()
    }
}

impl SettingsPage {
    /// A category named `title`, marked by `icon`, showing `view`.
    pub fn new(icon: Icon, title: impl Into<SharedString>, view: impl Into<AnyView>) -> Self {
        Self {
            icon,
            title: title.into(),
            view: view.into(),
        }
    }
}

/// A way out of the settings, at the sidebar's foot.
struct SettingsLink {
    icon: Icon,
    title: SharedString,
    place: SharedString,
    leads: Leads,
}

/// Where a [`SettingsLink`] leads.
enum Leads {
    /// A page in the browser.
    Out(SharedString),
    /// Something else natizap does.
    To(Box<dyn Action>),
}

/// Every feature's settings, one category at a time; emits
/// [`SettingsClosed`].
pub struct SettingsWindow {
    pages: Vec<SettingsPage>,
    links: Vec<SettingsLink>,
    shown: usize,
}

impl std::fmt::Debug for SettingsWindow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsWindow")
            .field("shown", &self.shown)
            .finish_non_exhaustive()
    }
}

impl EventEmitter<SettingsClosed> for SettingsWindow {}

impl SettingsWindow {
    /// Shows `pages`, the first one open.
    #[must_use]
    pub fn new(pages: Vec<SettingsPage>) -> Self {
        Self {
            pages,
            links: Vec::new(),
            shown: 0,
        }
    }

    /// Puts a link at the sidebar's foot, under the categories: `title`,
    /// marked by `icon`, opens `url` in the browser. `place` names where it
    /// leads.
    #[must_use]
    pub fn link(
        mut self,
        icon: Icon,
        title: impl Into<SharedString>,
        place: impl Into<SharedString>,
        url: impl Into<SharedString>,
    ) -> Self {
        self.links.push(SettingsLink {
            icon,
            title: title.into(),
            place: place.into(),
            leads: Leads::Out(url.into()),
        });
        self
    }

    /// Like [`SettingsWindow::link`], but doing `action` in natizap.
    #[must_use]
    pub fn action(
        mut self,
        icon: Icon,
        title: impl Into<SharedString>,
        place: impl Into<SharedString>,
        action: impl Action,
    ) -> Self {
        self.links.push(SettingsLink {
            icon,
            title: title.into(),
            place: place.into(),
            leads: Leads::To(Box::new(action)),
        });
        self
    }

    /// Shows the page called `title`, as it was given, when there is one.
    #[must_use]
    pub fn at(mut self, title: &str) -> Self {
        if let Some(page) = self.pages.iter().position(|page| page.title == title) {
            self.shown = page;
        }
        self
    }
}

impl SettingsWindow {
    /// The categories, the open one lit, and the links under them.
    fn sidebar(&self, theme: Theme, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .w(px(200.0))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap_0p5()
            .p_3()
            .child(
                div()
                    .px_2()
                    .pt_1()
                    .pb_3()
                    .font_family(DISPLAY_FONT)
                    .text_size(px(17.0))
                    .font_weight(FontWeight::BOLD)
                    .child(cx.tr("Settings")),
            )
            .child(
                div()
                    .id("settings-pages")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .children(self.categories(theme, cx)),
            )
            .child(
                div().flex_none().mt_2().flex().flex_col().children(
                    self.links
                        .iter()
                        .enumerate()
                        .map(|(index, link)| foot_link(index, link, theme, cx)),
                ),
            )
    }

    fn categories(&self, theme: Theme, cx: &mut Context<Self>) -> Vec<gpui::Stateful<gpui::Div>> {
        self.pages
            .iter()
            .enumerate()
            .map(|(index, page)| {
                let on = index == self.shown;
                div()
                    .id(("settings-page", index))
                    .h(px(34.0))
                    .flex_none()
                    .px_2()
                    .flex()
                    .items_center()
                    .gap_2p5()
                    .rounded(theme.corner(8.0))
                    .cursor_pointer()
                    .text_size(px(13.5))
                    .text_color(rgb(if on { theme.text } else { theme.muted }))
                    .when(on, |item| {
                        theme.glass_low(item.bg(rgb(theme.raised)).font_weight(FontWeight::MEDIUM))
                    })
                    .when(!on, |item| item.hover(|item| item.bg(theme.hover)))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.shown = index;
                        cx.notify();
                    }))
                    .child(
                        svg()
                            .path(page.icon.path())
                            .size(px(16.0))
                            .flex_none()
                            .text_color(rgb(if on { theme.accent } else { theme.muted })),
                    )
                    .child(SharedString::from(cx.tr_text(&page.title).to_owned()))
            })
            .collect()
    }

    /// The open category: its title, a close button, and its page.
    fn content(&self, theme: Theme, cx: &mut Context<Self>) -> gpui::Div {
        let page = self.pages.get(self.shown);
        div()
            .flex_1()
            .min_w_0()
            .m_2()
            .ml_0()
            .flex()
            .flex_col()
            // The page lies on a sheet of its own, lower than the window's
            // glass, as the conversation does beside the chat list.
            .rounded(theme.corner(18.0))
            .bg(rgb(theme.pane))
            .map(|sheet| theme.glass_low(sheet))
            .child(
                div()
                    .h(px(56.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .px_5()
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(15.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .children(page.map(|page| {
                                SharedString::from(cx.tr_text(&page.title).to_owned())
                            })),
                    )
                    .child(
                        Button::new("close-settings")
                            .icon(Icon::Close)
                            .variant(ButtonVariant::Ghost)
                            .round()
                            .tooltip(cx.tr("Close"))
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(SettingsClosed))),
                    ),
            )
            .child(
                div()
                    .id("settings-page-body")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .py_2()
                    // Each page fades in as it is picked, so the change
                    // reads as a move rather than a flicker.
                    .children(page.map(|page| {
                        crate::motion::fade_in(
                            ("settings-page", self.shown),
                            div().child(page.view.clone()),
                        )
                    })),
            )
    }
}

fn foot_link(
    index: usize,
    link: &SettingsLink,
    theme: Theme,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let out = matches!(link.leads, Leads::Out(_));
    div()
        .id(("settings-link", index))
        .px_2()
        .py_1p5()
        .flex()
        .items_center()
        .gap_2p5()
        .rounded(theme.corner(8.0))
        .cursor_pointer()
        .hover(|link| link.bg(theme.hover))
        .map(|item| match &link.leads {
            Leads::Out(url) => {
                let url = url.clone();
                item.on_click(move |_, _, cx| cx.open_url(&url))
            }
            Leads::To(action) => {
                let action = action.boxed_clone();
                item.on_click(move |_, window, cx| {
                    window.dispatch_action(action.boxed_clone(), cx);
                })
            }
        })
        .child(
            svg()
                .path(link.icon.path())
                .size(px(16.0))
                .flex_none()
                .text_color(rgb(theme.muted)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(px(13.5))
                        .child(SharedString::from(cx.tr_text(&link.title).to_owned())),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgb(theme.muted))
                        .child(SharedString::from(cx.tr_text(&link.place).to_owned())),
                ),
        )
        .when(out, |item| {
            item.child(
                svg()
                    .path(Icon::PopOut.path())
                    .size(px(13.0))
                    .flex_none()
                    .text_color(rgb(theme.muted)),
            )
        })
}

impl Render for SettingsWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let height = (window.viewport_size().height * 0.85).min(px(600.0));
        let sidebar = self.sidebar(theme, cx);
        let content = self.content(theme, cx);
        let panel = div()
            .w(px(720.0))
            .max_w(window.viewport_size().width * 0.92)
            .h(height)
            .flex()
            .rounded(theme.corner(26.0))
            .overflow_hidden()
            .bg(rgb(theme.panel))
            .map(|surface| theme.glass(surface))
            .occlude()
            .text_size(px(14.0))
            .text_color(rgb(theme.text))
            .child(sidebar)
            .child(content);
        let settings = cx.weak_entity();
        dialog(
            window,
            panel,
            move |_, cx| {
                let _ = settings.update(cx, |_, cx| cx.emit(SettingsClosed));
            },
            theme,
        )
    }
}
