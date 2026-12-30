//! A link's preview, as the sender's phone made it, ready to draw.

use natizap_protocol::{ContentKind, LinkPreview};
use natizap_ui::LinkCard;

use crate::preview::preview;

/// The card for `link`, when it has a page to open.
pub(super) fn card(link: &LinkPreview) -> Option<LinkCard> {
    LinkCard::new(
        link.url.as_deref(),
        link.title.as_deref(),
        link.description.as_deref(),
        link.thumbnail
            .clone()
            .filter(|bytes| !bytes.is_empty())
            .map(|bytes| preview(ContentKind::Photo, bytes)),
    )
}
