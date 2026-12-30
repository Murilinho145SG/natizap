//! Messages on their way to other chats, and the caption the user may
//! change on the way.

use std::path::PathBuf;

use natizap_protocol::{ContentKind, Forward};

/// The user wants to forward messages: the app asks which chats to send
/// them to, then hands them to [`MessageLog::forward`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardRequested {
    /// The messages, in the order they go out.
    pub(super) messages: Vec<Forwarded>,
}

impl ForwardRequested {
    /// Forwarding `message`, which is not in a chat.
    #[must_use]
    pub fn of(message: Forward) -> Self {
        Self {
            messages: vec![Forwarded {
                forward: message,
                file: None,
            }],
        }
    }

    /// The caption of the one photo, video or document forwarded, empty
    /// when it has none, so the user may change it on the way; `None`
    /// when there is no single captioned file to forward.
    #[must_use]
    pub fn caption(&self) -> Option<&str> {
        let [only] = self.messages.as_slice() else {
            return None;
        };
        let captioned = matches!(
            only.forward.kind,
            ContentKind::Photo | ContentKind::Video | ContentKind::Document
        );
        (captioned && only.forward.media.is_some())
            .then(|| only.forward.text.as_deref().unwrap_or_default())
    }

    /// The same forward with `caption` in place of the one it had, when
    /// it has one to change; an empty caption takes it away.
    #[must_use]
    pub fn with_caption(mut self, caption: &str) -> Self {
        if self.caption().is_some()
            && let [only] = self.messages.as_mut_slice()
        {
            let caption = caption.trim();
            only.forward.text = (!caption.is_empty()).then(|| caption.to_owned());
        }
        self
    }
}

/// One message to forward.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Forwarded {
    /// What to send again.
    pub(crate) forward: Forward,
    /// The file on disk, so forwarded copies show it at once.
    pub(crate) file: Option<PathBuf>,
}

#[cfg(test)]
mod tests {
    use natizap_protocol::{ContentKind, Forward, Media};

    use super::{ForwardRequested, Forwarded};

    fn forwarding(kinds: &[(ContentKind, Option<&str>)]) -> ForwardRequested {
        ForwardRequested {
            messages: kinds
                .iter()
                .map(|(kind, text)| Forwarded {
                    forward: Forward {
                        kind: *kind,
                        text: text.map(str::to_owned),
                        media: (*kind != ContentKind::Text).then(Media::default),
                        sound: None,
                    },
                    file: None,
                })
                .collect(),
        }
    }

    fn text(request: &ForwardRequested) -> Option<&str> {
        request.messages.first()?.forward.text.as_deref()
    }

    #[test]
    fn one_photo_s_caption_is_changed_added_or_taken_away() {
        let photo = forwarding(&[(ContentKind::Photo, Some("beach"))]);
        assert_eq!(photo.caption(), Some("beach"));
        assert_eq!(
            text(&photo.clone().with_caption(" sunset ")),
            Some("sunset")
        );
        assert_eq!(text(&photo.with_caption("  ")), None);

        let bare = forwarding(&[(ContentKind::Video, None)]);
        assert_eq!(bare.caption(), Some(""));
        assert_eq!(text(&bare.with_caption("look")), Some("look"));
    }

    #[test]
    fn text_voice_notes_and_several_messages_keep_what_they_say() {
        for request in [
            forwarding(&[(ContentKind::Text, Some("hi"))]),
            forwarding(&[(ContentKind::VoiceMessage, None)]),
            forwarding(&[(ContentKind::Photo, Some("a")), (ContentKind::Photo, None)]),
        ] {
            assert_eq!(request.caption(), None);
            assert_eq!(request.clone().with_caption("changed"), request);
        }
    }
}
