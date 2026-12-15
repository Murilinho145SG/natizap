//! Saving an attachment where the user picks, copying a picture, and
//! stopping a download.

use gpui::Context;

use gpui::{App, PathPromptOptions};
use natizap_ui::{Icon, Menu, Tr as _};

use super::ConversationView;
use crate::items::MediaView;
use crate::log::Outside;

impl ConversationView {
    /// Stops downloading `media`, as the ring around its button asked.
    pub(crate) fn stop_download(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let id = media.fetch.message_id.clone();
        self.log.update(cx, |log, cx| log.stop_download(&id, cx));
    }

    /// Asks where to save `media`'s file, then saves it there, downloading
    /// it first if it is not here yet.
    pub(crate) fn save_media_as(media: &MediaView, cx: &mut Context<Self>) {
        let Some(dir) = dirs::download_dir().or_else(dirs::home_dir) else {
            tracing::warn!("no folder to offer for saving an attachment");
            return;
        };
        let picking = cx.prompt_for_new_path(&dir, Some(&media.fetch.save_name()));
        let (fetch, file) = (media.fetch.clone(), media.file.clone());
        cx.spawn(async move |this, cx| {
            let dest = match picking.await {
                Ok(Ok(Some(dest))) => dest,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to save an attachment");
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.log
                    .update(cx, |log, cx| log.save_as(fetch, file.as_deref(), dest, cx));
            });
        })
        .detach();
    }

    /// Asks for a folder, then saves every picture and video of an
    /// album there, each under its own name, downloading those not here
    /// yet.
    pub(crate) fn save_album(album: Vec<MediaView>, cx: &mut Context<Self>) {
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.tr("Save here").into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match picking.await {
                Ok(Ok(Some(mut folders))) if !folders.is_empty() => folders.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where to save an album");
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| {
                this.log.update(cx, |log, cx| {
                    for media in album {
                        let dest = folder.join(media.fetch.save_name());
                        log.save_as(media.fetch, media.file.as_deref(), dest, cx);
                    }
                });
            });
        })
        .detach();
    }

    /// Shows `media`'s file in its folder or in the system's app for it,
    /// downloading it first if it is not here yet.
    pub(crate) fn open_media_outside(
        &mut self,
        media: &MediaView,
        how: Outside,
        cx: &mut Context<Self>,
    ) {
        let (fetch, file) = (media.fetch.clone(), media.file.clone());
        self.log.update(cx, |log, cx| {
            log.open_outside(fetch, file.as_deref(), how, cx);
        });
    }

    /// Puts `media`'s picture on the clipboard, downloading it first if it
    /// is not here yet.
    pub(crate) fn copy_media_image(&mut self, media: &MediaView, cx: &mut Context<Self>) {
        let (fetch, file) = (media.fetch.clone(), media.file.clone());
        self.log
            .update(cx, |log, cx| log.copy_image(fetch, file.as_deref(), cx));
    }
}

/// Show in folder and Open with the default app, each calling `act` with
/// where the file is to go: natizap plays everything itself, so the system
/// has it only when asked.
pub(super) fn with_outside(
    menu: Menu,
    act: impl Fn(Outside, &mut App) + Clone + 'static,
    cx: &App,
) -> Menu {
    let opening = act.clone();
    menu.action(Icon::File, cx.tr("Show in folder"), move |_, cx| {
        act(Outside::Folder, cx);
    })
    .action(
        Icon::PopOut,
        cx.tr("Open with default app"),
        move |_, cx| {
            opening(Outside::App, cx);
        },
    )
}
