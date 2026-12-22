//! Sending files the user picked.

use std::path::PathBuf;

use chrono::Local;
use gpui::{AppContext as _, Context, Task};
use natizap_playback::{Heard, NoteTake, save_recording};
use natizap_protocol::{ActionError, ChatId, ContentKind, Media, MediaOrigin, Outgoing, Reply};

use super::Pane;
use super::sending::outgoing_message;
use super::{Input, MessageLog, MessageSent};
use crate::media::Fetch;
use crate::message::{MessageChange, ViewOnce};
use crate::send_preview::SendAs;
use natizap_outbox::{PrepareError, prepare, video_note};

/// Why a file was not sent.
#[derive(Debug, thiserror::Error)]
pub enum FileNotSent {
    /// It could not be read or made into a message.
    #[error(transparent)]
    Unprepared(#[from] PrepareError),
    /// WhatsApp did not take it.
    #[error(transparent)]
    Refused(#[from] ActionError),
}

impl MessageLog {
    /// Sends each file to the open chat as a message of its own, with its
    /// caption, the first replying to `reply`, as the phone does. Each
    /// shows in the chat as soon as it is read, before WhatsApp has it.
    pub(crate) fn send_files(
        &mut self,
        pane: Pane,
        files: Vec<(PathBuf, Option<String>)>,
        mut reply: Option<Reply>,
        send_as: SendAs,
        cx: &mut Context<Self>,
    ) {
        for (path, caption) in files {
            let Some((chat, local_id, sent_at)) = self.next_outgoing(pane) else {
                return;
            };
            let outgoing = (chat, local_id, sent_at);
            self.send_file(outgoing, path, caption, reply.take(), send_as, cx)
                .detach();
        }
    }

    /// Sends the file at `path` to `chat`, whether it is on screen or not,
    /// with `caption`, as the kind of message its type makes.
    ///
    /// # Errors
    ///
    /// The task fails when the file cannot be read or WhatsApp does not
    /// accept it; it resolves to the id WhatsApp gave the message
    /// otherwise.
    pub fn send_file_to(
        &mut self,
        chat: ChatId,
        path: PathBuf,
        caption: Option<String>,
        cx: &mut Context<Self>,
    ) -> Task<Result<String, FileNotSent>> {
        let outgoing = (chat, self.next_local_id(), Local::now().timestamp());
        self.send_file(outgoing, path, caption, None, SendAs::Media, cx)
    }

    /// Reads the file at `path` and sends it as the message `outgoing`:
    /// its chat, the id it goes by until WhatsApp gives it one, and when
    /// it was sent.
    fn send_file(
        &self,
        outgoing: (ChatId, String, i64),
        path: PathBuf,
        caption: Option<String>,
        reply: Option<Reply>,
        send_as: SendAs,
        cx: &mut Context<Self>,
    ) -> Task<Result<String, FileNotSent>> {
        let (chat, local_id, sent_at) = outgoing;
        let media_dir = self.media_dir.clone();
        let (id, origin_chat) = (local_id.clone(), chat.clone());
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_spawn(async move {
                    let mut outgoing = prepare(&path, caption, send_as == SendAs::Document)?;
                    outgoing.view_once = send_as == SendAs::ViewOnce;
                    // The bubble shows and plays this copy, the very
                    // bytes sent, from the start.
                    let kept = Fetch {
                        message_id: id.clone(),
                        kind: outgoing.kind,
                        media: describe(&outgoing),
                        origin: MediaOrigin {
                            chat: origin_chat,
                            message_id: id,
                            from_me: true,
                            sender: None,
                        },
                    }
                    .path_in(&media_dir);
                    std::fs::create_dir_all(&media_dir).map_err(PrepareError::Read)?;
                    std::fs::write(&kept, &outgoing.bytes).map_err(PrepareError::Read)?;
                    Ok::<_, PrepareError>((outgoing, kept))
                })
                .await;
            let (outgoing, kept) = prepared.inspect_err(|error| {
                tracing::warn!(%error, "could not send a file");
            })?;
            this.update(cx, |log, cx| {
                log.send_prepared(chat, local_id, sent_at, reply, outgoing, kept, cx)
            })
            .map_err(|_| ActionError::Interrupted)?
            .await
            .map_err(FileNotSent::from)
        })
    }

    /// Sends what the microphone heard as a voice note to the open chat,
    /// replying to `reply`. It is encoded off the UI thread.
    pub fn send_voice(
        &mut self,
        pane: Pane,
        heard: Heard,
        reply: Option<Reply>,
        cx: &mut Context<Self>,
    ) {
        let Some((chat, local_id, sent_at)) = self.next_outgoing(pane) else {
            return;
        };
        let media_dir = self.media_dir.clone();
        let id = local_id.clone();
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_spawn(async move {
                    std::fs::create_dir_all(&media_dir).map_err(|error| error.to_string())?;
                    let recorded = media_dir.join(format!("{id}.ogg"));
                    let recording =
                        save_recording(&heard, &recorded).map_err(|error| error.to_string())?;
                    let bytes = std::fs::read(&recorded).map_err(|error| error.to_string())?;
                    let outgoing = Outgoing {
                        kind: ContentKind::VoiceMessage,
                        bytes,
                        mime: "audio/ogg; codecs=opus".to_owned(),
                        file_name: None,
                        caption: None,
                        thumbnail: None,
                        width: None,
                        height: None,
                        seconds: Some(recording.seconds),
                        waveform: Some(recording.waveform),
                        view_once: false,
                        gif: false,
                        round: false,
                    };
                    Ok::<_, String>((outgoing, recorded))
                })
                .await;
            match prepared {
                Ok((outgoing, kept)) => {
                    let _ = this.update(cx, |log, cx| {
                        log.send_prepared(chat, local_id, sent_at, reply, outgoing, kept, cx)
                            .detach();
                    });
                }
                Err(error) => tracing::warn!(%error, "could not send a voice note"),
            }
        })
        .detach();
    }

    /// Sends the video note `take` to the open chat, replying to `reply`.
    /// It is encoded off the UI thread.
    pub(crate) fn send_note(
        &mut self,
        pane: Pane,
        take: NoteTake,
        reply: Option<Reply>,
        cx: &mut Context<Self>,
    ) {
        let Some((chat, local_id, sent_at)) = self.next_outgoing(pane) else {
            return;
        };
        let media_dir = self.media_dir.clone();
        let id = local_id.clone();
        cx.spawn(async move |this, cx| {
            let prepared = cx
                .background_spawn(async move {
                    std::fs::create_dir_all(&media_dir).map_err(|error| error.to_string())?;
                    let recorded = media_dir.join(format!("{id}.mp4"));
                    let outgoing =
                        video_note(&take, &recorded).map_err(|error| error.to_string())?;
                    Ok::<_, String>((outgoing, recorded))
                })
                .await;
            match prepared {
                Ok((outgoing, kept)) => {
                    let _ = this.update(cx, |log, cx| {
                        log.send_prepared(chat, local_id, sent_at, reply, outgoing, kept, cx)
                            .detach();
                    });
                }
                Err(error) => tracing::warn!(%error, "could not send a video note"),
            }
        })
        .detach();
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "one message's parts, gathered once by send_files"
    )]
    fn send_prepared(
        &mut self,
        chat: ChatId,
        local_id: String,
        sent_at: i64,
        reply: Option<Reply>,
        outgoing: Outgoing,
        kept: PathBuf,
        cx: &mut Context<Self>,
    ) -> Task<Result<String, ActionError>> {
        let mut message = outgoing_message(&chat, &local_id, sent_at, reply.as_ref());
        message.kind = outgoing.kind;
        message.text.clone_from(&outgoing.caption);
        message.media = Some(describe(&outgoing));
        message.media_file = Some(kept);
        message.view_once = outgoing.view_once.then_some(ViewOnce::Sent);
        self.file_sending(message, cx);
        cx.emit(MessageSent {
            chat: chat.clone(),
            kind: outgoing.kind,
            text: outgoing.caption.clone().unwrap_or_default(),
            sent_at,
        });

        let sending = self
            .protocol
            .read(cx)
            .send_media(&chat, outgoing, reply, cx);
        let inputs = self.inputs.clone();
        cx.background_spawn(async move {
            let sent = sending.await;
            let change = match &sent {
                Ok(sent) => MessageChange::Accepted {
                    chat,
                    local_id,
                    id: sent.id.clone(),
                    media: Some(sent.media.clone()),
                    sound: None,
                    secret: None,
                },
                Err(error) => {
                    tracing::warn!(%error, "file not sent");
                    MessageChange::Rejected { chat, local_id }
                }
            };
            // Only fails while shutting down, when nothing is left to update.
            let _ = inputs.send(Input::from(change)).await;
            sent.map(|sent| sent.id)
        })
    }
}

/// What the bubble shows of a file being sent, before WhatsApp says where it
/// lives.
fn describe(outgoing: &Outgoing) -> Media {
    Media {
        mime: Some(outgoing.mime.clone()),
        file_name: outgoing.file_name.clone(),
        size: u64::try_from(outgoing.bytes.len()).ok(),
        width: outgoing.width,
        height: outgoing.height,
        seconds: outgoing.seconds,
        thumbnail: outgoing.thumbnail.clone(),
        waveform: outgoing.waveform.clone(),
        gif: outgoing.gif,
        round: outgoing.round,
        ..Media::default()
    }
}
