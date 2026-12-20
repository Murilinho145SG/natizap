//! The tools natizap offers agents: what each takes, and what it does with
//! what the app answers.

use std::collections::HashMap;
use std::path::Path;

use gpui::AsyncApp;
use natizap_protocol::{ChatId, PersonName};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::access::Access;
use crate::activity::{Doing, Summary};
use crate::directory::{self, Chat, Message, Target};
use crate::server::Asker;

/// Chats listed when the agent does not say how many.
pub(crate) const CHATS_LISTED: usize = 50;
/// Contacts listed when the agent does not say how many.
pub(crate) const CONTACTS_LISTED: usize = 100;
/// Messages read or found when the agent does not say how many.
pub(crate) const MESSAGES_READ: usize = 50;
/// The most messages one call reads or finds, so an answer stays a size an
/// agent can take in.
const MOST_MESSAGES: usize = 500;

/// What an agent sending a file is told until the user chooses a folder.
pub(crate) const NO_FILES: &str = "natizap lets agents send no files yet: choose the folder they \
     may send from in Settings → Agents";

/// A tool call, with its arguments.
#[derive(Debug, Deserialize)]
#[serde(tag = "name", content = "arguments", rename_all = "snake_case")]
pub(crate) enum Tool {
    ListChats(ListChats),
    ListContacts(ListContacts),
    ReadMessages(ReadMessages),
    SearchMessages(SearchMessages),
    SendMessage(SendMessage),
    SendFile(SendFile),
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListChats {
    query: Option<String>,
    #[serde(default)]
    unread_only: bool,
    #[serde(default)]
    include_archived: bool,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListContacts {
    query: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ReadMessages {
    chat: String,
    limit: Option<usize>,
    before: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SearchMessages {
    query: String,
    chat: Option<String>,
    limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SendMessage {
    chat: String,
    text: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct SendFile {
    chat: String,
    path: String,
    caption: Option<String>,
}

impl SendFile {
    /// What it sends, as the activity card shows it.
    fn shown(&self) -> String {
        let name = Path::new(&self.path)
            .file_name()
            .map_or_else(|| self.path.clone().into(), |name| name.to_string_lossy());
        match &self.caption {
            Some(caption) => format!("{name}: {caption}"),
            None => name.into_owned(),
        }
    }
}

impl Tool {
    /// The tool `tools/call`'s `params` name, with its arguments.
    ///
    /// # Errors
    ///
    /// Fails, saying why, for an unknown tool or arguments it does not
    /// take.
    pub(crate) fn parse(mut params: Value) -> Result<Self, String> {
        // Clients may leave out the arguments of a tool that needs none.
        if let Some(params) = params.as_object_mut() {
            params.entry("arguments").or_insert_with(|| json!({}));
        }
        serde_json::from_value(params).map_err(|error| error.to_string())
    }

    /// Why `access` does not let this tool run, if it does not.
    pub(crate) fn refused(&self, access: &Access) -> Option<&'static str> {
        if !access.agents {
            Some("AI agents are turned off in natizap: turn them on in Settings → Agents")
        } else if matches!(self, Self::SendMessage(_) | Self::SendFile(_)) && !access.sending {
            Some("natizap lets agents read but not send: allow sending in Settings → Agents")
        } else if matches!(self, Self::SendFile(_)) && access.files.is_none() {
            Some(NO_FILES)
        } else {
            None
        }
    }

    /// What the call does, as far as can be told before it runs.
    pub(crate) fn first_look(&self) -> Doing {
        match self {
            Self::ListChats(args) => Doing::ListingChats {
                query: args.query.clone(),
            },
            Self::ListContacts(args) => Doing::ListingContacts {
                query: args.query.clone(),
            },
            Self::ReadMessages(args) => Doing::Reading {
                chat: None,
                title: args.chat.clone(),
            },
            Self::SearchMessages(args) => Doing::Searching {
                query: args.query.clone(),
                within: args.chat.clone().map(|chat| (None, chat)),
            },
            Self::SendMessage(args) => Doing::Sending {
                chat: None,
                title: args.chat.clone(),
                text: args.text.clone(),
            },
            Self::SendFile(args) => Doing::Sending {
                chat: None,
                title: args.chat.clone(),
                text: args.shown(),
            },
        }
    }

    /// Runs the tool, asking the app through `asker` for what it needs and
    /// telling it, once found, which chat it works in.
    pub(crate) async fn run(self, asker: &Asker, cx: &mut AsyncApp) -> Result<Ran, String> {
        match self {
            Self::ListChats(args) => {
                let chats = asker.chats(cx).await?;
                Ok(Ran::new(
                    list_chats(&args, &chats),
                    ("{count} chat", "{count} chats"),
                ))
            }
            Self::ListContacts(args) => {
                let names = asker.names(cx).await?;
                Ok(Ran::new(
                    list_contacts(&args, &names),
                    ("{count} contact", "{count} contacts"),
                ))
            }
            Self::ReadMessages(args) => read(args, asker, cx).await,
            Self::SearchMessages(args) => search(args, asker, cx).await,
            Self::SendMessage(args) => {
                if args.text.trim().is_empty() {
                    return Err("the message is empty".into());
                }
                let (chats, names) = (asker.chats(cx).await?, asker.names(cx).await?);
                let target =
                    directory::find(&args.chat, &chats, &names).map_err(|why| why.to_string())?;
                asker.clarify(
                    Doing::Sending {
                        chat: Some(target.id.clone()),
                        title: target.title.clone(),
                        text: args.text.clone(),
                    },
                    cx,
                );
                let id = asker.send(target.id.clone(), args.text, cx).await?;
                Ok(sent(&id, &target))
            }
            Self::SendFile(args) => {
                let file = asker.sendable(&args.path, cx).await?;
                let (chats, names) = (asker.chats(cx).await?, asker.names(cx).await?);
                let target =
                    directory::find(&args.chat, &chats, &names).map_err(|why| why.to_string())?;
                asker.clarify(
                    Doing::Sending {
                        chat: Some(target.id.clone()),
                        title: target.title.clone(),
                        text: args.shown(),
                    },
                    cx,
                );
                let caption = args.caption.filter(|caption| !caption.trim().is_empty());
                let id = asker
                    .send_file(target.id.clone(), file, caption, cx)
                    .await?;
                Ok(sent(&id, &target))
            }
        }
    }
}

/// What a tool call gave: the agent's answer, and what came of it in a few
/// words, for the activity card.
#[derive(Debug)]
pub(crate) struct Ran {
    pub(crate) value: Value,
    pub(crate) summary: Summary,
}

impl Ran {
    /// A list, summed up by how many things it holds, in `words`.
    fn new(list: Value, words: (&'static str, &'static str)) -> Self {
        let count = list.as_array().map_or(0, Vec::len);
        Self {
            value: list,
            summary: Summary::counted(words, count),
        }
    }
}

/// What sending gave: the id WhatsApp gave the message, and its chat.
fn sent(id: &str, target: &Target) -> Ran {
    Ran {
        value: json!({
            "sent": true,
            "id": id,
            "chat": target.id.as_str(),
            "title": target.title,
        }),
        summary: Summary::said("Sent"),
    }
}

/// A page of a chat's messages.
async fn read(args: ReadMessages, asker: &Asker, cx: &mut AsyncApp) -> Result<Ran, String> {
    let (chats, names) = (asker.chats(cx).await?, asker.names(cx).await?);
    let target = directory::find(&args.chat, &chats, &names).map_err(|why| why.to_string())?;
    asker.clarify(
        Doing::Reading {
            chat: Some(target.id.clone()),
            title: target.title.clone(),
        },
        cx,
    );
    let limit = args.limit.unwrap_or(MESSAGES_READ).min(MOST_MESSAGES);
    let messages = asker
        .history(target.addresses.clone(), args.before, limit, cx)
        .await?;
    // A full page may have older messages behind it.
    let older = (messages.len() == limit)
        .then(|| messages.first().map(|message| message.sent_at))
        .flatten();
    let summary = Summary::counted(("{count} message", "{count} messages"), messages.len());
    let value = json!({
        "chat": target.id.as_str(),
        "title": target.title,
        "messages": messages
            .iter()
            .map(|message| directory::message_entry(message, &target.title, &names))
            .collect::<Vec<_>>(),
        "older_before": older,
    });
    Ok(Ran { value, summary })
}

/// The messages holding a text, in one chat or all.
async fn search(args: SearchMessages, asker: &Asker, cx: &mut AsyncApp) -> Result<Ran, String> {
    let (chats, names) = (asker.chats(cx).await?, asker.names(cx).await?);
    let within = match &args.chat {
        Some(chat) => {
            let target = directory::find(chat, &chats, &names).map_err(|why| why.to_string())?;
            asker.clarify(
                Doing::Searching {
                    query: args.query.clone(),
                    within: Some((Some(target.id.clone()), target.title.clone())),
                },
                cx,
            );
            Some(target.addresses)
        }
        None => None,
    };
    let limit = args.limit.unwrap_or(MESSAGES_READ).min(MOST_MESSAGES);
    let found = asker.search(within, args.query, limit, cx).await?;
    Ok(Ran::new(
        search_hits(&found, &chats, &names),
        ("{count} found", "{count} found"),
    ))
}

fn list_contacts(args: &ListContacts, names: &HashMap<ChatId, PersonName>) -> Value {
    let wanted = args.query.as_deref().map(str::to_lowercase);
    let mut people: Vec<_> = names
        .iter()
        .filter(|(_, name)| name.saved.is_some() || name.chosen.is_some())
        .filter(|(id, _)| {
            wanted.as_ref().is_none_or(|wanted| {
                directory::name_of(names, id)
                    .is_some_and(|name| name.to_lowercase().contains(wanted))
                    || id.as_str().contains(wanted.as_str())
            })
        })
        .collect();
    people.sort_by_key(|(id, _)| directory::name_of(names, id));
    Value::Array(
        people
            .into_iter()
            .take(args.limit.unwrap_or(CONTACTS_LISTED))
            .map(|(id, name)| directory::contact_entry(id, name))
            .collect(),
    )
}

/// Messages found, each naming the chat it is in.
fn search_hits(found: &[Message], chats: &[Chat], names: &HashMap<ChatId, PersonName>) -> Value {
    Value::Array(
        found
            .iter()
            .map(|message| {
                let chat = chats
                    .iter()
                    .find(|chat| chat.addresses.contains(&message.chat));
                let title = chat.map_or(message.chat.as_str(), |chat| &chat.title);
                let mut entry = directory::message_entry(message, title, names);
                entry["chat"] = json!(chat.map_or(&message.chat, |chat| &chat.id).as_str());
                entry["chat_title"] = json!(title);
                entry
            })
            .collect(),
    )
}

fn list_chats(args: &ListChats, chats: &[Chat]) -> Value {
    let wanted = args.query.as_deref().map(str::to_lowercase);
    Value::Array(
        chats
            .iter()
            .filter(|chat| args.include_archived || !chat.archived)
            .filter(|chat| !args.unread_only || chat.unread > 0)
            .filter(|chat| {
                wanted.as_ref().is_none_or(|wanted| {
                    chat.title.to_lowercase().contains(wanted)
                        || chat.id.as_str().contains(wanted.as_str())
                })
            })
            .take(args.limit.unwrap_or(CHATS_LISTED))
            .map(directory::chat_entry)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::catalog;

    /// Every tool listed is one natizap runs, given the arguments its
    /// schema requires.
    #[test]
    fn every_listed_tool_parses_with_its_required_arguments() {
        let catalog = catalog();
        let tools = catalog.as_array().map_or(&[][..], Vec::as_slice);
        assert_eq!(tools.len(), 6);
        for tool in tools {
            let required = tool["inputSchema"]["required"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let arguments: serde_json::Map<String, Value> = required
                .iter()
                .filter_map(Value::as_str)
                .map(|name| (name.to_owned(), json!("x")))
                .collect();
            let params = json!({ "name": tool["name"], "arguments": arguments });
            assert!(
                Tool::parse(params).is_ok(),
                "{} does not parse",
                tool["name"]
            );
        }
    }

    #[test]
    fn runs_nothing_until_agents_are_let_in_and_sends_only_when_allowed() -> Result<(), String> {
        let list = Tool::parse(json!({ "name": "list_chats" }))?;
        let send = Tool::parse(
            json!({ "name": "send_message", "arguments": { "chat": "x", "text": "hi" } }),
        )?;
        let file = Tool::parse(
            json!({ "name": "send_file", "arguments": { "chat": "x", "path": "notes.pdf" } }),
        )?;
        let closed = Access::default();
        let reading = Access {
            agents: true,
            sending: false,
            files: Some("/to-send".into()),
        };
        let texting = Access {
            agents: true,
            sending: true,
            files: None,
        };
        let sending = Access {
            files: reading.files.clone(),
            ..texting.clone()
        };
        assert!(list.refused(&closed).is_some());
        assert!(list.refused(&reading).is_none());
        assert!(send.refused(&reading).is_some());
        assert!(send.refused(&texting).is_none());
        assert!(file.refused(&reading).is_some());
        assert!(file.refused(&texting).is_some());
        assert!(file.refused(&sending).is_none());
        Ok(())
    }

    #[test]
    fn refuses_a_call_missing_a_required_argument() {
        assert!(
            Tool::parse(json!({ "name": "send_message", "arguments": { "chat": "x" } })).is_err()
        );
        assert!(Tool::parse(json!({ "name": "send_file", "arguments": { "chat": "x" } })).is_err());
    }

    #[test]
    fn lists_unarchived_chats_unless_asked_and_filters_by_name() {
        let chat = |id: &str, title: &str, archived: bool, unread: u32| Chat {
            id: ChatId::new(id),
            addresses: vec![ChatId::new(id)],
            title: title.into(),
            unread,
            pinned: false,
            muted: false,
            archived,
            preview: None,
            sent_at: None,
        };
        let chats = [
            chat("1@g.us", "Family", false, 2),
            chat("2@g.us", "Old family", true, 0),
            chat("3@g.us", "Work", false, 0),
        ];
        let args = |query: Option<&str>, unread_only, include_archived| ListChats {
            query: query.map(str::to_owned),
            unread_only,
            include_archived,
            limit: None,
        };
        let count = |value: Value| value.as_array().map_or(0, Vec::len);
        assert_eq!(count(list_chats(&args(None, false, false), &chats)), 2);
        assert_eq!(
            count(list_chats(&args(Some("family"), false, true), &chats)),
            2
        );
        assert_eq!(count(list_chats(&args(None, true, false), &chats)), 1);
    }
}
