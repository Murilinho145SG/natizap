//! The dialog showing what a new version brought, a highlight at a time.

use std::path::{Path, PathBuf};

use gpui::prelude::*;
use gpui::{
    Context, Corners, Div, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent, ObjectFit,
    SharedString, Task, Window, actions, div, img, px, rgb, svg,
};
use natizap_playback::{Retired, VideoLoop, save_poster};
use natizap_ui::theme::{ActiveTheme as _, DISPLAY_FONT, Theme};
use natizap_ui::{
    Button, ButtonVariant, Hotkey, Icon, PictureSize, Shortcut, Tr as _, dialog, fill, pictures,
};
use semver::Version;

use super::{News, Shown, remove_videos};
use crate::UpdateError;
use crate::release::Release;

/// How wide the dialog is where the window has the room.
const WIDTH: f32 = 640.0;
const PADDING: f32 = 20.0;
/// What the dialog always leaves of the window around it.
const MARGIN: f32 = 16.0;
/// Videos are recorded 16 by 10.
const VIDEO_ASPECT: f32 = 1.6;
/// What the dialog is tall without its video.
const WITHOUT_VIDEO: f32 = 250.0;
/// The room the title and the sentence take, so the buttons stay put from
/// one highlight to the next.
const WORDS_HEIGHT: f32 = 84.0;

actions!(
    natizap,
    [
        /// Shows what the last update brought.
        ShowNews
    ]
);

/// The shortcut that shows the news again.
#[must_use]
pub fn hotkeys() -> Vec<Hotkey> {
    vec![Hotkey::new(
        Shortcut::new("secondary-alt-n"),
        "What's new",
        ShowNews,
    )]
}

/// Somewhere in natizap a highlight can lead to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsPlace {
    /// The Appearance page of the settings.
    Appearance,
    /// The Chats page of the settings.
    Chats,
    /// The list of messages that held an alert word.
    AlertWords,
}

/// The user asked to go where a highlight is; the dialog closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewsPlaceWanted(pub NewsPlace);

/// The user closed the dialog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewsClosed;

/// A highlight's video, once here.
#[derive(Debug, Clone)]
struct Fetched {
    video: PathBuf,
    /// Its first picture, shown in its place when motion is turned down.
    still: PathBuf,
}

/// What is new, over the window, a highlight at a time.
pub struct WhatsNew {
    shown: Vec<Shown>,
    /// Each highlight's video, by its place in `shown`: the text shows
    /// without them while they come, and if they never do.
    fetched: Vec<Option<Fetched>>,
    at: usize,
    running: Version,
    notes: String,
    /// The pictures videos are done with.
    retired: Retired,
    focus: FocusHandle,
    _fetching: Task<()>,
}

impl std::fmt::Debug for WhatsNew {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WhatsNew")
            .field("at", &self.at)
            .finish_non_exhaustive()
    }
}

impl EventEmitter<NewsPlaceWanted> for WhatsNew {}
impl EventEmitter<NewsClosed> for WhatsNew {}

impl WhatsNew {
    /// Shows `news` not shown yet, which from now on was, or the last
    /// again, taking the keyboard; `None` when no version so far had any.
    pub fn open(
        news: &Entity<News>,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Option<Entity<Self>> {
        let shown = news.read(cx).to_show();
        if shown.is_empty() {
            return None;
        }
        let (running, notes, videos) = {
            let news = news.read(cx);
            (
                news.running().clone(),
                news.notes(),
                news.videos().to_owned(),
            )
        };
        news.update(cx, News::shown);
        Some(cx.new(|cx| {
            // A folder of its own: the one before may still be going.
            let dir = videos.join(cx.entity_id().to_string());
            let left = dir.clone();
            cx.on_release(move |_, cx| remove_videos(left, cx)).detach();
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Self {
                fetched: vec![None; shown.len()],
                _fetching: Self::fetch(shown.clone(), dir, cx),
                shown,
                at: 0,
                running,
                notes,
                retired: Retired::default(),
                focus,
            }
        }))
    }

    /// Downloads each highlight's video into `dir`, in the order shown.
    fn fetch(shown: Vec<Shown>, dir: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let mut release: Option<Release> = None;
            for (index, (version, highlight)) in shown.into_iter().enumerate() {
                let (dir, known) = (dir.clone(), release.take());
                let fetched = cx
                    .background_spawn(async move {
                        let release = match known.filter(|known| known.version == *version) {
                            Some(release) => release,
                            None => Release::of(version)?,
                        };
                        let video = download(&release, highlight.video, &dir)?;
                        Ok::<_, UpdateError>((release, video))
                    })
                    .await;
                match fetched {
                    Ok((from, fetched)) => {
                        release = Some(from);
                        let kept = this.update(cx, |this, cx| {
                            this.fetched[index] = Some(fetched);
                            cx.notify();
                        });
                        if kept.is_err() {
                            return;
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, video = highlight.video, "a highlight shows without its video");
                    }
                }
            }
        })
    }

    /// Turns to the highlight `by` places on, stopping at the ends.
    fn turn(&mut self, by: isize, cx: &mut Context<Self>) {
        self.at = self
            .at
            .saturating_add_signed(by)
            .min(self.shown.len().saturating_sub(1));
        cx.notify();
    }

    fn key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "right" => self.turn(1, cx),
            "left" => self.turn(-1, cx),
            "escape" => cx.emit(NewsClosed),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The highlight in use, or, until its video is here, natizap's mark.
    /// `width` wide.
    fn stage(&self, width: f32, theme: Theme, cx: &Context<Self>) -> Div {
        let corner = theme.corner(14.0);
        let frame = div()
            .w(px(width))
            .h(px(width / VIDEO_ASPECT))
            .mx_auto()
            .rounded(corner)
            .bg(rgb(theme.deep))
            .overflow_hidden()
            .map(|frame| theme.glass_low(frame));
        let Some(fetched) = self.fetched.get(self.at).and_then(Option::as_ref) else {
            return frame.flex().items_center().justify_center().child(
                svg()
                    .path(Icon::Logo.path())
                    .size(px(56.0))
                    .text_color(rgb(theme.line)),
            );
        };
        // Inside the rim, whose corners it follows.
        let inner = (corner - px(1.0)).max(px(0.0));
        if cx.reduce_motion() {
            return frame.child(
                pictures(PictureSize::Full).size_full().child(
                    img(fetched.still.clone())
                        .size_full()
                        .rounded(inner)
                        .object_fit(ObjectFit::Cover),
                ),
            );
        }
        frame.child(
            VideoLoop::new(
                ("highlight", self.at),
                fetched.video.clone(),
                self.retired.clone(),
            )
            .rounded(Corners::all(inner)),
        )
    }

    /// Where the dialog is among the highlights, each a dot to click.
    fn dots(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .children((0..self.shown.len()).map(|index| {
                let on = index == self.at;
                div()
                    .id(("highlight-dot", index))
                    .p_1()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.at = index;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .h(px(6.0))
                            .w(px(if on { 18.0 } else { 6.0 }))
                            .rounded_full()
                            .bg(rgb(if on { theme.accent } else { theme.line })),
                    )
            }))
    }

    /// The position, the way to the feature, and the way on.
    fn foot(
        &self,
        place: Option<NewsPlace>,
        theme: Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let last = self.at + 1 == self.shown.len();
        div()
            .flex()
            .items_center()
            .gap_2()
            .when(self.shown.len() > 1, |foot| {
                foot.child(self.dots(theme, cx))
            })
            .child(div().flex_1())
            .children(place.map(|place| {
                Button::new("highlight-place")
                    .label(cx.tr("Show me"))
                    .variant(ButtonVariant::Ghost)
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(NewsPlaceWanted(place))))
            }))
            .when(self.at > 0, |foot| {
                foot.child(
                    Button::new("highlight-back")
                        .label(cx.tr("Back"))
                        .variant(ButtonVariant::Secondary)
                        .on_click(cx.listener(|this, _, _, cx| this.turn(-1, cx))),
                )
            })
            .child(
                Button::new("highlight-next")
                    .label(cx.tr(if last { "Done" } else { "Next" }))
                    .variant(ButtonVariant::Primary)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if last {
                            cx.emit(NewsClosed);
                        } else {
                            this.turn(1, cx);
                        }
                    })),
            )
    }

    /// The version, the way to all it changed, and the way out.
    fn head(&self, theme: Theme, cx: &mut Context<Self>) -> Div {
        let title = fill(
            cx.tr("What's new in natizap {version}"),
            &[("version", &self.running.to_string())],
        );
        let notes = self.notes.clone();
        div()
            .flex()
            .items_center()
            .gap_1()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgb(theme.muted))
                    .child(SharedString::from(title)),
            )
            .child(
                Button::new("release-notes")
                    .label(cx.tr("Release notes"))
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, cx| cx.open_url(&notes)),
            )
            .child(
                Button::new("close-news")
                    .icon(Icon::Close)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr("Close"))
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(NewsClosed))),
            )
    }
}

/// `release`'s file `name` in `dir`, checked, with its first picture.
fn download(release: &Release, name: &str, dir: &Path) -> Result<Fetched, UpdateError> {
    let asset = release
        .asset(name)
        .ok_or_else(|| UpdateError::Missing(name.to_owned()))?;
    std::fs::create_dir_all(dir)?;
    let video = dir.join(name);
    release.download(asset, &video)?;
    let still = video.with_extension("jpg");
    save_poster(&video, &still)?;
    Ok(Fetched { video, still })
}

impl Render for WhatsNew {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        self.retired.free(window);
        let Some((_, highlight)) = self.shown.get(self.at) else {
            return div().into_any_element();
        };
        let room = window.viewport_size();
        let width = WIDTH.min(f32::from(room.width) - 2.0 * MARGIN);
        // In a low window the video gives way, not the text under it.
        let video = ((f32::from(room.height) - 2.0 * MARGIN - WITHOUT_VIDEO) * VIDEO_ASPECT)
            .clamp(0.0, width - 2.0 * PADDING);
        let words = div()
            .h(px(WORDS_HEIGHT))
            .flex()
            .flex_col()
            .gap_1p5()
            .child(
                div()
                    .font_family(DISPLAY_FONT)
                    .font_weight(FontWeight::BOLD)
                    .text_size(px(20.0))
                    .child(cx.tr(highlight.title)),
            )
            .child(
                div()
                    .text_size(px(14.0))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(highlight.text)),
            );
        let card = theme
            .glass(div())
            .id("whats-new")
            .occlude()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::key))
            .w(px(width))
            .p(px(PADDING))
            .flex()
            .flex_col()
            .gap_4()
            .rounded(theme.corner(26.0))
            .bg(rgb(theme.panel))
            .child(self.head(theme, cx))
            .child(self.stage(video, theme, cx))
            .child(words)
            .child(self.foot(highlight.place, theme, cx));
        let news = cx.weak_entity();
        dialog(
            window,
            card,
            move |_, cx| {
                let _ = news.update(cx, |_, cx| cx.emit(NewsClosed));
            },
            theme,
        )
        .into_any_element()
    }
}
