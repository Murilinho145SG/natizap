//! A link's card: the page's picture beside its title, description and
//! site, opening the link on a click.

use std::sync::Arc;

use gpui::prelude::*;
use gpui::{App, Div, FontWeight, Image, ObjectFit, SharedString, div, img, px, rgb};

use crate::theme::Theme;

/// Side of the page's picture on the card.
const PICTURE: f32 = 72.0;

/// The card a link in a message shows: the page's picture, title and
/// description, and the site it is on.
#[derive(Debug, Clone)]
pub struct LinkCard {
    url: String,
    /// The site the page is on: "jardimurbano.com.br".
    site: Option<SharedString>,
    title: Option<SharedString>,
    description: Option<SharedString>,
    picture: Option<Arc<Image>>,
}

impl LinkCard {
    /// The card for the page at `url`; `None` without a link to open.
    #[must_use]
    pub fn new(
        url: Option<&str>,
        title: Option<&str>,
        description: Option<&str>,
        picture: Option<Arc<Image>>,
    ) -> Option<Self> {
        let url = url.filter(|url| !url.is_empty())?.to_owned();
        let text = |text: Option<&str>| {
            text.map(str::trim)
                .filter(|text| !text.is_empty())
                .map(|text| SharedString::from(text.to_owned()))
        };
        Some(Self {
            site: site(&url).map(Into::into),
            title: text(title),
            description: text(description),
            picture,
            url,
        })
    }

    /// Draws the card in the message or post `id`.
    #[must_use]
    pub fn draw(&self, id: &str, theme: Theme) -> impl IntoElement + use<> {
        let url = self.url.clone();
        div()
            .id(SharedString::from(format!("link-{id}")))
            .flex()
            .gap(px(10.0))
            .p(px(6.0))
            .mb(px(4.0))
            .max_w(px(340.0))
            .rounded(theme.corner(12.0))
            .bg(rgb(theme.deep))
            .cursor_pointer()
            .hover(|card| card.opacity(0.88))
            .on_click(move |_, _, cx: &mut App| cx.open_url(&url))
            .children(self.picture.clone().map(|picture| {
                img(picture)
                    .size(px(PICTURE))
                    .flex_none()
                    .rounded(theme.corner(8.0))
                    .object_fit(ObjectFit::Cover)
            }))
            .child(self.words(theme))
    }

    /// The page's title, description and site.
    fn words(&self, theme: Theme) -> Div {
        div()
            .flex_1()
            .min_w_0()
            .py(px(2.0))
            .pr(px(4.0))
            .flex()
            .flex_col()
            .gap(px(2.0))
            .children(self.title.clone().map(|title| {
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(13.5))
                    .line_clamp(2)
                    .child(title)
            }))
            .children(self.description.clone().map(|description| {
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .line_clamp(2)
                    .child(description)
            }))
            .children(self.site.clone().map(|site| {
                div()
                    .truncate()
                    .text_size(px(12.0))
                    .text_color(rgb(theme.muted))
                    .child(site)
            }))
    }
}

/// A page's card, for the gallery.
pub(crate) fn link_card_demo() -> Option<LinkCard> {
    LinkCard::new(
        Some("https://example.com/garden"),
        Some("A garden on a balcony"),
        Some("What grows in a pot, and how much sun it needs."),
        None,
    )
}

/// The site `url` is on, without its scheme, "www." or path.
fn site(url: &str) -> Option<String> {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split(':').next()?;
    let host = host.strip_prefix("www.").unwrap_or(host);
    (!host.is_empty()).then(|| host.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::site;

    #[test]
    fn names_the_site_a_link_is_on() {
        assert_eq!(
            site("https://www.JardimUrbano.com.br/horta?x=1").as_deref(),
            Some("jardimurbano.com.br")
        );
        assert_eq!(site("youtu.be/abc").as_deref(), Some("youtu.be"));
        assert_eq!(
            site("http://user@host.com:8080/").as_deref(),
            Some("host.com")
        );
        assert_eq!(site("https://"), None);
    }
}
