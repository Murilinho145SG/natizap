//! A GIF playing where it shows, silent and looping, as on the phone. It
//! plays only while drawn: the moment it scrolls away its player is
//! dropped with the element's state, and its decoder thread with it.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::prelude::*;
use gpui::{
    App, Context, Corners, ElementId, ObjectFit, Pixels, RenderImage, Task, Window, canvas, div,
};
use image::{Frame, RgbaImage};
use natizap_playback::Playback;

/// How often a playing GIF looks for its next picture: GIFs rarely run
/// faster than this, and drawing more often would redraw the chat for
/// nothing.
const TICK: Duration = Duration::from_millis(40);

/// Pictures GIFs no longer show, waiting for a window to free them: GPUI
/// keeps a picture on the graphics card until it is dropped from the
/// window that drew it, and a GIF that scrolled away has no window left.
#[derive(Debug, Clone, Default)]
pub(crate) struct Retired(Rc<RefCell<Vec<Arc<RenderImage>>>>);

impl Retired {
    /// Keeps `picture`, no longer shown, until a window frees it.
    pub(crate) fn keep(&self, picture: Arc<RenderImage>) {
        self.0.borrow_mut().push(picture);
    }

    /// Frees every picture waiting, from `window`.
    pub(crate) fn free(&self, window: &mut Window) {
        for picture in self.0.borrow_mut().drain(..) {
            if let Err(error) = window.drop_image(picture) {
                tracing::debug!(%error, "could not free a GIF's picture");
            }
        }
    }
}

/// A downloaded GIF, played where it is drawn.
#[derive(IntoElement)]
pub(crate) struct InlineGif {
    id: ElementId,
    file: PathBuf,
    retired: Retired,
    corner: Pixels,
}

impl InlineGif {
    /// The GIF in `file`, playing while drawn; `id` tells it apart from
    /// the others drawn in the same place.
    pub(crate) fn new(id: impl Into<ElementId>, file: PathBuf, retired: Retired) -> Self {
        Self {
            id: id.into(),
            file,
            retired,
            corner: Pixels::ZERO,
        }
    }

    /// Rounds the GIF's corners by `corner`.
    pub(crate) fn rounded(mut self, corner: Pixels) -> Self {
        self.corner = corner;
        self
    }
}

impl RenderOnce for InlineGif {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (file, retired) = (self.file, self.retired);
        retired.free(window);
        let player = window.use_keyed_state(self.id, cx, move |_, cx| {
            GifLoop::new(Playback::start_silent(&file), retired, cx)
        });
        let picture = player.read(cx).picture.clone();
        let corner = self.corner;
        div().size_full().children(picture.map(|picture| {
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let covered = ObjectFit::Cover.get_bounds(bounds, picture.size(0));
                    if let Err(error) = window.paint_image(
                        bounds,
                        covered,
                        Corners::all(corner),
                        Arc::clone(&picture),
                        0,
                        false,
                    ) {
                        tracing::debug!(%error, "could not draw a GIF");
                    }
                },
            )
            .size_full()
        }))
    }
}

/// A GIF's player and the picture it shows.
struct GifLoop {
    playback: Playback,
    picture: Option<Arc<RenderImage>>,
    retired: Retired,
    _ticking: Task<()>,
}

impl GifLoop {
    fn new(playback: Playback, retired: Retired, cx: &mut Context<Self>) -> Self {
        let ticking = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(TICK).await;
                if this.update(cx, Self::advance).is_err() {
                    break;
                }
            }
        });
        Self {
            playback,
            picture: None,
            retired,
            _ticking: ticking,
        }
    }

    /// Shows the picture whose time has come, and starts over at the end.
    fn advance(&mut self, cx: &mut Context<Self>) {
        let status = self.playback.status();
        if status.error.is_some() {
            return;
        }
        if status.ended {
            self.playback.seek(Duration::ZERO);
        }
        let Some(picture) = self.playback.due_picture() else {
            return;
        };
        let Some(buffer) = RgbaImage::from_raw(picture.width, picture.height, picture.bgra) else {
            return;
        };
        let shown = Arc::new(RenderImage::new(vec![Frame::new(buffer)]));
        if let Some(old) = self.picture.replace(shown) {
            self.retired.keep(old);
        }
        cx.notify();
    }
}

impl Drop for GifLoop {
    fn drop(&mut self) {
        if let Some(picture) = self.picture.take() {
            self.retired.keep(picture);
        }
    }
}
