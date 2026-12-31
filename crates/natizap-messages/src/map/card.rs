//! A shared location inside a bubble: its map with a pin on the point,
//! and what the place is called.

use std::path::Path;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Div, FontWeight, Hsla, Image, ImageFormat, ObjectFit, SharedString, Window,
    div, img, px, rgb, svg,
};
use natizap_protocol::Place;
use natizap_ui::theme::Theme;
use natizap_ui::{Icon, PictureSize, Tr as _, pictures, skeleton};

use super::{MapPicture, MapRequest};

/// The card's width, as the phone draws a location.
pub(super) const WIDTH: u16 = 270;
/// The map's height on the card.
pub(super) const HEIGHT: u16 = 140;

/// `place` as a card; `id` must be unique among the bubbles on screen and
/// `maps` is the folder maps are kept in.
pub(crate) fn map_card(id: &str, place: &Place, maps: &Arc<Path>, theme: Theme) -> MapCard {
    MapCard {
        id: id.into(),
        place: place.clone(),
        maps: Arc::clone(maps),
        theme,
    }
}

/// A place's card, drawn where it can ask for its map.
#[derive(IntoElement)]
pub(crate) struct MapCard {
    id: SharedString,
    place: Place,
    maps: Arc<Path>,
    theme: Theme,
}

impl RenderOnce for MapCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            place,
            maps,
            theme,
        } = self;
        let request = MapRequest {
            folder: maps,
            latitude_e7: place.latitude_e7,
            longitude_e7: place.longitude_e7,
        };
        let map = window.use_asset::<MapPicture>(&request, cx).flatten();
        let picture = picture(&id, &place, map, theme);
        let url = format!(
            "https://www.openstreetmap.org/?mlat={lat:.6}&mlon={lon:.6}#map=17/{lat:.6}/{lon:.6}",
            lat = place.latitude(),
            lon = place.longitude()
        );
        let lines = names(&place, theme, cx);
        div()
            .id(SharedString::from(format!("{id}-place")))
            .w(px(f32::from(WIDTH)))
            .flex()
            .flex_col()
            .cursor_pointer()
            .on_click(move |_, _, cx| cx.open_url(&url))
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(f32::from(HEIGHT)))
                    .rounded(theme.corner(9.0))
                    .overflow_hidden()
                    .bg(rgb(theme.raised))
                    .child(picture)
                    // The pin's tip, nine tenths down its drawing, sits on
                    // the point.
                    .child(
                        div()
                            .absolute()
                            .left(px(f32::from(WIDTH) / 2.0 - PIN / 2.0))
                            .top(px(f32::from(HEIGHT) / 2.0 - PIN * 0.9))
                            .child(
                                svg()
                                    .path(Icon::Location.path())
                                    .size(px(PIN))
                                    .text_color(rgb(theme.accent)),
                            ),
                    )
                    // OpenStreetMap's licence asks for its name on the map.
                    .child(
                        div()
                            .absolute()
                            .right_0()
                            .bottom_0()
                            .px_1()
                            .rounded_tl(theme.corner(4.0))
                            .bg(Hsla::from(rgb(theme.panel)).opacity(0.75))
                            .text_size(px(9.5))
                            .text_color(rgb(theme.muted))
                            .child("© OpenStreetMap"),
                    ),
            )
            .child(lines)
    }
}

/// The pin's size.
const PIN: f32 = 30.0;

/// The map once drawn, the sender's own small map until then, or a
/// placeholder.
fn picture(id: &str, place: &Place, map: Option<Arc<Path>>, theme: Theme) -> AnyElement {
    match (map, &place.thumbnail) {
        (Some(path), _) => pictures(PictureSize::Inline)
            .size_full()
            .child(
                img(path.to_path_buf())
                    .size_full()
                    .object_fit(ObjectFit::Cover),
            )
            .into_any_element(),
        // The sender's phone drew a small map: shown while the sharp
        // one comes, or instead of it offline.
        (None, Some(jpeg)) => img(Arc::new(Image::from_bytes(ImageFormat::Jpeg, jpeg.clone())))
            .size_full()
            .object_fit(ObjectFit::Cover)
            .into_any_element(),
        (None, None) => skeleton(
            SharedString::from(format!("{id}-map-loading")),
            div().size_full(),
            theme,
        )
        .into_any_element(),
    }
}

/// What the place is called and where it is.
fn names(place: &Place, theme: Theme, cx: &App) -> Div {
    let title = place
        .name
        .clone()
        .or_else(|| place.live.then(|| cx.tr("Live location").to_owned()));
    div()
        .pt_1p5()
        .flex()
        .flex_col()
        .gap_0p5()
        .children(title.map(|title| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .font_weight(FontWeight::MEDIUM)
                .when(place.live, |line| {
                    line.child(
                        svg()
                            .path(Icon::Location.path())
                            .size(px(13.0))
                            .text_color(rgb(theme.accent)),
                    )
                })
                .child(div().truncate().child(title))
        }))
        .children(place.address.clone().map(|address| {
            div()
                .text_size(px(12.5))
                .text_color(rgb(theme.muted))
                .line_clamp(2)
                .child(address)
        }))
}
