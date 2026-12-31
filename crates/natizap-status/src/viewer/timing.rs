//! How long the post on screen has shown, and what holds it: the bar at the
//! top fills by it.

use std::time::{Duration, Instant};

use gpui::Context;
use natizap_protocol::ContentKind;

use super::StatusViewer;
use crate::post::Post;

/// How long a text or photo shows.
const STILL: Duration = Duration::from_secs(5);
/// How long a video shows when it does not say.
const VIDEO: Duration = Duration::from_secs(15);

impl StatusViewer {
    /// The user paused, resumed or moved the video on screen, now at
    /// `position`: its bar at the top follows.
    pub fn follow_player(&mut self, position: Duration, paused: bool, cx: &mut Context<Self>) {
        if !paused {
            if self.paused.take().is_some() {
                self.hold(false);
            }
        } else if self.paused.is_none() {
            self.hold(true);
            self.paused = Some(Instant::now());
        }
        let at = self.held.unwrap_or_else(Instant::now);
        self.started = at.checked_sub(position).unwrap_or(at);
        cx.notify();
    }

    pub(super) fn hold(&mut self, held: bool) {
        match (held, self.held) {
            (true, None) => self.held = Some(Instant::now()),
            (false, Some(since)) if self.paused.is_none() => {
                self.started += since.elapsed();
                self.held = None;
            }
            _ => {}
        }
    }

    /// How long the post on screen shows.
    fn length(post: &Post) -> Duration {
        match post.kind {
            ContentKind::Video => post
                .media
                .as_ref()
                .and_then(|media| media.seconds)
                .map_or(VIDEO, |seconds| Duration::from_secs(seconds.into())),
            _ => STILL,
        }
    }

    /// Whether `post` is a video its player is playing.
    pub(super) fn plays(&self, post: &Post) -> bool {
        self.player.as_ref().is_some_and(|(id, _)| *id == post.id)
    }

    /// The share of the post on screen already shown, 0 to 1.
    pub(super) fn progress(&self, post: &Post) -> f32 {
        if post.kind == ContentKind::Video && !self.plays(post) {
            return 0.0;
        }
        let shown = match self.held {
            Some(since) => since.duration_since(self.started),
            None => self.started.elapsed(),
        };
        (shown.as_secs_f32() / Self::length(post).as_secs_f32()).clamp(0.0, 1.0)
    }
}
