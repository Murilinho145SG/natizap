//! What the user lets agents do, kept in a small text file of `key=value`
//! lines so it reads back across versions.

use std::path::PathBuf;

/// What agents connected over MCP may do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// Agents may use natizap at all. Off until the user turns it on: it
    /// hands over their messages.
    pub agents: bool,
    /// Agents may send messages, not only read them.
    pub sending: bool,
    /// The folder whose files agents may send, if any: none until the
    /// user chooses one.
    pub files: Option<PathBuf>,
}

impl Default for Access {
    fn default() -> Self {
        Self {
            agents: false,
            sending: true,
            files: None,
        }
    }
}

impl Access {
    /// Reads the file's `text`. Unknown lines are skipped, and missing ones
    /// keep their default.
    pub(crate) fn parse(text: &str) -> Self {
        let mut access = Self::default();
        for (key, value) in text
            .lines()
            .filter_map(|line| line.split_once('='))
            .map(|(key, value)| (key.trim(), value.trim()))
        {
            let switch = match key {
                "agents" => &mut access.agents,
                "sending" => &mut access.sending,
                "files" => {
                    access.files = (!value.is_empty()).then(|| value.into());
                    continue;
                }
                _ => continue,
            };
            match value {
                "on" => *switch = true,
                "off" => *switch = false,
                _ => {}
            }
        }
        access
    }

    /// The file's text.
    pub(crate) fn format(&self) -> String {
        let on = |on: bool| if on { "on" } else { "off" };
        let files = self
            .files
            .as_ref()
            .map_or_default(|folder| format!("files={}\n", folder.display()));
        format!(
            "agents={}\nsending={}\n{files}",
            on(self.agents),
            on(self.sending)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_back_what_it_wrote_and_starts_closed() {
        let access = Access {
            agents: true,
            sending: false,
            files: Some("/home/ana/To send".into()),
        };
        assert_eq!(Access::parse(&access.format()), access);
        assert!(!Access::parse("").agents);
        assert_eq!(Access::parse("agents=on\nfiles=").files, None);
        assert!(!Access::parse("agents=maybe\nfuture=on").agents);
    }
}
