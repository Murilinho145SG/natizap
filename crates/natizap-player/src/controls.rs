//! The player's controls: a surface of glass over the picture, there while
//! the pointer moves and gone while the video is watched.

use std::time::{Duration, Instant};

use gpui::prelude::*;
use gpui::{Context, Div, MouseButton, Pixels, Stateful, div, px, rgb, svg};
use natizap_playback::Status;
use natizap_ui::motion::fade_in;
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{Button, ButtonVariant, Icon, Slider, Tr as _};

use crate::view::PlayerView;

/// How long the controls stay after the pointer last moved.
const LINGER: Duration = Duration::from_millis(2200);
/// How long they take to fade.
const FADE: Duration = Duration::from_millis(250);

/// Narrower than this, as over an upright video, the controls take two
/// rows.
const ONE_ROW: Pixels = px(480.0);

/// How visible the controls are, `since` the user last did something.
pub(crate) fn opacity(since: Instant) -> f32 {
    let fading = since.elapsed().saturating_sub(LINGER);
    1.0 - (fading.as_secs_f32() / FADE.as_secs_f32()).min(1.0)
}

/// A drag along the video's length.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scrub {
    /// Where the pointer is, which the bar shows: the decoder gets there a
    /// moment later.
    pub(crate) to: Duration,
    /// When the decoder was last sent there.
    pub(crate) sought: Instant,
    /// The decoder has shown a picture since.
    pub(crate) arrived: bool,
    pub(crate) held: bool,
}

impl Scrub {
    /// How often a drag seeks at most.
    const EVERY: Duration = Duration::from_millis(120);
    /// How long the decoder is given to arrive: past the last picture there
    /// is none to wait for.
    const PATIENCE: Duration = Duration::from_secs(1);

    /// Whether the decoder is where it was last sent: sent on before, it
    /// would never get to show anything.
    pub(crate) fn caught_up(&self) -> bool {
        let since = self.sought.elapsed();
        since > Self::PATIENCE || (self.arrived && since > Self::EVERY)
    }

    pub(crate) fn over(&self) -> bool {
        !self.held && self.caught_up()
    }
}

impl PlayerView {
    /// The controls' surface: playing, the time, the length to drag along, and the
    /// volume.
    pub(crate) fn controls(
        &self,
        position: Duration,
        status: &Status,
        opacity: f32,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = *cx.theme();
        let total = status.duration.unwrap_or(Duration::ZERO);
        let fraction = if total.is_zero() {
            0.0
        } else {
            position.as_secs_f32() / total.as_secs_f32()
        };
        let playing = !self.paused && !status.ended;
        let scrub = cx.listener(move |this, at: &f32, _, cx| this.scrub(total.mul_f32(*at), cx));
        let let_go = cx.listener(|this, (): &(), _, cx| this.let_go(cx));
        let time = |time: Duration| {
            div()
                .flex_none()
                .min_w(px(36.0))
                .text_center()
                .text_size(px(12.5))
                .child(clock_label(time))
        };
        let play = Button::new("play-pause")
            .icon(if playing { Icon::Pause } else { Icon::Play })
            .variant(ButtonVariant::Ghost)
            .round()
            .tooltip(cx.tr(if playing {
                "Pause (Space)"
            } else {
                "Play (Space)"
            }))
            .on_click(cx.listener(|this, _, _, cx| this.toggle_pause(cx)));
        let length = div().flex_1().min_w_0().px_2().child(
            Slider::new("player-progress", fraction)
                .on_change(move |at, window, cx| scrub(&at, window, cx))
                .on_release(move |window, cx| let_go(&(), window, cx)),
        );
        let shown = time(position.min(total.max(position)));
        let whole = time(total).text_color(rgb(theme.muted));
        let volume = self.volume_controls(cx);
        let row = || div().w_full().flex().items_center().gap_2();
        let surface = if self.width.get() < ONE_ROW {
            div()
                .p(px(8.0))
                .pr(px(16.0))
                .rounded(theme.corner(18.0))
                .child(row().child(shown).child(length).child(whole))
                .child(row().child(play).child(div().flex_1()).child(volume))
        } else {
            row()
                .h(px(52.0))
                .pl(px(8.0))
                .pr(px(20.0))
                .rounded(theme.capsule())
                .child(play)
                .child(shown)
                .child(length)
                .child(whole)
                .child(volume)
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(16.0))
            .px_4()
            .flex()
            .justify_center()
            .opacity(opacity)
            .child(
                surface
                    .w_full()
                    .max_w(px(720.0))
                    .bg(theme.glass_fill())
                    .map(|surface| theme.glass(surface))
                    // A press here is not one on the picture, which pauses.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()),
            )
    }

    fn volume_controls(&self, cx: &mut Context<Self>) -> Div {
        let volume = self.volume.read(cx);
        let (icon, shown, silent) = (volume.icon(), volume.shown(), volume.is_silent());
        let set = cx.listener(|this, level: &f32, _, cx| {
            this.stirred = Instant::now();
            this.volume.update(cx, |volume, cx| volume.set(*level, cx));
        });
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap_1()
            .child(
                Button::new("player-mute")
                    .icon(icon)
                    .variant(ButtonVariant::Ghost)
                    .round()
                    .tooltip(cx.tr(if silent { "Unmute (M)" } else { "Mute (M)" }))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_mute(cx))),
            )
            .child(
                div().w(px(88.0)).child(
                    Slider::new("player-volume", shown)
                        .on_change(move |level, window, cx| set(&level, window, cx)),
                ),
            )
    }

    /// The button in the middle of a video that is not playing.
    pub(crate) fn big_play(cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = *cx.theme();
        let disc: Stateful<Div> = div()
            .id("player-big-play")
            .size(px(72.0))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(theme.glass_fill())
            .map(|disc| theme.glass(disc))
            .child(
                svg()
                    .path(Icon::Play.path())
                    .size(px(30.0))
                    .text_color(rgb(theme.text)),
            );
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(fade_in("player-big-play-in", disc))
    }
}

fn clock_label(time: Duration) -> String {
    let seconds = time.as_secs();
    if seconds >= 3600 {
        format!(
            "{}:{:02}:{:02}",
            seconds / 3600,
            seconds / 60 % 60,
            seconds % 60
        )
    } else {
        format!("{}:{:02}", seconds / 60, seconds % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_times_like_a_media_player() {
        assert_eq!(clock_label(Duration::from_secs(7)), "0:07");
        assert_eq!(clock_label(Duration::from_secs(125)), "2:05");
        assert_eq!(clock_label(Duration::from_secs(3725)), "1:02:05");
    }
}
