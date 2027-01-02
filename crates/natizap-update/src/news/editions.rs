//! The highlights written for each release, in English here and in
//! Portuguese in this crate's catalog. Preparing a release adds its edition
//! at the top, with a video of each highlight in `packaging/news/`, which
//! the release workflow publishes with it; a release of small fixes needs
//! none.

use semver::Version;

use super::{Edition, Highlight, NewsPlace};

/// Every version with highlights, the newest first.
pub(crate) static EDITIONS: [Edition; 2] = [
    Edition {
        version: Version::new(0, 16, 0),
        highlights: &[
            Highlight {
                title: "Write on your stickers",
                text: "Add words while you make a sticker: drag them into place, and pick their color and size.",
                video: "news-words.mp4",
                place: None,
            },
            Highlight {
                title: "Edit any sticker",
                text: "Open a sticker from a chat or from your own and make another one of it. Animated ones keep moving.",
                video: "news-edit.mp4",
                place: None,
            },
            Highlight {
                title: "Every pinned message",
                text: "A chat shows all its pinned messages, up to four. Click the bar to go from one to the next.",
                video: "news-pins.mp4",
                place: None,
            },
            Highlight {
                title: "Undo more than text",
                text: "With undo send on, stickers, GIFs and voice messages wait a moment too, and you can take them back.",
                video: "news-undo.mp4",
                place: Some(NewsPlace::Chats),
            },
        ],
    },
    Edition {
        version: Version::new(0, 15, 0),
        highlights: &[
            Highlight {
                title: "A look of your own",
                text: "Choose round, soft or square corners, and let natizap follow the system between a light and a dark theme.",
                video: "news-look.mp4",
                place: Some(NewsPlace::Appearance),
            },
            Highlight {
                title: "A new video player",
                text: "Turn the volume down with the slider, the mouse wheel or M. The controls leave while you watch.",
                video: "news-player.mp4",
                place: None,
            },
            Highlight {
                title: "Stickers from your photos",
                text: "Right-click a photo in a chat, cut it to a shape, add a sound if you like and send it.",
                video: "news-stickers.mp4",
                place: None,
            },
            Highlight {
                title: "Keep what was deleted",
                text: "natizap can keep messages deleted for everyone, and what edited ones said before. It is off until you turn it on.",
                video: "news-kept.mp4",
                place: Some(NewsPlace::Chats),
            },
            Highlight {
                title: "Every alert word in one place",
                text: "Messages that held one of your alert words are listed together. Click one to go to it.",
                video: "news-alerts.mp4",
                place: Some(NewsPlace::AlertWords),
            },
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::EDITIONS;

    #[test]
    fn editions_go_from_the_newest_and_none_is_empty() {
        assert!(EDITIONS.is_sorted_by(|newer, older| newer.version > older.version));
        assert!(
            EDITIONS
                .iter()
                .all(|edition| !edition.highlights.is_empty())
        );
    }

    #[test]
    fn the_newest_edition_has_a_video_of_each_highlight() {
        let videos = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packaging/news");
        for highlight in EDITIONS
            .iter()
            .take(1)
            .flat_map(|edition| edition.highlights)
        {
            let video = std::path::Path::new(videos).join(highlight.video);
            assert!(video.is_file(), "{}", highlight.video);
        }
    }

    #[test]
    fn every_highlight_is_written_in_portuguese() {
        let translated = |english: &str| crate::PT_BR.iter().any(|(text, _)| *text == english);
        for highlight in EDITIONS.iter().flat_map(|edition| edition.highlights) {
            assert!(translated(highlight.title), "{}", highlight.title);
            assert!(translated(highlight.text), "{}", highlight.text);
        }
    }
}
