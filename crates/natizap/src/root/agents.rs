//! AI agents at work, as the window shows them: in the title bar, and in
//! the chats they work in, as someone typing shows.

use gpui::prelude::*;
use gpui::{Context, Entity};
use natizap_chats::ChatListView;
use natizap_mcp::{AgentActivity, AgentChatOpened, McpServer};
use natizap_messages::ConversationView;

use super::{Place, Root};

impl Root {
    /// The title bar's badge for `mcp`'s agents, opening the chats it
    /// lists; and the chat list and conversation kept saying which chats
    /// agents work in.
    pub(super) fn follow_agents(
        mcp: &Entity<McpServer>,
        chat_list: &Entity<ChatListView>,
        conversation: &Entity<ConversationView>,
        cx: &mut Context<Self>,
    ) -> Entity<AgentActivity> {
        let (list, chat) = (chat_list.clone(), conversation.clone());
        cx.observe(mcp, move |_, mcp, cx| {
            let at_work = mcp.read(cx).at_work();
            list.update(cx, |list, cx| list.set_agents_at_work(at_work.clone(), cx));
            chat.update(cx, |chat, cx| chat.set_agents_at_work(at_work, cx));
        })
        .detach();
        let agents = cx.new(|cx| AgentActivity::new(mcp.clone(), cx));
        cx.subscribe(&agents, |root, _, opened: &AgentChatOpened, cx| {
            root.place = Place::Chats;
            root.chat_with(&opened.chat, opened.title.clone().into(), cx);
        })
        .detach();
        agents
    }
}
