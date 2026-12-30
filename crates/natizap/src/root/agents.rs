//! AI agents at work, as the window shows them: in the title bar, and in
//! the chats they work in, as someone typing shows.

use gpui::prelude::*;
use gpui::{Context, Entity};
use natizap_chats::ChatListView;
use natizap_mcp::{AgentActivity, AgentChatOpened, McpServer};

use super::{Place, Root};

impl Root {
    /// The title bar's badge for `mcp`'s agents, opening the chats it
    /// lists; and the chat list and conversation kept saying which chats
    /// agents work in.
    pub(super) fn follow_agents(
        mcp: &Entity<McpServer>,
        chat_list: &Entity<ChatListView>,
        cx: &mut Context<Self>,
    ) -> Entity<AgentActivity> {
        let list = chat_list.clone();
        cx.observe(mcp, move |root, mcp, cx| {
            let at_work = mcp.read(cx).at_work();
            list.update(cx, |list, cx| list.set_agents_at_work(at_work.clone(), cx));
            for chat in root.pane_views() {
                let at_work = at_work.clone();
                chat.update(cx, |chat, cx| chat.set_agents_at_work(at_work, cx));
            }
        })
        .detach();
        let agents = cx.new(|cx| AgentActivity::new(mcp.clone(), cx));
        cx.subscribe(&agents, |root, _, opened: &AgentChatOpened, cx| {
            root.turn_to(Place::Chats, cx);
            root.chat_with(&opened.chat, opened.title.clone().into(), cx);
        })
        .detach();
        agents
    }
}
