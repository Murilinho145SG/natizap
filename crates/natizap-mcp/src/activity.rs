//! What agents are doing and have just done, as the activity card shows it
//! live: one entry per tool call, from when it starts until it ends.

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use natizap_protocol::ChatId;
use natizap_ui::fill;

/// Entries kept; older ones fall off.
const KEPT: usize = 20;
/// How long a chat keeps saying an agent works in it once the agent is
/// done: reading takes a blink, too quick to see.
pub(crate) const LINGER: Duration = Duration::from_secs(4);

/// One tool call an agent made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Activity {
    pub(crate) id: u64,
    /// The agent, by the name it gave.
    pub(crate) agent: String,
    pub(crate) doing: Doing,
    pub(crate) progress: Progress,
    /// When it started, in Unix seconds.
    pub(crate) at: i64,
    /// When it ended.
    pub(crate) ended: Option<Instant>,
}

/// What a tool call does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Doing {
    ListingChats {
        query: Option<String>,
    },
    ListingContacts {
        query: Option<String>,
    },
    /// `chat` once found from what the agent named, shown as `title`.
    Reading {
        chat: Option<ChatId>,
        title: String,
    },
    Searching {
        query: String,
        within: Option<(Option<ChatId>, String)>,
    },
    Sending {
        chat: Option<ChatId>,
        title: String,
        text: String,
    },
}

impl Doing {
    /// The chat it happens in, once known.
    pub(crate) fn chat(&self) -> Option<&ChatId> {
        match self {
            Self::Reading { chat, .. }
            | Self::Sending { chat, .. }
            | Self::Searching {
                within: Some((chat, _)),
                ..
            } => chat.as_ref(),
            _ => None,
        }
    }

    /// What it does in its chat, as the chat says it, with `{agent}` for
    /// who: "{agent} is reading…".
    fn typing_line(&self) -> &'static str {
        match self {
            Self::ListingChats { .. } | Self::ListingContacts { .. } => "{agent} is looking…",
            Self::Reading { .. } => "{agent} is reading…",
            Self::Searching { .. } => "{agent} is searching…",
            Self::Sending { .. } => "{agent} is writing…",
        }
    }
}

/// What to call an agent that named itself `client`: its product's name
/// for the agents people use most, else the name tidied up.
pub(crate) fn agent_name(client: &str) -> String {
    let lower = client.to_lowercase();
    let known = [
        ("claude-code", "Claude Code"),
        ("claude", "Claude"),
        ("codex", "Codex"),
        ("gemini", "Gemini"),
        ("cursor", "Cursor"),
        ("visual studio code", "VS Code"),
        ("vscode", "VS Code"),
    ];
    if let Some((_, name)) = known.iter().find(|(key, _)| lower.contains(key)) {
        return (*name).to_owned();
    }
    let tidy = client.replace(['-', '_'], " ");
    let mut letters = tidy.chars();
    letters.next().map_or_else(
        || "An agent".to_owned(),
        |first| first.to_uppercase().chain(letters).collect(),
    )
}

/// What came of a tool call, in a few words: "50 messages".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Summary {
    /// The words, with `{count}` for how many, when there is one…
    pub(crate) one: &'static str,
    /// …and when there are several, or none.
    pub(crate) many: &'static str,
    pub(crate) count: usize,
}

impl Summary {
    /// `count` things, said by `one` or `many`.
    pub(crate) fn counted((one, many): (&'static str, &'static str), count: usize) -> Self {
        Self { one, many, count }
    }

    /// Words that count nothing.
    pub(crate) fn said(words: &'static str) -> Self {
        Self::counted((words, words), 0)
    }

    /// The words that fit the count, with `{count}` still in them.
    pub(crate) fn words(self) -> &'static str {
        if self.count == 1 { self.one } else { self.many }
    }
}

/// How far a tool call got.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Progress {
    Working,
    /// Done, with what came of it.
    Done(Summary),
    /// Refused or failed, and why.
    Failed(String),
}

/// The latest tool calls, newest first.
#[derive(Debug, Default)]
pub(crate) struct Journal {
    entries: VecDeque<Activity>,
    started: u64,
}

impl Journal {
    /// Files a call `agent` started, doing `doing`, at Unix second `at`;
    /// its id follows it.
    pub(crate) fn begin(&mut self, agent: &str, doing: Doing, at: i64) -> u64 {
        self.started += 1;
        self.entries.push_front(Activity {
            id: self.started,
            agent: agent.to_owned(),
            doing,
            progress: Progress::Working,
            at,
            ended: None,
        });
        self.entries.truncate(KEPT);
        self.started
    }

    /// The call `id` turned out to do `doing`, once what it named was found.
    pub(crate) fn clarify(&mut self, id: u64, doing: Doing) {
        if let Some(entry) = self.entry(id) {
            entry.doing = doing;
        }
    }

    /// The call `id` ended.
    pub(crate) fn end(&mut self, id: u64, progress: Progress) {
        if let Some(entry) = self.entry(id) {
            entry.progress = progress;
            entry.ended = Some(Instant::now());
        }
    }

    fn entry(&mut self, id: u64) -> Option<&mut Activity> {
        self.entries.iter_mut().find(|entry| entry.id == id)
    }

    /// The latest calls, newest first.
    pub(crate) fn entries(&self) -> impl Iterator<Item = &Activity> {
        self.entries.iter()
    }

    /// The chats agents work in now or did a moment before `now`, each
    /// with what to say there, in the words `tr` puts it in: "Claude Code
    /// is reading…".
    pub(crate) fn at_work(
        &self,
        now: Instant,
        tr: impl Fn(&'static str) -> &'static str,
    ) -> HashMap<ChatId, String> {
        let mut lines = HashMap::new();
        // Oldest first, so the newest call in a chat has the last word.
        for entry in self.entries.iter().rev() {
            let recent = entry
                .ended
                .is_none_or(|ended| now.saturating_duration_since(ended) < LINGER);
            if let (true, Some(chat)) = (recent, entry.doing.chat()) {
                lines.insert(
                    chat.clone(),
                    fill(tr(entry.doing.typing_line()), &[("agent", &entry.agent)]),
                );
            }
        }
        lines
    }

    /// Whether any call is under way.
    pub(crate) fn working(&self) -> bool {
        self.entries
            .iter()
            .any(|entry| entry.progress == Progress::Working)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_known_agents_by_their_product() {
        assert_eq!(agent_name("claude-code"), "Claude Code");
        assert_eq!(agent_name("codex-mcp-client"), "Codex");
        assert_eq!(agent_name("gemini-cli-mcp-client"), "Gemini");
        assert_eq!(agent_name("my_agent"), "My agent");
    }

    #[test]
    fn a_chat_says_an_agent_works_in_it_until_a_moment_after() {
        let mut journal = Journal::default();
        let chat = ChatId::new("1@s.whatsapp.net");
        let id = journal.begin(
            "Codex",
            Doing::Reading {
                chat: Some(chat.clone()),
                title: "Ana".into(),
            },
            0,
        );
        let now = Instant::now();
        assert_eq!(
            journal
                .at_work(now, |text| text)
                .get(&chat)
                .map(String::as_str),
            Some("Codex is reading…")
        );
        journal.end(id, Progress::Done(Summary::said("Read")));
        assert!(
            journal
                .at_work(Instant::now(), |text| text)
                .contains_key(&chat)
        );
        assert!(
            journal
                .at_work(Instant::now() + LINGER, |text| text)
                .is_empty()
        );
    }

    #[test]
    fn follows_a_call_from_start_to_end_and_keeps_only_the_latest() {
        let mut journal = Journal::default();
        let id = journal.begin(
            "codex",
            Doing::Reading {
                chat: None,
                title: "ana".into(),
            },
            0,
        );
        assert!(journal.working());
        let found = Doing::Reading {
            chat: Some(ChatId::new("1@s.whatsapp.net")),
            title: "Ana Souza".into(),
        };
        journal.clarify(id, found.clone());
        journal.end(id, Progress::Done(Summary::said("Read")));
        assert!(!journal.working());
        let entry = journal.entries().next().cloned();
        assert_eq!(entry.map(|entry| entry.doing), Some(found));

        for _ in 0..KEPT + 5 {
            journal.begin("codex", Doing::ListingChats { query: None }, 0);
        }
        assert_eq!(journal.entries().count(), KEPT);
    }
}
