//! natizap running, with or without its window: the features of every
//! account live here for the whole run, so closing the window to the tray
//! keeps each connection and its notifications going, and the window
//! opens again on the same state. The window shows one account at a time.

mod replying;

use std::collections::HashSet;
use std::net::TcpStream;
use std::path::PathBuf;

#[cfg(target_os = "linux")]
use gpui::WindowBounds;
use gpui::{App, AppContext as _, Context, Entity, Subscription, WindowHandle, WindowId};
use natizap_accounts::{AccountAsked, AccountId, add_account, forget_account};
use natizap_calls::{CallDesk, CallRang};
use natizap_chats::ChatList;
use natizap_notifications::{NotificationMarkedRead, NotificationOpened, ReplyRequested};
use natizap_protocol::ChatAction;
use natizap_protocol::ChatId;
use natizap_themes::ThemeChosen;
use natizap_tray::{Tray, TrayAction};

use crate::accounts::{Account, Shared};
use crate::main_window_options;
use crate::root::{Features, Root};

/// The running app: every account's features, and its main window while it
/// is open.
pub(crate) struct Shell {
    /// natizap's data folder, where accounts are added.
    data_dir: PathBuf,
    shared: Shared,
    accounts: Vec<Running>,
    /// The account the window shows.
    active: AccountId,
    window: Option<WindowHandle<Root>>,
    /// Whether the window has shown once in this run; a window reopened from
    /// the tray skips the startup splash then, since natizap was open.
    shown: bool,
    /// The tray icon, once it shows.
    tray: Option<Entity<Tray>>,
    /// The window answering a notification, while it is open.
    reply: Option<replying::Replying>,
}

/// An account and what the shell hears from it, which goes with it.
struct Running {
    account: Account,
    _heard: Vec<Subscription>,
}

impl Shell {
    /// Keeps `accounts`, the first one shown, for the whole run.
    pub(crate) fn new(
        data_dir: PathBuf,
        shared: Shared,
        accounts: Vec<Account>,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.subscribe(
            &shared.accounts,
            |shell, _, asked: &AccountAsked, cx| match *asked {
                AccountAsked::Chosen(id) => shell.switch_to(id, cx),
                AccountAsked::Added => shell.add(cx),
                AccountAsked::Removed(id) => shell.remove(id, cx),
            },
        )
        .detach();
        let shell = cx.weak_entity();
        cx.on_window_closed(move |cx, closed| {
            let _ = shell.update(cx, |shell, cx| shell.window_closed(closed, cx));
        })
        .detach();
        let accounts = accounts
            .into_iter()
            .map(|account| Self::hear(account, cx))
            .collect();
        let mut shell = Self {
            data_dir,
            shared,
            accounts,
            active: AccountId::FIRST,
            window: None,
            shown: false,
            tray: None,
            reply: None,
        };
        shell.refresh_cards(cx);
        shell
    }

    /// Opens the chat of a notification clicked, even while the window is
    /// closed, reads the chat its Mark as read was pressed for, and opens
    /// the window on a call ringing; follows what the account card shows.
    fn hear(account: Account, cx: &mut Context<Self>) -> Running {
        let id = account.dir.id;
        let features = &account.features;
        let reading = features.chats.clone();
        let heard = vec![
            cx.subscribe(
                &features.notifier,
                move |shell, _, NotificationOpened { chat }, cx| {
                    shell.switch_to(id, cx);
                    shell.show(chat.as_ref(), cx);
                },
            ),
            cx.subscribe(
                &features.notifier,
                move |_, _, NotificationMarkedRead { chat }, cx| {
                    Self::mark_read(&reading, chat, cx);
                },
            ),
            cx.subscribe(
                &features.notifier,
                move |shell, _, asked: &ReplyRequested, cx| {
                    shell.open_reply(id, asked, cx);
                },
            ),
            // A call rings in natizap's window, showing the account called:
            // one closed to the tray opens.
            cx.subscribe(&features.desk, move |shell, _, _: &CallRang, cx| {
                shell.switch_to(id, cx);
                if shell.window.is_none() {
                    shell.show(None, cx);
                }
            }),
            cx.observe(&features.chats, |shell, _, cx| shell.refresh_cards(cx)),
            cx.observe(&features.protocol, |shell, _, cx| shell.refresh_cards(cx)),
            cx.observe(&features.session, |shell, _, cx| shell.refresh_cards(cx)),
            cx.observe(&features.pictures, |shell, _, cx| shell.refresh_cards(cx)),
        ];
        Running {
            account,
            _heard: heard,
        }
    }

    /// Reads the chat going by `chat` in `chats`.
    fn mark_read(chats: &Entity<ChatList>, chat: &ChatId, cx: &mut App) {
        let list = chats.read(cx);
        let row = list
            .rows()
            .iter()
            .chain(list.archived().iter())
            .find(|row| row.id == *chat || row.addresses.contains(chat))
            .cloned();
        if let Some(row) = row {
            list.act(&row, ChatAction::MarkRead(true), cx);
        }
    }

    /// Every account's call desk, for the call keys to reach the one with a
    /// call.
    pub(crate) fn desks(&self) -> Vec<Entity<CallDesk>> {
        self.accounts
            .iter()
            .map(|running| running.account.features.desk.clone())
            .collect()
    }

    fn features(&self, id: AccountId) -> Option<&Features> {
        self.accounts
            .iter()
            .find(|running| running.account.dir.id == id)
            .map(|running| &running.account.features)
    }

    fn refresh_cards(&mut self, cx: &mut App) {
        let cards = self
            .accounts
            .iter_mut()
            .map(|running| running.account.card(cx))
            .collect();
        self.shared
            .accounts
            .update(cx, |book, cx| book.set_cards(cards, cx));
    }

    /// Shows account `id` in the window.
    fn switch_to(&mut self, id: AccountId, cx: &mut Context<Self>) {
        if id == self.active {
            return;
        }
        let Some(features) = self.features(id).cloned() else {
            return;
        };
        if let Some(left) = self.features(self.active) {
            off_screen(left, cx);
        }
        self.active = id;
        self.shared
            .accounts
            .update(cx, |book, cx| book.set_active(id, cx));
        if let Some(window) = self.window {
            let _ = window.update(cx, |_, window, cx| {
                let _ =
                    window.replace_root(cx, |window, cx| Root::new(features, window, cx, false));
            });
        }
    }

    /// Adds an account and shows it, to be linked to its phone.
    fn add(&mut self, cx: &mut Context<Self>) {
        let dirs: Vec<_> = self
            .accounts
            .iter()
            .map(|running| running.account.dir.clone())
            .collect();
        let dir = match add_account(&self.data_dir, &dirs) {
            Ok(dir) => dir,
            Err(error) => {
                tracing::error!(%error, "could not add an account");
                return;
            }
        };
        let id = dir.id;
        let account = Account::open(dir, &self.data_dir.join("models"), &self.shared, cx);
        let running = Self::hear(account, cx);
        self.accounts.push(running);
        self.refresh_cards(cx);
        self.switch_to(id, cx);
        self.show(None, cx);
    }

    /// Unlinks account `id` from its phone and deletes its data here.
    fn remove(&mut self, id: AccountId, cx: &mut Context<Self>) {
        if id == AccountId::FIRST {
            return;
        }
        let Some(at) = self
            .accounts
            .iter()
            .position(|running| running.account.dir.id == id)
        else {
            return;
        };
        if self.active == id {
            self.switch_to(AccountId::FIRST, cx);
        }
        let Running { account, .. } = self.accounts.remove(at);
        self.refresh_cards(cx);
        let unlinking = account.features.protocol.read(cx).log_out(cx);
        cx.background_spawn(async move {
            if let Err(error) = unlinking.await {
                tracing::warn!(%error, "the phone keeps listing the account removed");
            }
            if let Err(error) = forget_account(&account.dir) {
                tracing::error!(%error, "could not mark the account removed");
            }
        })
        .detach();
    }

    /// Serves the agent `natizap mcp` connected through `stream`.
    pub(crate) fn serve_agent(&self, stream: TcpStream, cx: &mut Context<Self>) {
        self.shared
            .mcp
            .update(cx, |server, cx| server.serve(stream, cx));
    }

    /// Shows the main window, opening it if it is closed, then the chat
    /// `with`, if given.
    pub(crate) fn show(&mut self, with: Option<&ChatId>, cx: &mut Context<Self>) {
        let shown = self.window.and_then(|window| {
            window
                .update(cx, |_, window, _| window.activate_window())
                .ok()
                .map(|()| window)
        });
        let window = match shown {
            Some(window) => window,
            None => match self.open(cx) {
                Ok(window) => window,
                Err(error) => {
                    tracing::error!(?error, "could not open the main window");
                    return;
                }
            },
        };
        if let Some(chat) = with {
            let _ = window.update(cx, |root, _, cx| root.open_notified(chat, cx));
        }
    }

    fn open(&mut self, cx: &mut Context<Self>) -> anyhow::Result<WindowHandle<Root>> {
        let features = self
            .features(self.active)
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("the account shown is gone"))?;
        let options = main_window_options(self.shared.layout.read(cx), cx);
        #[cfg(target_os = "linux")]
        let filling = options.window_bounds;
        // The splash belongs to the start; a window reopened from the tray
        // shows right away, as natizap was open all along.
        let opening = !self.shown;
        let window = cx.open_window(options, |window, cx| {
            cx.new(|cx| Root::new(features, window, cx, opening))
        })?;
        // GPUI asks for these before the window is mapped, and an X11 window
        // manager does not hear of a window it does not have yet. On Wayland
        // asking again changes nothing.
        #[cfg(target_os = "linux")]
        window.update(cx, |_, window, _| match filling {
            Some(WindowBounds::Maximized(_)) if !window.is_maximized() => window.zoom_window(),
            Some(WindowBounds::Fullscreen(_)) if !window.is_fullscreen() => {
                window.toggle_fullscreen();
            }
            _ => {}
        })?;
        self.shown = true;
        self.window = Some(window);
        Ok(window)
    }

    /// Puts natizap in the tray, to be opened again or quit from there while
    /// its window is closed.
    pub(crate) fn start_tray(&self, cx: &mut Context<Self>) {
        let themes = self.shared.themes.clone();
        let starting = Tray::start(themes.read(cx).theme(), cx);
        cx.spawn(async move |shell, cx| {
            let tray = match starting.await {
                Ok(tray) => tray,
                Err(error) => {
                    tracing::warn!(%error, "no tray icon; opening natizap again shows its window");
                    return;
                }
            };
            let _ = shell.update(cx, |shell, cx| {
                cx.subscribe(&tray, |shell, _, action: &TrayAction, cx| match action {
                    TrayAction::Open => shell.show(None, cx),
                    TrayAction::Quit => cx.quit(),
                })
                .detach();
                let drawn = tray.clone();
                cx.subscribe(&themes, move |_, _, ThemeChosen(theme), cx| {
                    drawn.update(cx, |tray, cx| tray.set_theme(*theme, cx));
                })
                .detach();
                shell.tray = Some(tray);
            });
        })
        .detach();
    }

    /// Keeps natizap's icon in the desktop's launcher, and so in the dock,
    /// drawn in the theme in use.
    #[cfg(target_os = "linux")]
    pub(crate) fn start_launcher(
        &self,
        launcher: natizap_launcher::Launcher,
        cx: &mut Context<Self>,
    ) {
        let themes = self.shared.themes.clone();
        launcher.show(themes.read(cx).theme(), cx);
        cx.subscribe(&themes, move |_, _, ThemeChosen(theme), cx| {
            launcher.show(*theme, cx);
        })
        .detach();
    }

    /// The window went: with it, whatever the user was looking at, so
    /// every message notifies again.
    fn window_closed(&mut self, closed: WindowId, cx: &mut App) {
        if self.window.map(|window| window.window_id()) != Some(closed) {
            return;
        }
        self.window = None;
        // Closed to the tray is away, for the lock as for a window in the
        // background.
        self.shared
            .lock
            .update(cx, |lock, cx| lock.set_window_active(false, cx));
        if let Some(features) = self.features(self.active) {
            off_screen(features, cx);
        }
    }
}

/// Nothing of the account of `features` is on screen any more: its
/// messages notify again, here and on its phone.
fn off_screen(features: &Features, cx: &mut App) {
    features.notifier.update(cx, |notifier, _| {
        notifier.set_focused(false);
        notifier.set_open(HashSet::new());
    });
    features
        .protocol
        .update(cx, |protocol, _| protocol.set_in_use(false));
}
