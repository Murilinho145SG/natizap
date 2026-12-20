//! The agents page of the settings window: whether AI agents may use
//! natizap and send from it, who is connected, and how to add natizap to
//! the agents people use most.

use std::path::PathBuf;

use gpui::prelude::*;
use gpui::{
    ClipboardItem, Context, Div, Entity, FontWeight, PathPromptOptions, SharedString, Stateful,
    Window, div, px, rgb,
};
use natizap_ui::theme::ActiveTheme as _;
use natizap_ui::{
    Button, ButtonSize, ButtonVariant, Icon, Switch, Tr as _, code_block, fill, separator,
};

use crate::access::Access;
use crate::server::McpServer;
use crate::setup::Agent;

/// Changes what agents may do and shows how to add natizap to them: the
/// agents page of the settings window.
#[derive(Debug)]
pub struct AgentSettings {
    server: Entity<McpServer>,
    /// The agent whose setup shows.
    shown: Agent,
    /// Its setup was just copied.
    copied: bool,
}

impl AgentSettings {
    /// Shows and changes `server`'s access.
    pub fn new(server: Entity<McpServer>, cx: &mut Context<Self>) -> Self {
        cx.observe(&server, |_, _, cx| cx.notify()).detach();
        Self {
            server,
            shown: Agent::ClaudeCode,
            copied: false,
        }
    }

    /// A setting that is on or off, with what it does below its name.
    fn switch_row(
        id: &'static str,
        (label, description): (&'static str, &'static str),
        on: bool,
        change: fn(&mut Access, bool),
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = *cx.theme();
        let this = cx.weak_entity();
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .py_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(cx.tr(label))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(cx.tr(description)),
                    ),
            )
            .child(Switch::new(id, on).on_toggle(move |on, _, cx| {
                let _ = this.update(cx, |this, cx| {
                    this.server.update(cx, |server, cx| {
                        let mut access = server.access().clone();
                        change(&mut access, on);
                        server.set_access(access, cx);
                    });
                });
            }))
    }

    /// Which folder agents may send files from, and the way to choose it
    /// or stop.
    fn files_row(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let folder = self.server.read(cx).access().files.clone();
        let detail: SharedString = match &folder {
            Some(folder) => folder.display().to_string().into(),
            None => cx
                .tr(
                    "Only files in the folder you choose can be sent, so an agent never sends \
                     anything else on this computer.",
                )
                .into(),
        };
        div()
            .flex()
            .items_center()
            .gap_3()
            .px_5()
            .py_3()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .child(cx.tr("Let agents send files from a folder"))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(rgb(theme.muted))
                            .child(detail),
                    ),
            )
            .when(folder.is_some(), |row| {
                row.child(
                    Button::new("stop-files")
                        .label(cx.tr("Stop"))
                        .variant(ButtonVariant::Ghost)
                        .on_click(cx.listener(|this, _, _, cx| this.set_files(None, cx))),
                )
            })
            .child(
                Button::new("choose-files")
                    .label(cx.tr("Choose folder…"))
                    .variant(ButtonVariant::Secondary)
                    .on_click(cx.listener(|_, _, _, cx| Self::choose_files_folder(cx))),
            )
    }

    fn set_files(&self, folder: Option<PathBuf>, cx: &mut Context<Self>) {
        self.server.update(cx, |server, cx| {
            let access = Access {
                files: folder,
                ..server.access().clone()
            };
            server.set_access(access, cx);
        });
    }

    /// Asks for the folder agents may send files from, then keeps it.
    fn choose_files_folder(cx: &mut Context<Self>) {
        let picking = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(cx.tr("Choose folder").into()),
        });
        cx.spawn(async move |this, cx| {
            let folder = match picking.await {
                Ok(Ok(Some(mut paths))) if !paths.is_empty() => paths.swap_remove(0),
                Ok(Ok(_)) | Err(_) => return,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "could not ask where agents may send files from");
                    return;
                }
            };
            let _ = this.update(cx, |this, cx| this.set_files(Some(folder), cx));
        })
        .detach();
    }

    /// Who is connected now.
    fn connected(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let names: Vec<&str> = self.server.read(cx).connected().collect();
        let (dot, text) = if names.is_empty() {
            (theme.muted, cx.tr("No agent connected").to_owned())
        } else {
            (
                theme.mint,
                fill(
                    cx.tr("Connected now: {agents}"),
                    &[("agents", &names.join(", "))],
                ),
            )
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_5()
            .pb_3()
            .text_size(px(12.5))
            .text_color(rgb(theme.muted))
            .child(div().size(px(7.0)).rounded_full().bg(rgb(dot)))
            .child(text)
    }

    /// How to add natizap to the agent chosen among the chips above it.
    fn setup(&self, cx: &mut Context<Self>) -> Div {
        let theme = *cx.theme();
        let setup = self.shown.setup(self.server.read(cx).executable());
        let snippet = setup.snippet.clone();
        let chips: Vec<_> = Agent::ALL
            .into_iter()
            .map(|agent| self.chip(agent, cx))
            .collect();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .px_5()
            .py_3()
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(theme.muted))
                    .child(cx.tr("Add natizap to an agent")),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgb(theme.muted))
                    .child(cx.tr(
                        "Agents reach the natizap running here, so keep it open, or in the \
                         tray, while they work.",
                    )),
            )
            .child(div().flex().flex_wrap().gap_2().children(chips))
            .child(div().text_size(px(13.0)).child(cx.tr(setup.place)))
            .child(code_block(setup.snippet, theme))
            .child(
                div().flex().child(
                    Button::new("copy-setup")
                        .variant(ButtonVariant::Secondary)
                        .size(ButtonSize::Small)
                        .icon(if self.copied { Icon::Check } else { Icon::Copy })
                        .label(cx.tr(if self.copied { "Copied" } else { "Copy" }))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(snippet.clone()));
                            this.copied = true;
                            cx.notify();
                        })),
                ),
            )
    }

    /// An agent to show the setup of.
    fn chip(&self, agent: Agent, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = *cx.theme();
        let selected = agent == self.shown;
        div()
            .id(SharedString::from(format!("agent-{}", agent.name())))
            .px_3()
            .py_1p5()
            .rounded_full()
            .border_1()
            .border_color(rgb(if selected { theme.accent } else { theme.line }))
            .text_size(px(13.0))
            .text_color(rgb(if selected { theme.accent } else { theme.text }))
            .cursor_pointer()
            .hover(|chip| chip.bg(rgb(theme.raised)))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.shown = agent;
                this.copied = false;
                cx.notify();
            }))
            .child(agent.name())
    }
}

impl Render for AgentSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let access = self.server.read(cx).access().clone();
        div()
            .flex()
            .flex_col()
            .child(Self::switch_row(
                "agents",
                (
                    "Let AI agents use natizap",
                    "Agents such as Claude Code or Codex can list your chats and \
                     contacts and read and search your messages.",
                ),
                access.agents,
                |access, on| access.agents = on,
                cx,
            ))
            .when(access.agents, |page| {
                page.child(Self::switch_row(
                    "sending",
                    (
                        "Let agents send messages",
                        "Off, agents only read. Your agent may still ask you before \
                         each message it sends.",
                    ),
                    access.sending,
                    |access, on| access.sending = on,
                    cx,
                ))
                .when(access.sending, |page| page.child(self.files_row(cx)))
                .child(self.connected(cx))
            })
            .child(div().px_5().py_1().child(separator(theme)))
            .child(self.setup(cx))
    }
}
