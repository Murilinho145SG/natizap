//! Making a sticker: a photo cut to shape, with words and a sound if
//! wanted, then sent or kept.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Context, Entity, EventEmitter, FocusHandle, PathPromptOptions, Pixels, Point, RenderImage,
    SharedString, Task, Window,
};
use image::Delay;
use natizap_drawing::Covered;
use natizap_playback::{SOUND_RATE, sound_samples};
use natizap_ui::{Submitted, TextInput, Tr as _};

use crate::frames::{Frame, open};
use crate::making::{Cut, Framing, compose, write};
use crate::packing::{PackChooser, PackChooserClosed};
use crate::playing::Playing;
use crate::shelf::{KeptSticker, StickerShelf};
use crate::words::Words;

mod render;
mod writing;

/// The preview's side on screen.
const PREVIEW: f32 = 256.0;
/// The longest sound a sticker made here plays, in seconds.
const LONGEST_SOUND: f32 = 10.0;
/// The shortest.
const SHORTEST_SOUND: f32 = 0.5;

/// The user wants to make a sticker.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum StickerMakerWanted {
    /// Of a picture yet to be chosen.
    #[default]
    Blank,
    /// Of the photo kept here.
    Photo(PathBuf),
    /// Of another sticker, which stays as it is.
    Sticker {
        /// Where its picture is.
        picture: PathBuf,
        /// Where its sound is, when it has one.
        sound: Option<PathBuf>,
    },
}

/// A sticker was made, to be sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickerMade(pub KeptSticker);

/// The user is done making stickers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickerMakerClosed;

/// What to do with the sticker once it is made.
#[derive(Debug, Clone, Copy)]
enum Then {
    Send,
    Favorite,
    Pack,
}

/// What a drag on the preview moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dragged {
    Picture,
    /// The words taken up.
    Words,
}

/// The sound chosen, and the stretch of it the sticker plays.
struct Sound {
    name: SharedString,
    /// Mono, [`SOUND_RATE`] a second.
    samples: Arc<Vec<f32>>,
    /// Where the stretch starts, in seconds.
    start: f32,
    /// How long it is, in seconds.
    length: f32,
}

impl Sound {
    #[expect(clippy::cast_precision_loss, reason = "a sound is minutes long")]
    fn whole(&self) -> f32 {
        self.samples.len() as f32 / SOUND_RATE as f32
    }

    /// The samples the sticker plays.
    #[expect(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a sound is minutes long"
    )]
    fn stretch(&self) -> &[f32] {
        let at = |seconds: f32| {
            let sample = (seconds.max(0.0) * SOUND_RATE as f32) as usize;
            sample.min(self.samples.len())
        };
        &self.samples[at(self.start)..at(self.start + self.length)]
    }
}

/// Makes a sticker, over the dimmed window. Emits [`StickerMade`] for one
/// to send, and [`StickerMakerClosed`].
pub struct StickerMaker {
    shelf: Entity<StickerShelf>,
    /// Whether the sticker is made of another one.
    edits: bool,
    /// The picture, or the frames of a sticker that moves; never empty.
    source: Option<Arc<Vec<Frame>>>,
    framing: Framing,
    words: Vec<Words>,
    /// What each of the words covered of the sticker as last drawn.
    covered: Vec<Option<Covered>>,
    /// The words taken up, to change them.
    writing: Option<usize>,
    /// Where the words taken up are typed.
    field: Entity<TextInput>,
    /// The sticker as it is framed, to show.
    drawn: Option<Arc<RenderImage>>,
    /// Drawings replaced since the last frame, to free from the GPU atlas.
    retired: Vec<Arc<RenderImage>>,
    /// Every frame of a sticker that moves, being drawn.
    animating: Option<Task<()>>,
    /// Whether one is being drawn, and whether the framing moved meanwhile.
    drawing: bool,
    moved: bool,
    /// What is being dragged, and where the pointer last dragged it from.
    dragging: Option<(Point<Pixels>, Dragged)>,
    sound: Option<Sound>,
    /// The sound, while it is heard.
    playing: Option<Playing>,
    /// How many files are being read or written.
    busy: usize,
    error: Option<&'static str>,
    choosing: Option<Entity<PackChooser>>,
    focus: FocusHandle,
}

impl std::fmt::Debug for StickerMaker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StickerMaker")
            .field("framing", &self.framing)
            .finish_non_exhaustive()
    }
}

impl EventEmitter<StickerMade> for StickerMaker {}
impl EventEmitter<StickerMakerClosed> for StickerMaker {}

impl StickerMaker {
    /// Makes one of `wanted`'s picture, or asks for it first.
    pub fn new(
        shelf: Entity<StickerShelf>,
        wanted: StickerMakerWanted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let field = cx.new(|cx| TextInput::new("Write something", cx).wrapping());
        cx.observe(&field, |maker, _, cx| maker.typed(cx)).detach();
        cx.subscribe_in(&field, window, |maker, _, Submitted(_), window, cx| {
            maker.stop_writing(window, cx);
        })
        .detach();
        let mut maker = Self {
            shelf,
            edits: false,
            source: None,
            framing: Framing::new(Cut::Rounded),
            words: Vec::new(),
            covered: Vec::new(),
            writing: None,
            field,
            drawn: None,
            retired: Vec::new(),
            animating: None,
            drawing: false,
            moved: false,
            dragging: None,
            sound: None,
            playing: None,
            busy: 0,
            error: None,
            choosing: None,
            focus,
        };
        match wanted {
            StickerMakerWanted::Blank => {}
            StickerMakerWanted::Photo(picture) => maker.read_picture(picture, cx),
            StickerMakerWanted::Sticker { picture, sound } => {
                maker.edits = true;
                maker.framing = Framing::new(Cut::Whole);
                maker.read_picture(picture, cx);
                if let Some(sound) = sound {
                    maker.read_sound(sound, cx.tr("Sticker's sound").into(), cx);
                }
            }
        }
        maker
    }

    /// Asks for a file, handing it to `then`.
    fn pick(
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, PathBuf, &mut Context<Self>) + 'static,
    ) {
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(cx.tr("Choose").into()),
        });
        cx.spawn(async move |this, cx| {
            let path = match picking.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask for a file");
                    return;
                }
            };
            let _ = this.update(cx, |maker, cx| then(maker, path, cx));
        })
        .detach();
    }

    fn read_picture(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.busy += 1;
        self.error = None;
        cx.notify();
        let reading = cx.background_spawn(async move { open(&path) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |maker, cx| {
                maker.busy -= 1;
                match read {
                    Ok(frames) => {
                        maker.source = Some(Arc::new(frames));
                        maker.reframe(Framing::new(maker.framing.cut), cx);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not read a picture for a sticker");
                        maker.error = Some("That file is not a photo natizap can read");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Takes the sound in the file at `path`, going by the file's name.
    fn take_sound(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let name = path
            .file_name()
            .map_or_default(|name| name.to_string_lossy().into_owned());
        self.read_sound(path, name.into(), cx);
    }

    fn read_sound(&mut self, path: PathBuf, name: SharedString, cx: &mut Context<Self>) {
        self.busy += 1;
        self.error = None;
        cx.notify();
        let reading = cx.background_spawn(async move { sound_samples(&path, SOUND_RATE) });
        cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |maker, cx| {
                maker.busy -= 1;
                match read {
                    Ok(samples) if !samples.is_empty() => {
                        let mut sound = Sound {
                            name,
                            samples: Arc::new(samples),
                            start: 0.0,
                            length: 0.0,
                        };
                        sound.length = sound.whole().min(LONGEST_SOUND);
                        maker.sound = Some(sound);
                        maker.playing = None;
                    }
                    Ok(_) => maker.error = Some("natizap found no sound in that file"),
                    Err(error) => {
                        tracing::warn!(%error, "could not read a sound for a sticker");
                        maker.error = Some("natizap found no sound in that file");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn reframe(&mut self, framing: Framing, cx: &mut Context<Self>) {
        self.framing = framing;
        self.redraw(cx);
    }

    /// Draws the sticker as framed, off the UI thread, one at a time: a
    /// drag asks faster than they are drawn. An animation is still while
    /// it changes, and moves once it is let be.
    fn redraw(&mut self, cx: &mut Context<Self>) {
        self.animating = None;
        let Some(source) = self.source.clone() else {
            return;
        };
        if self.drawing {
            self.moved = true;
            return;
        }
        self.drawing = true;
        let (framing, words) = (self.framing, self.words.clone());
        let drawing = cx.background_spawn(async move {
            let (frames, covered) = compose(&source[..1], framing, &words);
            (drawing_of(frames), covered)
        });
        cx.spawn(async move |this, cx| {
            let (drawn, covered) = drawing.await;
            let _ = this.update(cx, |maker, cx| {
                maker.drawing = false;
                maker.covered = covered;
                maker.retired.extend(maker.drawn.replace(drawn));
                if std::mem::take(&mut maker.moved) {
                    maker.redraw(cx);
                } else {
                    maker.animate(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Draws every frame of the sticker, when it has more than the one
    /// shown.
    fn animate(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.source.clone().filter(|source| source.len() > 1) else {
            return;
        };
        let (framing, words) = (self.framing, self.words.clone());
        let drawing =
            cx.background_spawn(async move { drawing_of(compose(&source, framing, &words).0) });
        self.animating = Some(cx.spawn(async move |this, cx| {
            let drawn = drawing.await;
            let _ = this.update(cx, |maker, cx| {
                maker.retired.extend(maker.drawn.replace(drawn));
                cx.notify();
            });
        }));
    }

    fn drag(&mut self, to: Point<Pixels>, cx: &mut Context<Self>) {
        let (Some((from, held)), Some(source)) = (self.dragging, &self.source) else {
            return;
        };
        let by = (
            f32::from(to.x - from.x) / PREVIEW,
            f32::from(to.y - from.y) / PREVIEW,
        );
        self.dragging = Some((to, held));
        match held {
            Dragged::Picture => {
                let framing = self.framing.dragged(by, &source[0].picture);
                self.reframe(framing, cx);
            }
            Dragged::Words => self.drag_words(by, cx),
        }
    }

    /// Plays the stretch chosen, or stops it.
    fn toggle_sound(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.playing.take().is_some() {
            return;
        }
        let Some(sound) = &self.sound else {
            return;
        };
        let stretch = Task::ready(Some(sound.stretch().to_vec()));
        self.playing = Some(Playing::start(
            stretch,
            |maker: &mut Self| &mut maker.playing,
            cx,
        ));
    }

    /// Changes which stretch of the sound plays, kept inside it.
    fn cut_sound(&mut self, change: impl FnOnce(&mut Sound), cx: &mut Context<Self>) {
        self.playing = None;
        if let Some(sound) = &mut self.sound {
            change(sound);
            let whole = sound.whole();
            let shortest = SHORTEST_SOUND.min(whole);
            sound.start = sound.start.clamp(0.0, whole - shortest);
            sound.length = sound
                .length
                .max(shortest)
                .min(LONGEST_SOUND)
                .min(whole - sound.start);
        }
        cx.notify();
    }

    /// Writes the sticker, then does `then` with it.
    fn make(&mut self, then: Then, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.source.clone().filter(|_| self.busy == 0) else {
            return;
        };
        self.busy += 1;
        self.error = None;
        self.playing = None;
        cx.notify();
        let (framing, words) = (self.framing, self.words.clone());
        let sound = self.sound.as_ref().map(|sound| sound.stretch().to_vec());
        let dir = self.shelf.read(cx).dir().to_owned();
        let making = cx.background_spawn(async move {
            write(&dir, &compose(&source, framing, &words).0, sound.as_deref())
        });
        cx.spawn_in(window, async move |this, cx| {
            let made = making.await;
            let _ = this.update_in(cx, |maker, window, cx| {
                maker.busy -= 1;
                match made {
                    Ok(kept) => maker.finish(kept, then, window, cx),
                    Err(error) => {
                        tracing::warn!(%error, "could not make a sticker");
                        maker.error = Some("The sticker could not be made");
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn finish(
        &mut self,
        kept: KeptSticker,
        then: Then,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match then {
            Then::Send => {
                cx.emit(StickerMade(kept));
                cx.emit(StickerMakerClosed);
            }
            Then::Favorite => {
                self.shelf.update(cx, |shelf, cx| {
                    shelf.set_favorite(kept.sticker, None, true, cx);
                });
                cx.emit(StickerMakerClosed);
            }
            Then::Pack => {
                let packs = self.shelf.clone();
                let hash = kept.sticker.hash.clone();
                let chooser = cx.new(|cx| PackChooser::new(packs, kept.sticker, None, window, cx));
                cx.subscribe_in(
                    &chooser,
                    window,
                    move |maker, _, _: &PackChooserClosed, window, cx| {
                        maker.choosing = None;
                        let packed = maker
                            .shelf
                            .read(cx)
                            .packs()
                            .iter()
                            .any(|pack| pack.holds(&hash));
                        if packed {
                            cx.emit(StickerMakerClosed);
                        } else {
                            // Kept nowhere: back to the sticker, not lost.
                            window.focus(&maker.focus, cx);
                        }
                        cx.notify();
                    },
                )
                .detach();
                self.choosing = Some(chooser);
            }
        }
    }
}

/// `frames` as GPUI paints them: BGRA, whatever their type says.
fn drawing_of(frames: Vec<Frame>) -> Arc<RenderImage> {
    let frames: Vec<image::Frame> = frames
        .into_iter()
        .map(|frame| {
            let mut picture = frame.picture;
            for pixel in picture.pixels_mut() {
                pixel.0.swap(0, 2);
            }
            image::Frame::from_parts(picture, 0, 0, Delay::from_saturating_duration(frame.lasts))
        })
        .collect();
    Arc::new(RenderImage::new(frames))
}
