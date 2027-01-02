//! A sticker's sound, heard while it is made or before it is sent.

use std::time::Duration;

use gpui::{Context, Task};
use natizap_playback::{Clip, SOUND_RATE};

/// A sound being heard. It stops when dropped.
#[derive(Debug)]
pub(crate) struct Playing {
    _heard: Task<()>,
}

impl Playing {
    /// Plays mono `samples`, [`SOUND_RATE`] a second, as soon as they are
    /// read. Once they end, or if nothing can be heard, `slot`, where the
    /// view keeps this, is emptied.
    pub(crate) fn start<V: 'static>(
        samples: Task<Option<Vec<f32>>>,
        slot: impl Fn(&mut V) -> &mut Option<Self> + 'static,
        cx: &mut Context<V>,
    ) -> Self {
        let heard = cx.spawn(async move |this, cx| {
            if let Some(samples) = samples.await {
                match Clip::play(&samples, SOUND_RATE) {
                    Ok(clip) => {
                        // The sound card is still emptying its last buffer.
                        let ends = clip.length() + Duration::from_millis(150);
                        cx.background_executor().timer(ends).await;
                    }
                    Err(error) => tracing::warn!(%error, "could not play a sticker's sound"),
                }
            }
            let _ = this.update(cx, |view, cx| {
                *slot(view) = None;
                cx.notify();
            });
        });
        Self { _heard: heard }
    }
}
