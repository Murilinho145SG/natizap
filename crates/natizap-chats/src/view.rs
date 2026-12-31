use chrono::Local;
use gpui::prelude::*;
use gpui::{
    AnyView, App, ClickEvent, Context, Div, Entity, EventEmitter, MouseButton, MouseDownEvent,
    MouseUpEvent, SharedString, UniformListScrollHandle, Window, div, px, relative, rgb,
    uniform_list,
};
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{
    Button, ButtonVariant, Icon, TextInput, Tr as _, avatar, list_empty, place_title, scrollbar,
    skeleton, status_ring,
};

use std::collections::{HashMap, HashSet};

use natizap_profiles::ProfilePictures;
use natizap_protocol::{ChatAction, ChatId};

use crate::filters::{Filter, chips, none_shown, search_field};
use crate::list::{ChatList, ChatRow};
use crate::switcher::NewChat;

mod dragging;
mod folders;
mod lists;
mod menu;
mod row;
mod searching;
mod stepping;

pub use dragging::DraggedChat;
pub use folders::LockedChatsRequested;
use folders::{ARCHIVE_ABOUT, Folder, LOCKED_ABOUT, folder_header};
use menu::ChatPopup;
pub use menu::{ChatForgotten, InfoRequested, LetThroughToggled, LockWanted};
use row::{Line, chat_row, folded_row};
pub use searching::QueryChanged;
pub use stepping::{ChatAt, ChatStep, NextChat, NextUnreadChat, PreviousChat};

const ROW_HEIGHT: f32 = 68.0;
const AVATAR_SIZE: f32 = 44.0;

/// The status behind `addresses`, and whether it holds anything unseen: the
/// address the status is filed under, which is not always the chat's own id
/// (a chat can be keyed by its phone number while its status is under its
/// LID).
fn status_behind(addresses: &[ChatId], rings: &HashMap<ChatId, bool>) -> Option<(ChatId, bool)> {
    addresses
        .iter()
        .find_map(|address| rings.get(address).map(|&unseen| (address.clone(), unseen)))
}

/// The chat list column: heading, archive entry and the scrollable chats.
#[derive(Debug)]
pub struct ChatListView {
    list: Entity<ChatList>,
    pictures: Entity<ProfilePictures>,
    selected: Option<ChatId>,
    syncing: bool,
    search: Entity<TextInput>,
    filter: Filter,
    /// Which chats show: the rest, the archive or the locked chats.
    folder: Folder,
    /// Whether natizap has an app lock, which chats can be locked behind.
    lock_available: bool,
    /// Every address of the chats let through Do Not Disturb.
    let_through: HashSet<ChatId>,
    /// How far the list is scrolled, for its scrollbar.
    scroll: UniformListScrollHandle,
    /// The chats matching a search, above the messages holding it.
    search_scroll: UniformListScrollHandle,
    /// What is typed in the search field, as last told.
    query: String,
    /// The messages holding what is typed, as the app hands them over.
    message_results: Option<AnyView>,
    /// Who has a status, and whether it holds something unseen.
    rings: HashMap<ChatId, bool>,
    /// What AI agents do in which chats.
    agents: HashMap<ChatId, SharedString>,
    /// A chat's right-click menu or one of its questions, when open.
    popup: Option<ChatPopup>,
    /// What was written in which chats and not sent yet.
    drafts: HashMap<ChatId, SharedString>,
    /// Folded to a column of pictures, too narrow for names.
    folded: bool,
}

/// The user picked a chat in the list.
#[derive(Debug, Clone)]
pub struct ChatSelected(pub ChatRow);

impl EventEmitter<ChatSelected> for ChatListView {}

/// The user asked to read a chat beside the one on screen: Ctrl+click on
/// it, or Open beside from its menu.
#[derive(Debug, Clone)]
pub struct ChatOpenedBeside(pub ChatRow);

impl EventEmitter<ChatOpenedBeside> for ChatListView {}

/// The user asked from a chat's menu for its messages older than those
/// kept here, which only the phone may still have.
#[derive(Debug, Clone)]
pub struct EarlierRequested(pub ChatRow);

impl EventEmitter<EarlierRequested> for ChatListView {}

/// The user asked to read a chat in a new tab: a middle click on it, or
/// Open in new tab from its menu.
#[derive(Debug, Clone)]
pub struct ChatOpenedInTab(pub ChatRow);

impl EventEmitter<ChatOpenedInTab> for ChatListView {}
impl EventEmitter<QueryChanged> for ChatListView {}
impl EventEmitter<ChatForgotten> for ChatListView {}
impl EventEmitter<LetThroughToggled> for ChatListView {}
impl EventEmitter<InfoRequested> for ChatListView {}
impl EventEmitter<LockWanted> for ChatListView {}

/// The user clicked the ringed avatar of someone with a status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusRequested(pub ChatId);

impl EventEmitter<StatusRequested> for ChatListView {}

impl ChatListView {
    /// Creates a view that re-renders whenever `list` changes or a chat's
    /// picture arrives.
    pub fn new(
        list: Entity<ChatList>,
        pictures: Entity<ProfilePictures>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe(&list, |_, _, cx| cx.notify()).detach();
        cx.observe(&pictures, |_, _, cx| cx.notify()).detach();
        let search = cx.new(|cx| TextInput::new("Search", cx));
        // Typing narrows the list, and searches the messages.
        cx.observe(&search, |view, _, cx| {
            view.query_changed(cx);
            cx.notify();
        })
        .detach();
        Self {
            list,
            pictures,
            selected: None,
            syncing: false,
            search,
            filter: Filter::All,
            folder: Folder::Chats,
            lock_available: false,
            let_through: HashSet::new(),
            scroll: UniformListScrollHandle::new(),
            search_scroll: UniformListScrollHandle::new(),
            query: String::new(),
            message_results: None,
            rings: HashMap::new(),
            agents: HashMap::new(),
            popup: None,
            drafts: HashMap::new(),
            folded: false,
        }
    }

    /// Says, in place of their last message, which chats AI agents work in
    /// and how: "Claude Code is reading…", by any address of the chat.
    pub fn set_agents_at_work(
        &mut self,
        agents: HashMap<ChatId, SharedString>,
        cx: &mut Context<Self>,
    ) {
        if self.agents != agents {
            self.agents = agents;
            cx.notify();
        }
    }

    /// Shows, in place of their last message, what was written in these
    /// chats and not sent yet.
    pub fn set_drafts(&mut self, drafts: HashMap<ChatId, SharedString>, cx: &mut Context<Self>) {
        if self.drafts != drafts {
            self.drafts = drafts;
            cx.notify();
        }
    }

    /// Folds the list to a column of the chats' pictures, as when its
    /// column is dragged too narrow for their names, or opens it again.
    pub fn set_folded(&mut self, folded: bool, cx: &mut Context<Self>) {
        if self.folded != folded {
            self.folded = folded;
            cx.notify();
        }
    }

    /// Whether the first sync after linking is still under way: an empty
    /// list then shows placeholders rather than "no chats".
    pub fn set_syncing(&mut self, syncing: bool, cx: &mut Context<Self>) {
        if self.syncing != syncing {
            self.syncing = syncing;
            cx.notify();
        }
    }

    /// Rings the avatars of people with a status, by every address they go
    /// by: `true` while it holds something unseen.
    pub fn set_status_rings(&mut self, rings: HashMap<ChatId, bool>, cx: &mut Context<Self>) {
        self.rings = rings;
        cx.notify();
    }

    /// Marks `chat` as the one on screen, e.g. after going back to it, or
    /// none once the chat closes.
    pub fn show(&mut self, chat: Option<&ChatId>, cx: &mut Context<Self>) {
        self.selected = chat.cloned();
        cx.notify();
    }

    fn select(&mut self, row: ChatRow, cx: &mut Context<Self>) {
        self.selected = Some(row.id.clone());
        cx.emit(ChatSelected(row));
        cx.notify();
    }
}

impl Render for ChatListView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        if self.folded {
            // Only the chats' pictures: no room for a title or a search.
            let rows = self.shown_rows(cx);
            return div()
                .size_full()
                .flex()
                .flex_col()
                .pt_3()
                .text_color(rgb(theme.text))
                .child(Self::chats(rows, &self.scroll, cx))
                .children(self.popup(cx))
                .into_any_element();
        }
        let list = self.list.read(cx);
        let source = self.folder.rows(list);
        let query = self.search.read(cx).text().to_owned();
        let (every_row, lists) = (list.rows().clone(), list.lists().clone());
        // A list the phone deleted leaves nothing to show by.
        if let Filter::List(id) = &self.filter
            && !lists.iter().any(|list| list.id == *id)
        {
            self.filter = Filter::All;
        }
        let rows = self.shown_rows(cx);
        let narrowing = !query.trim().is_empty() || self.filter != Filter::All;

        let nothing_yet = source.is_empty();
        let body = if let Some(searching) = self.searching(rows.clone(), cx) {
            searching
        } else if rows.is_empty() && nothing_yet && self.syncing {
            placeholder_rows(theme).into_any_element()
        } else if rows.is_empty() && !narrowing && self.folder == Folder::Chats {
            empty_state(theme, cx).into_any_element()
        } else if rows.is_empty() {
            none_shown(&self.filter, theme, cx).into_any_element()
        } else {
            let catching_up = self.filter == Filter::Unread && self.folder == Folder::Chats;
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .when(catching_up, |body| {
                    body.child(Self::mark_all_read(&rows, cx))
                })
                .child(Self::chats(rows, &self.scroll, cx))
                .child(scrollbar("chats-scrollbar", &self.scroll, window, cx))
                .into_any_element()
        };

        let view = cx.weak_entity();
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(theme.text))
            .child(match self.folder {
                Folder::Archive => folder_header("Archived", ARCHIVE_ABOUT, cx),
                Folder::Locked => folder_header("Locked chats", LOCKED_ABOUT, cx),
                Folder::Chats => place_title(cx.tr("Chats")).child(
                    Button::new("new-chat")
                        .icon(Icon::Plus)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("New chat"))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(NewChat), cx);
                        }),
                ),
            })
            .child(search_field(&self.search, theme))
            .when(self.folder == Folder::Chats, |panel| {
                panel.child(div().pt_2p5().child(chips(
                    &self.filter,
                    &every_row,
                    &lists,
                    move |filter, cx| {
                        let _ = view.update(cx, |view, cx| {
                            view.filter = filter;
                            cx.notify();
                        });
                    },
                    cx.listener(|view, _, window, cx| view.name_list(None, window, cx)),
                    theme,
                    cx,
                )))
            })
            .child(div().h_2())
            .when(self.folder == Folder::Chats && !narrowing, |panel| {
                let entries: Vec<Div> = self
                    .locked_entry(theme, cx)
                    .into_iter()
                    .chain(self.archive_entry(theme, cx))
                    .collect();
                panel.children(entries)
            })
            .child(body)
            .children(self.popup(cx))
            .into_any_element()
    }
}

impl ChatListView {
    /// A button marking every chat in `rows` read at once, over the
    /// unread chats.
    fn mark_all_read(rows: &[ChatRow], cx: &mut Context<Self>) -> Div {
        let rows = rows.to_vec();
        div().flex().justify_end().px_4().pb_1().child(
            Button::new("mark-all-read")
                .label(cx.tr("Mark all as read"))
                .variant(ButtonVariant::Ghost)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let list = this.list.read(cx);
                    for row in &rows {
                        list.act(row, ChatAction::MarkRead(true), cx);
                    }
                })),
        )
    }

    /// `rows` as a lazily drawn list: only rows on screen are built.
    fn chats(
        rows: Vec<ChatRow>,
        scroll: &UniformListScrollHandle,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = *cx.theme();
        let count = rows.len();
        uniform_list(
            "chats",
            count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                let now = Local::now();
                rows[range]
                    .iter()
                    .map(|row| {
                        let selected = this.selected.as_ref() == Some(&row.id)
                            || matches!(
                                &this.popup,
                                Some(ChatPopup::Menu(chat, _)) if *chat == row.id
                            );
                        let clicked = row.clone();
                        let pressed = row.id.clone();
                        // Only rows on screen ask, so pictures load as the
                        // list scrolls.
                        let picture = this
                            .pictures
                            .update(cx, |pictures, cx| pictures.picture(&row.id, cx));
                        let face = avatar(row.id.as_str(), &row.title, picture, px(AVATAR_SIZE));
                        let ring = status_behind(&row.addresses, &this.rings);
                        let face = match ring {
                            Some((poster, unseen)) => {
                                status_ring(face, Some(unseen), theme)
                                    .id(SharedString::from(format!("ring-{}", row.id.as_str())))
                                    .on_click(cx.listener(move |_, _, _, cx| {
                                        // The row behind would open the chat.
                                        cx.stop_propagation();
                                        cx.emit(StatusRequested(poster.clone()));
                                    }))
                                    .into_any_element()
                            }
                            None => status_ring(face, None, theme).into_any_element(),
                        };
                        let agent = row
                            .addresses
                            .iter()
                            .chain([&row.id])
                            .find_map(|address| this.agents.get(address).cloned());
                        // A draft shows only away from the chat: in it, the
                        // composer holds the text.
                        let draft = this
                            .drafts
                            .get(&row.id)
                            .filter(|_| !selected)
                            .cloned()
                            .map(Line::Draft);
                        let line = match agent {
                            Some(agent) => Some(Line::Agent(agent)),
                            None => this
                                .list
                                .read(cx)
                                .typing_line(row, cx)
                                .map(Line::Typing)
                                .or(draft),
                        };
                        let shown = if this.folded {
                            folded_row(row, face, theme)
                        } else {
                            chat_row(row, face, line, now, theme, cx)
                        };
                        let dragged = DraggedChat(clicked.clone());
                        let tabbed = clicked.clone();
                        div().w_full().px_2().child(
                            shown
                                // The open chat sits under a lens of glass.
                                .when(selected, |row| theme.glass_low(row.bg(rgb(theme.raised))))
                                .on_drag(dragged, DraggedChat::chip)
                                .on_click(cx.listener(move |this, click: &ClickEvent, _, cx| {
                                    if click.modifiers().secondary(cx) {
                                        cx.emit(ChatOpenedBeside(clicked.clone()));
                                    } else {
                                        this.select(clicked.clone(), cx);
                                    }
                                }))
                                .on_mouse_up(
                                    MouseButton::Middle,
                                    cx.listener(move |_, _: &MouseUpEvent, _, cx| {
                                        cx.emit(ChatOpenedInTab(tabbed.clone()));
                                    }),
                                )
                                .on_mouse_down(
                                    MouseButton::Right,
                                    cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                        this.open_menu(pressed.clone(), event.position, cx);
                                    }),
                                ),
                        )
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(scroll)
        .flex_1()
        .pb_2()
    }
}

/// Chat-shaped placeholders while the first sync fills the list.
fn placeholder_rows(theme: Theme) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .px_2()
        .children((0..7_usize).map(|index| {
            div()
                .h(px(ROW_HEIGHT))
                .px_3()
                .flex()
                .items_center()
                .gap_3()
                .child(skeleton(
                    ("chat-avatar", index),
                    div().size(px(AVATAR_SIZE)).flex_none().rounded_full(),
                    theme,
                ))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(skeleton(
                            ("chat-title", index),
                            div()
                                .w(relative(0.45))
                                .h(px(12.0))
                                .rounded(theme.corner(6.0)),
                            theme,
                        ))
                        .child(skeleton(
                            ("chat-preview", index),
                            div()
                                .w(relative(0.8))
                                .h(px(10.0))
                                .rounded(theme.corner(6.0)),
                            theme,
                        )),
                )
        }))
}

fn empty_state(theme: Theme, cx: &App) -> Div {
    div()
        .flex_1()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .pb_16()
        .child(list_empty(
            Icon::Chats,
            cx.tr("No chats yet"),
            cx.tr("Messages you send or receive on your phone will show up here."),
            theme,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_status_under_the_address_that_holds_it() {
        let phone = ChatId::new("5511999999999@s.whatsapp.net");
        let lid = ChatId::new("123456789@lid");
        let rings = HashMap::from([(lid.clone(), true)]);
        assert_eq!(
            status_behind(&[phone, lid.clone()], &rings),
            Some((lid, true))
        );
    }

    #[test]
    fn a_chat_without_a_status_has_no_ring() {
        let chat = ChatId::new("5511999999999@s.whatsapp.net");
        assert_eq!(status_behind(&[chat], &HashMap::new()), None);
    }
}
