//! The account's groups, all at once: what each is called.

use gpui::{App, Task};
use whatsapp_rust::Jid;

use crate::{ActionError, ChatId, Protocol};

impl Protocol {
    /// What each group the account is in is called now, by its address:
    /// one short question, however many groups there are.
    pub fn group_names(&self, cx: &App) -> Task<Result<Vec<(ChatId, String)>, ActionError>> {
        self.connection.run(cx, |client| async move {
            let groups = client
                .groups()
                .list_participating()
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))?;
            Ok(groups
                .into_iter()
                .filter_map(|group| Some((address(&group.id), group.subject?)))
                .collect())
        })
    }
}

fn address(jid: &Jid) -> ChatId {
    ChatId::new(&jid.to_non_ad().to_string())
}
