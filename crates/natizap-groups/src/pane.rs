//! The Communities place: each community with its groups, the
//! announcements group first; a group the account is in opens its chat,
//! the others can be joined.

use gpui::prelude::*;
use gpui::{Context, Entity, EventEmitter, FontWeight, SharedString, Window, div, px, rgb};
use natizap_protocol::{ChatId, Community, CommunityGroup};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT};
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, Tr as _, avatar, fill, icon_disc, list_empty,
    place_title,
};

use crate::book::CommunityBook;
use crate::keys::NewGroup;

/// The user picked a group they are in: the app opens its chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommunityGroupOpened {
    /// The group's address.
    pub group: ChatId,
    /// Its name, until the chat has messages to name it.
    pub name: SharedString,
}

/// The communities, in place of the chat list.
pub struct CommunitiesPane {
    book: Entity<CommunityBook>,
    /// The chat on screen, lit when it is one of the groups.
    open: Option<ChatId>,
}

impl std::fmt::Debug for CommunitiesPane {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CommunitiesPane").finish_non_exhaustive()
    }
}

impl EventEmitter<CommunityGroupOpened> for CommunitiesPane {}

impl CommunitiesPane {
    /// Shows `book`'s communities.
    pub fn new(book: Entity<CommunityBook>, cx: &mut Context<Self>) -> Self {
        cx.observe(&book, |_, _, cx| cx.notify()).detach();
        book.update(cx, CommunityBook::refresh);
        Self { book, open: None }
    }

    /// Lights the group whose chat is on screen, if `chat` is one.
    pub fn show(&mut self, chat: Option<&ChatId>, cx: &mut Context<Self>) {
        self.open = chat.cloned();
        cx.notify();
    }

    fn community(&self, community: &Community, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let groups: Vec<_> = community
            .groups
            .iter()
            .map(|group| self.group(community, group, cx).into_any_element())
            .collect();
        div()
            .flex()
            .flex_col()
            .pb_2()
            .child(
                div()
                    .px_5()
                    .pt_3()
                    .pb_1()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(avatar(
                        community.id.as_str(),
                        &community.name,
                        None,
                        px(40.0),
                    ))
                    .child(
                        div()
                            .truncate()
                            .font_family(DISPLAY_FONT)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(15.0))
                            .child(community.name.clone()),
                    ),
            )
            .children(groups)
            .child(div().mx_5().mt_1().h(px(1.0)).bg(rgb(theme.line)))
    }

    fn group(
        &self,
        community: &Community,
        group: &CommunityGroup,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let book = self.book.read(cx);
        let member = book.is_member(&group.id);
        let open = self.open.as_ref() == Some(&group.id);
        let joining = book.is_joining(&group.id);
        let opened = CommunityGroupOpened {
            group: group.id.clone(),
            name: SharedString::from(group.name.clone()),
        };
        let (community_id, group_id) = (community.id.clone(), group.id.clone());
        let line = match (group.announcements, group.members) {
            (true, _) => cx.tr("Announcements").to_owned(),
            (false, Some(members)) => {
                fill(cx.tr("{count} members"), &[("count", &members.to_string())])
            }
            (false, None) => String::new(),
        };
        div()
            .id(SharedString::from(format!(
                "community-group-{}",
                group.id.as_str()
            )))
            .mx_2()
            .ml(px(20.0))
            .px_3()
            .py_1p5()
            .flex()
            .items_center()
            .gap_3()
            .rounded(theme.corner(8.0))
            .when(open, |row| row.bg(rgb(theme.raised)))
            .when(member, |row| {
                row.cursor_pointer()
                    .hover(|row| row.bg(theme.hover))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(opened.clone())))
            })
            .child(icon_disc(
                if group.announcements {
                    Icon::Channel
                } else {
                    Icon::Chats
                },
                34.0,
                theme,
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().truncate().child(group.name.clone()))
                    .when(!line.is_empty(), |row| {
                        row.child(
                            div()
                                .truncate()
                                .text_size(px(12.0))
                                .text_color(rgb(theme.muted))
                                .child(line),
                        )
                    }),
            )
            .when(!member, |row| {
                row.child(
                    Button::new(SharedString::from(format!("join-{}", group.id.as_str())))
                        .label(cx.tr(if joining { "Joining…" } else { "Join" }))
                        .size(ButtonSize::Small)
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(move |pane, _, _, cx| {
                            pane.book
                                .update(cx, |book, cx| book.join(&community_id, &group_id, cx));
                        })),
                )
            })
    }
}

impl Render for CommunitiesPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let communities = self.book.read(cx).communities().to_vec();
        let shown: Vec<_> = communities
            .iter()
            .map(|community| self.community(community, cx).into_any_element())
            .collect();
        let empty = shown.is_empty();
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_color(rgb(theme.text))
            .child(
                place_title(cx.tr("Communities")).child(
                    Button::new("communities-new-group")
                        .icon(Icon::Plus)
                        .variant(ButtonVariant::Ghost)
                        .round()
                        .tooltip(cx.tr("New group"))
                        .on_click(|_, window, cx| {
                            window.dispatch_action(Box::new(NewGroup), cx);
                        }),
                ),
            )
            .child(
                div()
                    .id("community-list")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .pb_3()
                    .children(shown)
                    .when(empty, |list| {
                        list.child(list_empty(
                            Icon::Community,
                            cx.tr("No communities yet"),
                            cx.tr("Communities you join on your phone show up here."),
                            theme,
                        ))
                    }),
            )
    }
}
