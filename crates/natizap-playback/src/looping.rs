//! A short video playing where it shows, silent and looping, as WhatsApp's
//! GIFs are on the phone. It plays only while drawn: the moment it scrolls away its player is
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

use crate::Playback;

/// How often a playing loop looks for its next picture: GIFs rarely run
/// faster than this, and drawing more often would redraw the window for
/// nothing.
const TICK: Duration = Duration::from_millis(40);

/// Pictures loops no longer show, waiting for a window to free them: GPUI
/// keeps a picture on the graphics card until it is dropped from the
/// window that drew it, and a loop that scrolled away has no window left.
#[derive(Debug, Clone, Default)]
pub struct Retired(Rc<RefCell<Vec<Arc<RenderImage>>>>);

impl Retired {
    /// Keeps `picture`, no longer shown, until a window frees it.
    pub fn keep(&self, picture: Arc<RenderImage>) {
        self.0.borrow_mut().push(picture);
    }

    /// Frees every picture waiting, from `window`.
    pub fn free(&self, window: &mut Window) {
        for picture in self.0.borrow_mut().drain(..) {
            if let Err(error) = window.drop_image(picture) {
                tracing::debug!(%error, "could not free a loop's picture");
            }
        }
    }
}

/// A video file played where it is drawn, silent, starting over at its end.
#[derive(Debug, IntoElement)]
pub struct VideoLoop {
    id: ElementId,
    file: PathBuf,
    retired: Retired,
    corners: Corners<Pixels>,
}

impl VideoLoop {
    /// The video in `file`, playing while drawn; `id` tells it apart from
    /// the others drawn in the same place, and `retired` takes the pictures
    /// it is done with.
    pub fn new(id: impl Into<ElementId>, file: PathBuf, retired: Retired) -> Self {
        Self {
            id: id.into(),
            file,
            retired,
            corners: Corners::default(),
        }
    }

    /// Rounds the picture's corners by `corners`.
    #[must_use]
    pub fn rounded(mut self, corners: Corners<Pixels>) -> Self {
        self.corners = corners;
        self
    }
}

impl RenderOnce for VideoLoop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (file, retired) = (self.file, self.retired);
        retired.free(window);
        let player = window.use_keyed_state(self.id, cx, move |_, cx| {
            Looping::new(Playback::start_silent(&file), retired, cx)
        });
        let picture = player.read(cx).picture.clone();
        let corners = self.corners;
        div().size_full().children(picture.map(|picture| {
            canvas(
                |_, _, _| {},
                move |bounds, (), window, _| {
                    let covered = ObjectFit::Cover.get_bounds(bounds, picture.size(0));
                    if let Err(error) =
                        window.paint_image(bounds, covered, corners, Arc::clone(&picture), 0, false)
                    {
                        tracing::debug!(%error, "could not draw a loop");
                    }
                },
            )
            .size_full()
        }))
    }
}

/// A loop's player and the picture it shows.
struct Looping {
    playback: Playback,
    picture: Option<Arc<RenderImage>>,
    retired: Retired,
    _ticking: Task<()>,
}

impl Looping {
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

impl Drop for Looping {
    fn drop(&mut self) {
        if let Some(picture) = self.picture.take() {
            self.retired.keep(picture);
        }
    }
}
