//! The main window's layout: the rail, the side column, the conversation
//! and a profile beside or over it, and what floats above them.

use gpui::prelude::*;
use gpui::{AnyElement, Context, Div, Pixels, SharedString, Window, WindowBounds, div, px, rgb};
use natizap_calls::CallLayout;
use natizap_session::SessionState;
use natizap_themes::ThemeBook;
use natizap_ui::Tr as _;
use natizap_ui::motion::slide_in;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Alert, AlertTone, RAIL_WIDTH, Rail, TITLE_STRIP_HEIGHT, window_buttons_room};

use natizap_layout::Part;
use natizap_ui::Resizing;

use super::arrangement::{SideMode, handle_room};
use super::{Place, Root};
use crate::keys::ToggleFullScreen;

/// Where the drawer slides out to: beside the rail, past the window's
/// margin and the gap after the rail.
const DRAWER_LEFT: f32 = 12.0 + RAIL_WIDTH + 8.0;
/// How round a sheet's corners are: the side column, a profile beside.
const SHEET_RADIUS: f32 = 26.0;
/// The narrowest a conversation gets with a profile beside it; narrower
/// windows show the profile over it.
const LEAST_CONVERSATION: f32 = 420.0;

impl Root {
    /// Makes the window fill the screen, or gives the screen back, a call
    /// filling it included.
    pub(super) fn toggle_full_screen(
        &mut self,
        _: &ToggleFullScreen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.desk.read(cx).full_screen() {
            self.desk
                .update(cx, |desk, cx| desk.set_full_screen(false, cx));
        } else {
            window.toggle_fullscreen();
        }
    }

    /// Keeps how the window sits, to open it like that again; a call
    /// filling the screen is not how the user left it. The window also
    /// hears the system turn light or dark, for the theme to follow.
    pub(super) fn follow_window(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_appearance(window, |root, _, cx| {
            root.shared.themes.update(cx, ThemeBook::system_changed);
        })
        .detach();
        cx.observe_window_bounds(window, |root, window, cx| {
            if root.full_screen || root.desk.read(cx).full_screen() {
                return;
            }
            let bounds = window.window_bounds();
            // X11 does not tell a full screen window from a floating one.
            let bounds = if window.is_fullscreen() {
                WindowBounds::Fullscreen(bounds.get_bounds())
            } else {
                bounds
            };
            root.shared
                .layout
                .update(cx, |layout, cx| layout.window_seen(bounds, cx));
        })
        .detach();
    }

    /// The chat's area: the conversation, with the call under way over it
    /// as the user arranged it, docked above it or filling the area.
    fn chat_area(&self, area: Div, cx: &mut Context<Self>) -> Div {
        let desk = self.desk.read(cx);
        let layout = desk.call(cx).map(|_| desk.layout());
        let stage = self.call_views.stage.clone();
        match layout {
            Some(CallLayout::Docked) => area
                .child(
                    call_sheet(*cx.theme())
                        .h(desk.docked_height())
                        .flex_none()
                        .child(stage),
                )
                .child(div().flex_1().min_h_0().child(self.tiled(cx))),
            Some(CallLayout::Filled) => {
                area.child(call_sheet(*cx.theme()).flex_1().min_h_0().child(stage))
            }
            _ if self.place == Place::Channels => match &self.places.channels {
                Some((_, feed)) if self.channels.read(cx).open_channel().is_some() => {
                    area.child(div().size_full().child(feed.clone()))
                }
                _ => area.child(self.home(cx)),
            },
            _ => area.child(self.tiled(cx)),
        }
    }

    /// The window's content, laid out for a window `width` wide, with the
    /// title `strip` where it belongs (its room left empty without one).
    pub(super) fn content(
        &mut self,
        width: Pixels,
        strip: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.shows_chats(cx) {
            // An account being linked leaves the way back to the others.
            if self.shared.accounts.read(cx).others().next().is_none() {
                return under_strip(strip, self.pairing.clone()).into_any_element();
            }
            let row = div()
                .size_full()
                .flex()
                .child(self.other_accounts(Rail::new(), cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(self.pairing.clone()),
                );
            return under_strip(strip, row).into_any_element();
        }
        let reconnecting = matches!(self.session.read(cx).state(), SessionState::Reconnecting);
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .child(self.places(width, strip, cx))
            .child(self.call_views.panel.clone())
            .child(self.call_views.card.clone())
            .child(self.call_views.picker.clone())
            // Chats stay readable offline, so the news floats over them
            // instead of replacing them.
            .when(reconnecting, |content| {
                content.child(
                    div()
                        .absolute()
                        .top_3()
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(
                            Alert::new(AlertTone::Warning, cx.tr("Reconnecting…")).description(
                                cx.tr("The connection dropped. natizap keeps trying."),
                            ),
                        ),
                )
            })
            .into_any_element()
    }

    /// The rail and the side column reaching the window's top, and beside
    /// them the title `strip` over the conversation and the profile, with
    /// what opens over them all.
    fn places(
        &mut self,
        width: Pixels,
        strip: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = *cx.theme();
        self.fit_side(f32::from(width), cx);
        let mode = self.arrangement.mode;
        // Chats side by side take the side column's room when the window
        // is too narrow for the column and two of them.
        let split = self.panes.is_split();
        let side_width = self.width_of(Part::Side, cx);
        let roomy = f32::from(width) - RAIL_WIDTH - side_width >= 2.0 * LEAST_CONVERSATION;
        let side_shown = mode != SideMode::Drawer && (!split || roomy);
        let drawer = self.drawer(theme, cx);
        let side =
            side_shown.then(|| Self::resizable(Part::Side, self.side_sheet(side_width, theme), cx));
        let profile = self.profile_sheet(width, theme, cx);
        div()
            .flex_1()
            .min_h_0()
            .w_full()
            .relative()
            .flex()
            .px_3()
            .pb_3()
            // A handle is let go wherever the pointer is.
            .on_drop(cx.listener(|this, _: &Resizing, _, cx| this.end_resizing(cx)))
            .child(
                div()
                    .h_full()
                    .flex()
                    .gap_2()
                    .pt_3()
                    .child(self.rail(cx))
                    .children(side),
            )
            .map(|row| {
                // A list folded by a narrow window has no width to drag.
                if side_shown && mode == SideMode::Open {
                    row.child(self.handle(Part::Side, theme, cx))
                } else {
                    row.child(handle_room())
                }
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(strip_room(strip))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .flex()
                            .child(
                                // Free to shrink below what it holds, so a long line in it
                                // is cut or wrapped instead of pushing it past the window.
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .h_full()
                                    .flex()
                                    .flex_col()
                                    .map(|chat| self.chat_area(chat, cx)),
                            )
                            .children(profile),
                    ),
            )
            .children(drawer)
            .children(self.picker.clone())
            .children(self.new_group.clone())
            .children(self.dialog.clone())
            .children(self.settings.clone())
            .children(self.status_viewer.clone())
            .children(self.status_composer.clone())
            .into_any_element()
    }

    /// The side column slid out over a narrow window, when the rail asked
    /// for it, over a scrim that slides it in again when clicked.
    fn drawer(&self, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        if !self.arrangement.drawer {
            return None;
        }
        let width = self.shared.layout.read(cx).span(Part::Side).open_size();
        Some(
            div()
                .absolute()
                .inset_0()
                .child(
                    div()
                        .id("drawer-scrim")
                        .absolute()
                        .inset_0()
                        .bg(theme.scrim)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.arrangement.drawer = false;
                            cx.notify();
                        })),
                )
                .child(
                    div()
                        .absolute()
                        .top_3()
                        .bottom_3()
                        .left(px(DRAWER_LEFT))
                        .occlude()
                        .child(slide_in(
                            "side-drawer",
                            self.side_sheet(width, theme)
                                .map(|drawer| theme.glass(drawer)),
                            -24.0,
                        )),
                ),
        )
    }

    /// The side column: the chat list, or the place the rail shows, or
    /// the account's own profile over them.
    fn side_sheet(&self, width: f32, theme: Theme) -> Div {
        let pane = sheet(theme).w(px(width)).h_full().flex_none();
        if let Some(profile) = self.own_profile.clone().filter(|_| self.own_shown) {
            return pane.child(slide_in(
                SharedString::from(format!("own-profile-{}", profile.entity_id())),
                div().size_full().child(profile),
                -24.0,
            ));
        }
        match self.place {
            Place::Status if let Some(status) = &self.places.status => pane.child(status.clone()),
            Place::Calls if let Some(calls) = &self.places.calls => pane.child(calls.clone()),
            Place::Calendar if let Some(calendar) = &self.places.calendar => {
                pane.child(calendar.clone())
            }
            Place::Channels if let Some((list, _)) = &self.places.channels => {
                pane.child(list.clone())
            }
            Place::Communities if let Some(communities) = &self.places.communities => {
                pane.child(communities.clone())
            }
            _ => pane.child(self.chat_list.clone()),
        }
    }

    /// The profile open, if one is. Each slides in from the side it opens
    /// on: beside the conversation, behind a handle resizing it, when a
    /// window `width` wide has room for both, over it otherwise, so the
    /// conversation never shrinks to nothing.
    fn profile_sheet(&self, width: Pixels, theme: Theme, cx: &mut Context<Self>) -> Option<Div> {
        let profile = self.profile.clone()?;
        let id = SharedString::from(format!("profile-{}", profile.entity_id()));
        let wide = self.width_of(Part::Profile, cx);
        let beside = self.arrangement.mode == SideMode::Open
            && f32::from(width) - RAIL_WIDTH - self.width_of(Part::Side, cx) - wide
                >= LEAST_CONVERSATION;
        let panel = slide_in(id, div().size_full().child(profile), 24.0);
        Some(if beside {
            let sheet = sheet(theme).w(px(wide)).h_full().flex_none().child(panel);
            Self::resizable(
                Part::Profile,
                div()
                    .h_full()
                    .flex()
                    .flex_none()
                    .child(self.handle(Part::Profile, theme, cx))
                    .child(sheet),
                cx,
            )
        } else {
            div()
                .absolute()
                .top_0()
                .right_0()
                .bottom_0()
                .w(px(wide))
                .rounded(theme.corner(SHEET_RADIUS))
                .bg(rgb(theme.panel))
                .map(|over| theme.glass(over))
                // Over the conversation: its clicks stay here, or the
                // header below would open the profile again.
                .occlude()
                .child(panel)
        })
    }
}

/// The sheet the call's stage sits on in the chat's area. Its inset
/// keeps the stage's square corners inside the sheet's round ones: GPUI
/// clips to rectangles only.
fn call_sheet(theme: Theme) -> Div {
    sheet(theme).mx_3().mt_1().mb_2().p_2()
}

/// A sheet of glass resting on the window: the side column, or a profile
/// beside the conversation. What it holds draws on its fill.
fn sheet(theme: Theme) -> Div {
    div()
        .rounded(theme.corner(SHEET_RADIUS))
        .bg(rgb(theme.panel))
        .map(|sheet| theme.glass_low(sheet))
}

/// The room the title strip takes, holding it when there is one.
fn strip_room(strip: Option<AnyElement>) -> Div {
    div().h(TITLE_STRIP_HEIGHT).flex_none().children(strip)
}

/// `body` under the title `strip` across the window, clear of macOS's
/// window buttons.
pub(super) fn under_strip(strip: Option<AnyElement>, body: impl IntoElement) -> Div {
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(strip_room(strip).pl(window_buttons_room()))
        .child(div().flex_1().min_h_0().child(body))
}
