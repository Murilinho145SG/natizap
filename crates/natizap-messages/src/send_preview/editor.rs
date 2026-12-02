//! The photo editor the send preview opens on a photo: cut it down, turn
//! or mirror it, draw on it, write on it and hide parts of it, with undo,
//! before it is sent. A small copy is edited on screen; the full photo
//! gets the same steps when the user is done, written to a file of its
//! own that takes the original's place.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::prelude::*;
use gpui::{
    Bounds, Context, Entity, EventEmitter, FocusHandle, Focusable, Pixels, RenderImage, Task,
    Window,
};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, Frame, ImageDecoder as _, ImageReader, RgbaImage, imageops};
use natizap_ui::TextInput;

use burn::Fonts;
use edit::{Area, Op, Spot, apply, float, whole};

mod burn;
mod edit;
mod pointer;
mod render;

/// The longest side of the copy edited on screen.
const WORKING_SIDE: u32 = 1600;
/// The longest side of the photo the edit is written to: WhatsApp's HD
/// photos are no bigger, and larger ones would take hundreds of
/// megabytes to edit.
const SENT_SIDE: u32 = 4096;
/// How far from a corner of the crop a press still takes that corner.
const CORNER_REACH: f32 = 16.0;

/// The colors lines and words are drawn in. They are the photo's content,
/// not the interface's, so they stay the same whatever theme is in use.
pub(super) const INKS: [u32; 7] = [
    0x00ff_ffff,
    0x0016_1616,
    0x00e5_3935,
    0x00fd_d835,
    0x0043_a047,
    0x001e_88e5,
    0x008e_24aa,
];

/// The user is done: the edited photo is at this path.
#[derive(Debug, Clone)]
pub(super) struct EditDone(pub(super) PathBuf);

/// The user left the editor without changing the photo.
#[derive(Debug, Clone, Copy)]
pub(super) struct EditCancelled;

/// What a press on the photo does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Crop,
    Draw,
    Text,
    Hide,
}

/// The shape a crop keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ratio {
    Free,
    Square,
    Classic,
    Wide,
}

impl Ratio {
    pub(super) const ALL: [Self; 4] = [Self::Free, Self::Square, Self::Classic, Self::Wide];

    /// Width over height.
    fn value(self) -> Option<f32> {
        match self {
            Self::Free => None,
            Self::Square => Some(1.0),
            Self::Classic => Some(4.0 / 3.0),
            Self::Wide => Some(16.0 / 9.0),
        }
    }

    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Square => "1:1",
            Self::Classic => "4:3",
            Self::Wide => "16:9",
        }
    }
}

/// How thick lines are and how big words are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Weight {
    Thin,
    Medium,
    Thick,
}

impl Weight {
    pub(super) const ALL: [Self; 3] = [Self::Thin, Self::Medium, Self::Thick];

    /// A line's width, as a fraction of the photo's shorter side.
    pub(super) fn line(self) -> f32 {
        match self {
            Self::Thin => 0.006,
            Self::Medium => 0.012,
            Self::Thick => 0.024,
        }
    }

    /// Words' height, as a fraction of the photo's shorter side.
    pub(super) fn text(self) -> f32 {
        match self {
            Self::Thin => 0.045,
            Self::Medium => 0.07,
            Self::Thick => 0.1,
        }
    }
}

/// A press being dragged.
#[derive(Debug, Clone)]
enum Drag {
    Line(Vec<Spot>),
    Hide { from: Spot, to: Spot },
    CropNew { from: Spot },
    CropCorner { fixed: Spot },
    CropMove { last: Spot },
    Text,
}

/// Where the photo was last drawn, in window pixels: the photo itself and
/// the stage it is fitted into.
#[derive(Debug, Clone, Copy, Default)]
struct Placed {
    photo: Bounds<Pixels>,
    stage: Bounds<Pixels>,
}

/// Words being written, not yet put on the photo.
#[derive(Debug)]
struct Writing {
    at: Spot,
    input: Entity<TextInput>,
}

/// The photo editor.
#[derive(Debug)]
pub(super) struct ImageEditor {
    source: PathBuf,
    fonts: Fonts,
    /// The small copy edited on screen, once read.
    base: Option<Arc<RgbaImage>>,
    ops: Vec<Op>,
    undone: Vec<Op>,
    /// The small copy with every step applied, ready to draw.
    shown: Option<Arc<RenderImage>>,
    /// Pictures drawn before, to free from the GPU at the next frame.
    retired: Vec<Arc<RenderImage>>,
    /// The shown picture's width over its height.
    aspect: f32,
    rendering: Option<Task<()>>,
    tool: Tool,
    ink: usize,
    weight: Weight,
    ratio: Ratio,
    /// The crop being chosen, while cropping.
    crop: Area,
    drag: Option<Drag>,
    writing: Option<Writing>,
    placed: Rc<Cell<Placed>>,
    saving: Option<Task<()>>,
    failed: bool,
    focus: FocusHandle,
}

impl EventEmitter<EditDone> for ImageEditor {}
impl EventEmitter<EditCancelled> for ImageEditor {}

impl Focusable for ImageEditor {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ImageEditor {
    /// Opens the photo at `source`, reading it off the UI thread.
    pub(super) fn new(source: PathBuf, cx: &mut Context<Self>) -> Self {
        let path = source.clone();
        cx.spawn(async move |this, cx| {
            let read = cx
                .background_spawn(async move {
                    let mut image = open(&path)?;
                    if image.width().max(image.height()) > WORKING_SIDE {
                        image = DynamicImage::ImageRgba8(image)
                            .thumbnail(WORKING_SIDE, WORKING_SIDE)
                            .into_rgba8();
                    }
                    Ok::<_, image::ImageError>(image)
                })
                .await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(image) => {
                    this.base = Some(Arc::new(image));
                    this.refresh(cx);
                }
                Err(error) => {
                    tracing::warn!(%error, "could not open a photo to edit");
                    this.failed = true;
                    cx.notify();
                }
            });
        })
        .detach();
        Self {
            source,
            fonts: Fonts::new(),
            base: None,
            ops: Vec::new(),
            undone: Vec::new(),
            shown: None,
            retired: Vec::new(),
            aspect: 1.0,
            rendering: None,
            tool: Tool::Draw,
            ink: 2,
            weight: Weight::Medium,
            ratio: Ratio::Free,
            crop: Area::WHOLE,
            drag: None,
            writing: None,
            placed: Rc::new(Cell::new(Placed::default())),
            saving: None,
            failed: false,
            focus: cx.focus_handle(),
        }
    }

    /// Draws the small copy again with every step, off the UI thread.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let Some(base) = self.base.clone() else {
            return;
        };
        let ops = self.ops.clone();
        let fonts = self.fonts.clone();
        self.rendering = Some(cx.spawn(async move |this, cx| {
            let picture = cx
                .background_spawn(async move {
                    let mut image = apply((*base).clone(), &ops, &fonts);
                    let aspect = float(image.width()) / float(image.height().max(1));
                    // GPUI takes pictures as BGRA.
                    for pixel in image.pixels_mut() {
                        pixel.0.swap(0, 2);
                    }
                    (Arc::new(RenderImage::new(vec![Frame::new(image)])), aspect)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let (picture, aspect) = picture;
                this.retired.extend(this.shown.replace(picture));
                this.aspect = aspect;
                cx.notify();
            });
        }));
    }

    fn push(&mut self, op: Op, cx: &mut Context<Self>) {
        self.ops.push(op);
        self.undone.clear();
        self.refresh(cx);
    }

    /// Puts what is being chosen or written on the photo: the crop and the
    /// words. Whether anything was.
    fn settle(&mut self, cx: &mut Context<Self>) -> bool {
        let mut settled = false;
        if self.tool == Tool::Crop && self.crop != Area::WHOLE && !self.crop.is_speck() {
            self.ops.push(Op::Crop(self.crop));
            settled = true;
        }
        self.crop = Area::WHOLE;
        if let Some(writing) = self.writing.take() {
            let text = writing.input.read(cx).text().trim().to_owned();
            if !text.is_empty() {
                self.ops.push(Op::Text {
                    at: writing.at,
                    text,
                    color: INKS[self.ink],
                    size: self.weight.text(),
                });
                settled = true;
            }
        }
        if settled {
            self.undone.clear();
            self.refresh(cx);
        }
        settled
    }

    pub(super) fn choose_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        self.settle(cx);
        self.tool = tool;
        if tool == Tool::Crop {
            self.crop = Area::largest(self.ratio.value(), self.aspect);
        }
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn choose_ratio(&mut self, ratio: Ratio, cx: &mut Context<Self>) {
        self.ratio = ratio;
        self.crop = Area::largest(ratio.value(), self.aspect);
        cx.notify();
    }

    pub(super) fn choose_ink(&mut self, ink: usize, cx: &mut Context<Self>) {
        self.ink = ink.min(INKS.len() - 1);
        cx.notify();
    }

    pub(super) fn choose_weight(&mut self, weight: Weight, cx: &mut Context<Self>) {
        self.weight = weight;
        cx.notify();
    }

    pub(super) fn turn(&mut self, cx: &mut Context<Self>) {
        self.settle(cx);
        self.push(Op::Rotate, cx);
        self.after_reshape(cx);
    }

    pub(super) fn mirror(&mut self, cx: &mut Context<Self>) {
        self.settle(cx);
        self.push(Op::Flip, cx);
        self.after_reshape(cx);
    }

    /// Starts the crop over once the photo changed shape under it.
    fn after_reshape(&mut self, cx: &mut Context<Self>) {
        if self.tool == Tool::Crop {
            self.tool = Tool::Draw;
        }
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        if self.writing.take().is_some() || self.crop != Area::WHOLE {
            self.crop = Area::WHOLE;
            if self.tool == Tool::Crop {
                self.tool = Tool::Draw;
            }
        } else if let Some(op) = self.ops.pop() {
            self.undone.push(op);
            self.refresh(cx);
        }
        cx.notify();
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        if let Some(op) = self.undone.pop() {
            self.ops.push(op);
            self.refresh(cx);
        }
        cx.notify();
    }

    pub(super) fn can_undo(&self) -> bool {
        !self.ops.is_empty() || self.writing.is_some() || self.crop != Area::WHOLE
    }

    pub(super) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub(super) fn cancel(cx: &mut Context<Self>) {
        cx.emit(EditCancelled);
    }

    /// Escape drops the words being written, or else leaves the editor.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.writing.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
        } else {
            Self::cancel(cx);
        }
    }

    /// Applies the edit to the full photo, off the UI thread, and hands
    /// back the file it is written to.
    pub(super) fn done(&mut self, cx: &mut Context<Self>) {
        if self.saving.is_some() {
            return;
        }
        self.settle(cx);
        if self.ops.is_empty() {
            cx.emit(EditCancelled);
            return;
        }
        let source = self.source.clone();
        let ops = self.ops.clone();
        let fonts = self.fonts.clone();
        self.saving = Some(cx.spawn(async move |this, cx| {
            let written = cx
                .background_spawn(async move { write_edited(&source, &ops, &fonts) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.saving = None;
                match written {
                    Ok(path) => cx.emit(EditDone(path)),
                    Err(error) => {
                        tracing::warn!(%error, "could not write an edited photo");
                        this.failed = true;
                        cx.notify();
                    }
                }
            });
        }));
        cx.notify();
    }
}

/// Reads a photo the right way up, as its camera tagged it.
fn open(path: &Path) -> Result<RgbaImage, image::ImageError> {
    let mut decoder = ImageReader::open(path)?
        .with_guessed_format()?
        .into_decoder()?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image.into_rgba8())
}

/// Applies `ops` to the full photo at `source` and writes it beside the
/// other files waiting to be sent: a PNG stays a PNG, keeping its
/// transparency; anything else becomes a JPEG.
fn write_edited(source: &Path, ops: &[Op], fonts: &Fonts) -> Result<PathBuf, image::ImageError> {
    let mut image = open(source)?;
    if image.width().max(image.height()) > SENT_SIDE {
        let (width, height) = image.dimensions();
        let scale = float(SENT_SIDE) / float(width.max(height));
        image = imageops::resize(
            &image,
            whole(float(width) * scale).max(1),
            whole(float(height) * scale).max(1),
            imageops::FilterType::Triangle,
        );
    }
    let image = apply(image, ops, fonts);
    let png = source
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis());
    let path = std::env::temp_dir().join(format!(
        "natizap-edited-{stamp}.{}",
        if png { "png" } else { "jpg" }
    ));
    if png {
        image.save(&path)?;
    } else {
        let file = std::io::BufWriter::new(std::fs::File::create(&path)?);
        DynamicImage::ImageRgba8(image)
            .to_rgb8()
            .write_with_encoder(JpegEncoder::new_with_quality(file, 92))?;
    }
    Ok(path)
}
