//! Saving the photo or video on screen where the user picks.

use gpui::Context;
use natizap_protocol::ContentKind;
use natizap_ui::{AlertTone, Button, ButtonVariant, Icon, Tr as _, fill};

use super::StatusViewer;
use crate::book::{SaveError, file_name};
use crate::post::Post;

impl StatusViewer {
    /// The button saving the photo or video on screen; a text has no file.
    pub(super) fn save_button(post: &Post, cx: &mut Context<Self>) -> Option<Button> {
        if !matches!(post.kind, ContentKind::Photo | ContentKind::Video) {
            return None;
        }
        let post = post.clone();
        Some(
            Button::new("save-status")
                .icon(Icon::Download)
                .variant(ButtonVariant::Ghost)
                .round()
                .tooltip(cx.tr("Save as…"))
                .on_click(cx.listener(move |this, _, _, cx| this.save(post.clone(), cx))),
        )
    }

    /// Asks where to save `post`'s file and writes it there; the post
    /// stays on screen meanwhile.
    fn save(&mut self, post: Post, cx: &mut Context<Self>) {
        let Some(dir) = dirs::download_dir().or_else(dirs::home_dir) else {
            tracing::warn!("no folder to offer for saving a status");
            return;
        };
        self.hold(true);
        let picking = cx.prompt_for_new_path(&dir, Some(&file_name(&post)));
        cx.spawn(async move |this, cx| {
            let dest = match picking.await {
                Ok(Ok(dest)) => dest,
                Err(_) => None,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to save a status");
                    None
                }
            };
            let saved = match dest {
                Some(dest) => {
                    let Ok(saving) = this.update(cx, |viewer, cx| {
                        viewer
                            .book
                            .update(cx, |book, cx| book.save_as(&post, dest, cx))
                    }) else {
                        return;
                    };
                    saving.await.map(Some)
                }
                None => Ok(None),
            };
            let _ = this.update(cx, |viewer, cx| {
                viewer.hold(false);
                match saved {
                    Ok(None) => {}
                    Ok(Some(())) => {
                        viewer.notice = Some((AlertTone::Info, cx.tr("Saved").into()));
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not save a status");
                        let said = match error {
                            SaveError::Gone(_) => {
                                cx.tr("This status is no longer available to save.").into()
                            }
                            SaveError::File(error) => fill(
                                cx.tr("Could not save the status: {error}"),
                                &[("error", &error.to_string())],
                            )
                            .into(),
                        };
                        viewer.notice = Some((AlertTone::Error, said));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}
