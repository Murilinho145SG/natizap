//! The chat lists the phone keeps: the ones the user made, and a
//! business's labels, each with the chats in it.

use std::sync::Arc;

use whatsapp_rust::{ChatLabel, ChatLabelChange, ChatLabelsView, Client, Jid};

use crate::actions::jid;
use crate::{ActionError, ChatId};

/// `LabelEditAction.ListType.PREDEFINED`: a business's labels, such as
/// "New customer", which its phone shows among the lists.
const PREDEFINED: i32 = 4;

/// One list of chats, as the phone shows it over the chat list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneList {
    /// WhatsApp's id for it.
    pub id: String,
    /// What the user named it.
    pub name: String,
    /// The chats in it, by the address WhatsApp filed each under.
    pub chats: Vec<ChatId>,
}

/// The lists, in the phone's order, read from what the client keeps of
/// the account's synced settings; built first if it never was.
pub(crate) async fn lists(client: Arc<Client>) -> Result<Vec<PhoneList>, ActionError> {
    let labels = client.labels();
    labels
        .guard()
        .map_err(|error| ActionError::refused(&error))?
        .rebuild_if_uninitialized()
        .await
        .map_err(|error| ActionError::refused(&error))?;
    let view = labels
        .view_all()
        .await
        .map_err(|error| ActionError::refused(&error))?;
    Ok(shown(&view))
}

/// Makes the list `name`, after those there are.
pub(crate) async fn create(client: Arc<Client>, name: String) -> Result<PhoneList, ActionError> {
    let refused = |error: &_| ActionError::refused(error);
    let labels = client.labels();
    let labels = labels.guard().map_err(|error| refused(&error))?;
    labels
        .rebuild_if_uninitialized()
        .await
        .map_err(|error| refused(&error))?;
    let view = labels.view_all().await.map_err(|error| refused(&error))?;
    let id = free_id(&view);
    labels
        .write_label(&ChatLabel::custom(&id, &name))
        .await
        .map_err(|error| refused(&error))?;
    Ok(PhoneList {
        id,
        name,
        chats: Vec::new(),
    })
}

/// An id no list has: the phone numbers them, and writing to one in use
/// would replace that list.
fn free_id(view: &ChatLabelsView) -> String {
    let last = view
        .labels
        .iter()
        .filter_map(|label| label.id.parse::<u64>().ok())
        .max();
    last.map_or(1, |last| last + 1).to_string()
}

/// Puts the chat known by `addresses`, the one it is filed under first,
/// in the list `id`, or takes it out, on all the account's devices.
pub(crate) async fn set_in_list(
    client: Arc<Client>,
    id: String,
    addresses: Vec<ChatId>,
    listed: bool,
) -> Result<(), ActionError> {
    let labels = client
        .labels()
        .guard()
        .map_err(|error| ActionError::refused(&error))?;
    let view = labels
        .view_all()
        .await
        .map_err(|error| ActionError::refused(&error))?;
    let held: Vec<Jid> = view
        .chats_for_label(&id)
        .filter(|jid| addresses.contains(&ChatId::new(&jid.to_string())))
        .cloned()
        .collect();
    let chats = match (listed, held.is_empty(), addresses.first()) {
        // Its phone-number and LID addresses may both be in the list.
        (false, _, _) => held,
        (true, true, Some(chat)) => vec![jid(chat)?],
        (true, _, _) => Vec::new(),
    };
    let changes: Vec<ChatLabelChange<'_>> = chats
        .iter()
        .map(|chat_jid| {
            let label_id = id.as_str();
            if listed {
                ChatLabelChange::Add { label_id, chat_jid }
            } else {
                ChatLabelChange::Remove { label_id, chat_jid }
            }
        })
        .collect();
    if changes.is_empty() {
        return Ok(());
    }
    labels
        .apply_chat_labels(&changes)
        .await
        .map_err(|error| ActionError::refused(&error))?;
    Ok(())
}

/// The lists of `view` the phone shows over the chat list.
fn shown(view: &ChatLabelsView) -> Vec<PhoneList> {
    view.labels
        .iter()
        .filter(|label| shows(label))
        .map(|label| PhoneList {
            id: label.id.clone(),
            name: label.name.clone(),
            chats: view
                .chats_for_label(&label.id)
                .map(|jid| ChatId::new(&jid.to_string()))
                .collect(),
        })
        .collect()
}

/// Whether the phone shows `label` as a list: one the user made or a
/// business label, not hidden; the built-in ones (unread, groups,
/// favorites…) natizap draws itself.
fn shows(label: &ChatLabel) -> bool {
    let kind = label.is_custom() || label.list_type == Some(PREDEFINED);
    kind && label.is_active != Some(false) && !label.name.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use whatsapp_rust::{ChatLabel, ChatLabelMembership, ChatLabelsSyncState, ChatLabelsView};

    use super::*;

    #[test]
    fn shows_the_user_s_lists_and_business_labels_with_their_chats()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut favorites = ChatLabel::new("3", "Favorites");
        favorites.list_type = Some(3);
        let mut business = ChatLabel::new("1", "New customer");
        business.predefined_id = Some(1);
        business.list_type = Some(PREDEFINED);
        let mut hidden = ChatLabel::custom("8", "Old");
        hidden.is_active = Some(false);
        let view = ChatLabelsView::new(
            ChatLabelsSyncState::Synced { version: 1 },
            vec![ChatLabel::custom("7", "Work"), favorites, business, hidden],
            vec![ChatLabelMembership::new(
                "7",
                "5511987654321@s.whatsapp.net".parse()?,
            )],
        );

        assert_eq!(free_id(&view), "9", "a hidden list keeps its number");
        let lists = shown(&view);
        let names: Vec<&str> = lists.iter().map(|list| list.name.as_str()).collect();
        assert_eq!(names, ["Work", "New customer"]);
        assert_eq!(
            lists[0].chats,
            [ChatId::new("5511987654321@s.whatsapp.net")]
        );
        assert_eq!(lists[1].chats, []);
        Ok(())
    }
}
