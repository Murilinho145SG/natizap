use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{
    ClickEvent, Context, Corners, Div, Entity, EventEmitter, FocusHandle, Focusable, KeyDownEvent,
    ObjectFit, Pixels, RenderImage, ScrollDelta, ScrollEvent, Window, canvas, div, px, rgb, svg,
};
use image::{Frame, RgbaImage};
use natizap_playback::Playback;
use natizap_ui::theme::{ActiveTheme as _, Theme};
use natizap_ui::{Icon, Tr as _, fill};

use crate::controls::{self, Scrub};
use crate::volume::Volume;

/// How far a touchpad scrolls for one step of the volume.
const SCROLL_STEP: f32 = 24.0;

/// Plays a video, with its own decoder and sound output: nothing outside
/// natizap is opened. It fills the element it is placed in; whoever shows
/// it owns closing it and moving on, so it answers only Space, the up and
/// down arrows and M.
pub struct PlayerView {
    playback: Playback,
    picture: Option<Arc<RenderImage>>,
    /// Pictures replaced since the last frame, to free from the GPU atlas.
    retired: Vec<Arc<RenderImage>>,
    pub(crate) paused: bool,
    /// The drag along the video, until the decoder catches up with it.
    scrub: Option<Scrub>,
    pub(crate) volume: Entity<Volume>,
    /// When the user last moved or pressed something: the controls stay a
    /// moment after it.
    pub(crate) stirred: Instant,
    /// How wide it was last drawn, for the controls to fit.
    pub(crate) width: Rc<Cell<Pixels>>,
    focus: FocusHandle,
    /// Whether it took the keyboard. It does as it is first drawn: until
    /// then, what shows it finds the keyboard outside and takes it back.
    focused: bool,
}

/// The user paused, resumed or moved the video, for whoever keeps time
/// with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Steered {
    /// Where it is now.
    pub position: Duration,
    /// Whether it is paused.
    pub paused: bool,
}

impl EventEmitter<Steered> for PlayerView {}

impl std::fmt::Debug for PlayerView {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlayerView").finish_non_exhaustive()
    }
}

impl Focusable for PlayerView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl PlayerView {
    /// Starts playing `path` as loud as `volume` says; once drawn it takes
    /// the keyboard, so Space pauses it. Playback stops when the view is dropped.
    pub fn new(path: &Path, volume: Entity<Volume>, cx: &mut Context<Self>) -> Self {
        let playback = Playback::start(path);
        playback.set_volume(volume.read(cx).gain());
        cx.observe(&volume, |player, volume, cx| {
            player.playback.set_volume(volume.read(cx).gain());
            cx.notify();
        })
        .detach();
        Self {
            playback,
            picture: None,
            retired: Vec::new(),
            paused: false,
            scrub: None,
            volume,
            stirred: Instant::now(),
            width: Rc::new(Cell::new(Pixels::MAX)),
            focus: cx.focus_handle(),
            focused: false,
        }
    }

    pub(crate) fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        self.stirred = Instant::now();
        let mut position = self.playback.position();
        if self.playback.status().ended {
            position = Duration::ZERO;
            self.playback.seek(position);
            self.paused = false;
        } else {
            self.paused = !self.paused;
        }
        self.playback.set_paused(self.paused);
        self.steered(position, cx);
    }

    /// Follows a drag along the video to `to`.
    pub(crate) fn scrub(&mut self, to: Duration, cx: &mut Context<Self>) {
        self.stirred = Instant::now();
        self.scrub = Some(match self.scrub {
            Some(scrub) if !scrub.caught_up() => Scrub {
                to,
                held: true,
                ..scrub
            },
            _ => self.seek(to, true),
        });
        self.steered(to, cx);
    }

    /// The drag ended where it last was.
    pub(crate) fn let_go(&mut self, cx: &mut Context<Self>) {
        if let Some(Scrub { to, .. }) = self.scrub {
            self.scrub = Some(self.seek(to, false));
            self.steered(to, cx);
        }
    }

    fn seek(&self, to: Duration, held: bool) -> Scrub {
        self.playback.seek(to);
        Scrub {
            to,
            sought: Instant::now(),
            arrived: false,
            held,
        }
    }

    fn steered(&mut self, position: Duration, cx: &mut Context<Self>) {
        cx.emit(Steered {
            position,
            paused: self.paused,
        });
        cx.notify();
    }

    pub(crate) fn toggle_mute(&mut self, cx: &mut Context<Self>) {
        self.stirred = Instant::now();
        self.volume.update(cx, Volume::toggle_mute);
    }

    fn step_volume(&mut self, steps: f32, cx: &mut Context<Self>) {
        self.stirred = Instant::now();
        self.volume.update(cx, |volume, cx| volume.step(steps, cx));
    }

    /// Takes the newest picture whose time has come.
    fn advance(&mut self) {
        let Some(picture) = self.playback.due_picture() else {
            return;
        };
        if let Some(scrub) = &mut self.scrub {
            scrub.arrived = true;
        }
        let Some(buffer) = RgbaImage::from_raw(picture.width, picture.height, picture.bgra) else {
            return;
        };
        let image = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));
        if let Some(old) = self.picture.replace(image) {
            self.retired.push(old);
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if event.keystroke.modifiers.modified() {
            return;
        }
        match event.keystroke.key.as_str() {
            "space" => self.toggle_pause(cx),
            "up" => self.step_volume(1.0, cx),
            "down" => self.step_volume(-1.0, cx),
            "m" => self.toggle_mute(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn on_wheel(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) {
        let steps = match event.delta {
            ScrollDelta::Lines(lines) => lines.y.signum(),
            ScrollDelta::Pixels(pixels) => pixels.y / px(SCROLL_STEP),
        };
        if steps != 0.0 {
            self.step_volume(steps, cx);
        }
        cx.stop_propagation();
    }
}

impl Render for PlayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        if !self.focused {
            self.focused = true;
            window.focus(&self.focus, cx);
        }
        self.advance();
        for image in self.retired.drain(..) {
            if let Err(error) = window.drop_image(image) {
                tracing::debug!(%error, "could not free a video frame");
            }
        }
        self.scrub = self.scrub.filter(|scrub| !scrub.over());
        let status = self.playback.status();
        let position = self
            .scrub
            .map_or_else(|| self.playback.position(), |scrub| scrub.to);
        let failed = status.error.is_some();
        let stopped = self.paused || status.ended;
        // A drag over a paused video shows where it goes.
        if !failed && (!stopped || self.scrub.is_some()) {
            window.request_animation_frame();
        }
        let opacity = if stopped || self.scrub.is_some() || !status.has_video {
            1.0
        } else {
            controls::opacity(self.stirred)
        };

        let stage = match (&status.error, &self.picture, status.has_video) {
            (Some(error), ..) => notice(
                fill(
                    cx.tr("Could not play this file: {error}"),
                    &[("error", error.as_str())],
                ),
                theme,
            ),
            (None, Some(picture), true) => frame(picture.clone(), theme.corner(12.0)),
            (None, None, true) => notice(cx.tr("Loading…").to_owned(), theme),
            (None, _, false) => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(Icon::Waveform.path())
                        .size(px(96.0))
                        .text_color(rgb(theme.line)),
                ),
        };

        let width = Rc::clone(&self.width);
        div()
            .id("player")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, event, _, cx| this.on_key(event, cx)))
            .on_mouse_move(cx.listener(|this, _, _, cx| {
                this.stirred = Instant::now();
                cx.notify();
            }))
            .on_scroll(cx.listener(|this, event, _, cx| this.on_wheel(event, cx)))
            // Space clicks what has the keyboard too, and is heard above.
            .on_click(cx.listener(|this, click: &ClickEvent, _, cx| {
                if matches!(click, ClickEvent::Mouse(_)) {
                    this.toggle_pause(cx);
                }
            }))
            .relative()
            .size_full()
            .text_color(rgb(theme.text))
            .child(
                canvas(
                    move |bounds, _, _| width.set(bounds.size.width),
                    |_, (), _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(stage)
            .when(
                stopped && !failed && status.has_video && self.scrub.is_none(),
                |player| player.child(Self::big_play(cx)),
            )
            .when(!failed && opacity > 0.0, |player| {
                player.child(self.controls(position, &status, opacity, cx))
            })
    }
}

fn notice(message: String, theme: Theme) -> Div {
    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgb(theme.muted))
        .child(message)
}

/// The video's picture, as large as the stage allows with its shape kept
/// and its corners rounded by `corner`.
///
/// Painted by hand: an image element sized to the stage in relative units
/// is laid out by the picture's own shape, so an upright video grew far
/// taller than the stage and showed cropped, as if zoomed in.
fn frame(picture: Arc<RenderImage>, corner: Pixels) -> Div {
    div().absolute().inset_0().child(
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let fitted = ObjectFit::Contain.get_bounds(bounds, picture.size(0));
                if let Err(error) = window.paint_image(
                    fitted,
                    fitted,
                    Corners::all(corner),
                    Arc::clone(&picture),
                    0,
                    false,
                ) {
                    tracing::debug!(%error, "could not draw a video frame");
                }
            },
        )
        .size_full(),
    )
}
