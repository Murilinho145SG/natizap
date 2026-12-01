//! Communities: the ones the account belongs to and the groups in each,
//! the announcements group first, and joining one of those groups.

use gpui::{App, Task};

use crate::actions::jid;
use crate::{ActionError, ChatId, Protocol};

/// A community and its groups.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Community {
    /// The community's own address, its parent group.
    pub id: ChatId,
    /// Its name.
    pub name: String,
    /// Its groups, the announcements group first.
    pub groups: Vec<CommunityGroup>,
}

/// A group inside a community.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommunityGroup {
    /// The group's address.
    pub id: ChatId,
    /// Its name.
    pub name: String,
    /// Where only admins post to everyone in the community.
    pub announcements: bool,
    /// How many people are in it, when WhatsApp says.
    pub members: Option<u32>,
}

impl Protocol {
    /// The communities the account belongs to, by name, each with its
    /// groups.
    pub fn communities(&self, cx: &App) -> Task<Result<Vec<Community>, ActionError>> {
        self.connection.run(cx, |client| async move {
            let community = client.community();
            let overviews = community
                .list_participating()
                .await
                .map_err(|error| ActionError::Rejected(error.to_string()))?;
            let mut communities = Vec::with_capacity(overviews.len());
            for overview in overviews {
                let subgroups = match community.get_subgroups(&overview.id).await {
                    Ok(subgroups) => subgroups,
                    Err(error) => {
                        tracing::warn!(%error, "could not list a community's groups");
                        Vec::new()
                    }
                };
                let mut groups: Vec<CommunityGroup> = subgroups
                    .into_iter()
                    .filter(|group| !group.is_hidden_group)
                    .map(|group| CommunityGroup {
                        id: ChatId::new(&group.id.to_string()),
                        name: group.subject,
                        announcements: group.is_default_sub_group,
                        members: group.participant_count,
                    })
                    .collect();
                groups.sort_by_key(|group| (!group.announcements, group.name.to_lowercase()));
                communities.push(Community {
                    id: ChatId::new(&overview.id.to_string()),
                    name: overview.subject.unwrap_or_default(),
                    groups,
                });
            }
            communities.sort_by_key(|community| community.name.to_lowercase());
            Ok(communities)
        })
    }

    /// Joins `group`, one of `community`'s groups.
    pub fn join_community_group(
        &self,
        community: &ChatId,
        group: &ChatId,
        cx: &App,
    ) -> Task<Result<(), ActionError>> {
        let (community, group) = match (jid(community), jid(group)) {
            (Ok(community), Ok(group)) => (community, group),
            (Err(error), _) | (_, Err(error)) => return Task::ready(Err(error)),
        };
        self.connection.run(cx, move |client| async move {
            client
                .community()
                .join_subgroup(community, group)
                .await
                .map(|_| ())
                .map_err(|error| ActionError::Rejected(error.to_string()))
        })
    }
}
