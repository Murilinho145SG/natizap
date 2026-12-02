//! A location shared in a message, fixed or live.

use whatsapp_rust::prelude::wa;

/// A place someone shared: where it is and what it is called.
///
/// Coordinates are kept in ten-millionths of a degree (about a centimetre),
/// so a place compares exactly and stores as plain integers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Latitude, in ten-millionths of a degree.
    pub latitude_e7: i32,
    /// Longitude, in ten-millionths of a degree.
    pub longitude_e7: i32,
    /// The place's name, when a place was picked rather than a point.
    pub name: Option<String>,
    /// Its street address.
    pub address: Option<String>,
    /// A page about it, such as the place's listing.
    pub url: Option<String>,
    /// Shared live: it follows the sender while they share it.
    pub live: bool,
    /// How far off the point may be, in metres.
    pub accuracy: Option<u32>,
    /// A small JPEG of the map the sender's phone drew.
    pub thumbnail: Option<Vec<u8>>,
}

impl Place {
    /// Latitude in degrees.
    #[must_use]
    pub fn latitude(&self) -> f64 {
        f64::from(self.latitude_e7) / 1e7
    }

    /// Longitude in degrees.
    #[must_use]
    pub fn longitude(&self) -> f64 {
        f64::from(self.longitude_e7) / 1e7
    }

    /// The place in `message`, with the caption it came with.
    pub(crate) fn of(message: &wa::Message) -> Option<(Self, Option<String>)> {
        let filled =
            |field: &Option<String>| field.clone().filter(|value| !value.trim().is_empty());
        let thumbnail = |bytes: &Option<Vec<u8>>| bytes.clone().filter(|bytes| !bytes.is_empty());
        if let Some(fixed) = message.location_message.as_option() {
            let place = Self {
                latitude_e7: e7(fixed.degrees_latitude?, 90.0)?,
                longitude_e7: e7(fixed.degrees_longitude?, 180.0)?,
                name: filled(&fixed.name),
                address: filled(&fixed.address),
                url: filled(&fixed.url),
                live: fixed.is_live.unwrap_or(false),
                accuracy: fixed.accuracy_in_meters,
                thumbnail: thumbnail(&fixed.jpeg_thumbnail),
            };
            return Some((place, filled(&fixed.comment)));
        }
        let live = message.live_location_message.as_option()?;
        let place = Self {
            latitude_e7: e7(live.degrees_latitude?, 90.0)?,
            longitude_e7: e7(live.degrees_longitude?, 180.0)?,
            name: None,
            address: None,
            url: None,
            live: true,
            accuracy: live.accuracy_in_meters,
            thumbnail: thumbnail(&live.jpeg_thumbnail),
        };
        Some((place, filled(&live.caption)))
    }
}

/// `degrees` in ten-millionths, or `None` when it is no coordinate (out of
/// range or not a number).
fn e7(degrees: f64, limit: f64) -> Option<i32> {
    if !degrees.is_finite() || degrees.abs() > limit {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "checked within ±180°, which is ±1.8e9, inside i32"
    )]
    Some((degrees * 1e7).round() as i32)
}

#[cfg(test)]
mod tests {
    use whatsapp_rust::prelude::wa;

    use super::Place;

    #[test]
    fn reads_a_place_with_its_name_and_comment() {
        let mut location = wa::message::LocationMessage::default();
        location.degrees_latitude = Some(-23.561_414);
        location.degrees_longitude = Some(-46.655_881);
        location.name = Some("MASP".into());
        location.address = Some("Av. Paulista, 1578".into());
        location.comment = Some("here".into());
        let mut message = wa::Message::default();
        message.location_message = location.into();
        let Some((place, comment)) = Place::of(&message) else {
            panic!("a location must be read");
        };
        assert_eq!(place.latitude_e7, -235_614_140);
        assert_eq!(place.longitude_e7, -466_558_810);
        assert!((place.latitude() + 23.561_414).abs() < 1e-9);
        assert_eq!(place.name.as_deref(), Some("MASP"));
        assert!(!place.live);
        assert_eq!(comment.as_deref(), Some("here"));
    }

    #[test]
    fn reads_a_live_location_and_rejects_impossible_ones() {
        let mut live = wa::message::LiveLocationMessage::default();
        live.degrees_latitude = Some(51.5);
        live.degrees_longitude = Some(-0.12);
        live.caption = Some("on my way".into());
        let mut message = wa::Message::default();
        message.live_location_message = live.into();
        let Some((place, caption)) = Place::of(&message) else {
            panic!("a live location must be read");
        };
        assert!(place.live);
        assert_eq!(caption.as_deref(), Some("on my way"));

        let mut wrong = wa::message::LocationMessage::default();
        wrong.degrees_latitude = Some(91.0);
        wrong.degrees_longitude = Some(0.0);
        let mut message = wa::Message::default();
        message.location_message = wrong.into();
        assert_eq!(Place::of(&message), None);
    }
}
