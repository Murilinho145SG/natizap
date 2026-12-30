//! Photos and videos phones send more than once: the usual copy first,
//! then the same one in high quality, or encoded another way, as a message
//! of its own that names the first.

use whatsapp_rust::prelude::{MessageExt as _, wa};

use crate::{Content, Media};

/// A photo or video sent again after its first copy, to be shown in its
/// place rather than beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaCopy {
    /// The id of the message that brought the first copy.
    pub original: String,
    /// Better than the first copy, which it takes the place of; otherwise
    /// the first one is the one to show.
    pub better: bool,
    /// What it would show on its own, should the first never have come.
    pub content: Content,
}

impl MediaCopy {
    /// Reads `message`, whose id is `id`, as another copy of a photo or
    /// video; `None` for every other message.
    #[must_use]
    pub fn of(message: &wa::Message, id: &str) -> Option<Self> {
        let (original, better) = pairing(message)?;
        let mut content = Content::read(message)?;
        content.media = content.media.map(|media| Media {
            copy_id: Some(id.to_owned()),
            ..media
        });
        Some(Self {
            original,
            better,
            content,
        })
    }
}

/// The message `message` is another copy of, and whether it is the better
/// one of the two.
pub(crate) fn pairing(message: &wa::Message) -> Option<(String, bool)> {
    use wa::message_association::AssociationType as Pairing;

    let inside = message.get_base_message();
    let association = [message, inside].into_iter().find_map(|layer| {
        layer
            .message_context_info
            .as_option()?
            .message_association
            .as_option()
    })?;
    let better = match association.association_type? {
        Pairing::HD_IMAGE_DUAL_UPLOAD | Pairing::HD_VIDEO_DUAL_UPLOAD => true,
        // The same in an encoding for newer phones, streamed or as large as
        // the camera left it, or the moving part of a photo: the first copy
        // is the one that plays everywhere.
        Pairing::HEVC_VIDEO_DUAL_UPLOAD
        | Pairing::AV1_VIDEO_DUAL_UPLOAD
        | Pairing::STREAMED_HD_VIDEO_DUAL_UPLOAD
        | Pairing::ORIGINAL_VIDEO_DUAL_UPLOAD
        | Pairing::ORIGINAL_IMAGE_DUAL_UPLOAD
        | Pairing::MOTION_PHOTO => false,
        _ => return None,
    };
    let original = association.parent_message_key.as_option()?.id.clone()?;
    Some((original, better))
}

#[cfg(test)]
mod tests {
    use wa::message_association::AssociationType;
    use whatsapp_rust::prelude::MessageField;

    use super::*;

    /// A photo that says it goes with the message `first`.
    fn photo(pairing: AssociationType) -> wa::Message {
        let mut body = wa::Message::default();
        let image = body.image_message.get_or_insert_default();
        image.direct_path = Some("/v/large".into());
        image.media_key = Some(vec![7; 32]);
        image.file_sha256 = Some(vec![1; 32]);
        image.file_enc_sha256 = Some(vec![2; 32]);
        let mut wrapped = wa::Message::default();
        wrapped
            .associated_child_message
            .get_or_insert_default()
            .message = MessageField::some(body);
        let association = wrapped
            .message_context_info
            .get_or_insert_default()
            .message_association
            .get_or_insert_default();
        association.association_type = Some(pairing);
        association.parent_message_key.get_or_insert_default().id = Some("first".into());
        wrapped
    }

    #[test]
    fn a_photo_sent_again_in_high_quality_is_no_message_of_its_own() {
        let hd = photo(AssociationType::HD_IMAGE_DUAL_UPLOAD);
        assert_eq!(Content::of(&hd), None);
        let copy = MediaCopy::of(&hd, "second");
        let media = copy.as_ref().and_then(|copy| copy.content.media.as_ref());
        assert_eq!(
            media.map(|media| (media.direct_path.as_str(), media.copy_id.as_deref())),
            Some(("/v/large", Some("second")))
        );
        assert_eq!(
            copy.map(|copy| (copy.original, copy.better)),
            Some(("first".to_owned(), true))
        );
    }

    #[test]
    fn the_same_in_another_encoding_is_not_better() {
        let other = MediaCopy::of(
            &photo(AssociationType::ORIGINAL_IMAGE_DUAL_UPLOAD),
            "second",
        );
        assert_eq!(other.map(|copy| copy.better), Some(false));
    }

    #[test]
    fn a_photo_of_an_album_is_a_message_like_any_other() {
        let album = photo(AssociationType::MEDIA_ALBUM);
        assert_eq!(MediaCopy::of(&album, "second"), None);
        assert!(Content::of(&album).is_some());
    }
}
