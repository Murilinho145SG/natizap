//! Entry point of the `natizap` binary: opens the main window and wires the
//! feature crates together. `natizap headless` runs it without one, and
//! `natizap mcp` relays an agent to the natizap running.

// A Windows release opens without a console window behind it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod headless;
mod history;
mod i18n;
mod instance;
mod keys;
#[cfg(target_os = "macos")]
mod macos;
mod root;
mod shell;
mod stores;

use std::path::{Path, PathBuf};

use anyhow::Context as _;
use gpui::{
    App, AppContext as _, Bounds, Pixels, Size, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, px, size,
};
use natizap_calls::CallDesk;
use natizap_channels::ChannelBook;
use natizap_groups::CommunityBook;
use natizap_notifications::Notifier;
use natizap_profiles::ProfilePictures;
use natizap_themes::ThemeBook;
use natizap_ui::{
    Assets, Gallery, bind_hotkeys, bind_text_input_keys, load_fonts, titlebar_options,
};
use natizap_update::Updater;
use tracing_subscriber::EnvFilter;

use crate::instance::{Asked, Claim, Instance, ask_to_show, reach_mcp};
use crate::keys::{OpenComponents, Restart};
use crate::root::Features;
use crate::shell::Shell;
use crate::stores::Stores;

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        // Standard output is the MCP channel under `natizap mcp`.
        .with_writer(std::io::stderr)
        // A service's log, as `natizap headless` writes, shows colors'
        // escape codes as text.
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stderr()))
        .init();

    let data_dir = data_dir()?;
    let command = std::env::args_os().nth(1);
    if command.as_deref().is_some_and(|command| command == "mcp") {
        return serve_mcp(&data_dir);
    }
    let headless = command
        .as_deref()
        .is_some_and(|command| command == "headless");
    let instance = match Instance::claim(&data_dir).context("could not claim the data folder")? {
        Claim::First(instance) => instance,
        Claim::Running if headless => {
            anyhow::bail!("natizap runs already from {}", data_dir.display())
        }
        Claim::Running => {
            if let Err(error) = ask_to_show(&data_dir) {
                tracing::warn!(%error, "natizap runs already but did not answer");
            }
            return Ok(());
        }
    };
    // Before any store opens: a restore chosen last run takes their place.
    match natizap_backup::finish_restore(&data_dir) {
        Ok(true) => tracing::info!("restored the backup chosen"),
        Ok(false) => {}
        Err(error) => tracing::error!(%error, "could not finish restoring a backup"),
    }
    let asked = instance.listen();
    // Read now: a rebuild replaces the file, and the path the running
    // process reports for it afterwards no longer opens.
    let executable = std::env::current_exe().context("could not find natizap's executable")?;
    if headless {
        headless::run(data_dir, executable, asked);
        return Ok(());
    }
    let app = gpui_platform::application()
        .with_assets(Assets)
        .with_restart_arguments(std::env::args_os().skip(1).collect());
    // macOS asks this of the running natizap when its Dock icon is clicked.
    let (reopen, reopened) = async_channel::unbounded();
    app.on_reopen(move |_| {
        // Heard for as long as natizap runs.
        let _ = reopen.try_send(());
    });
    app.run(move |cx: &mut App| {
        gpui_tokio::init(cx);
        // Names natizap in the system's notifications.
        cx.set_app_identity("natizap", "natizap");
        bind_text_input_keys(cx);
        cx.set_restart_path(executable.clone());
        cx.on_action(|_: &Restart, cx| cx.restart());
        cx.on_action(|_: &OpenComponents, cx| {
            if let Err(error) = open_components_window(cx) {
                tracing::error!(?error, "could not open the components window");
            }
        });
        #[cfg(target_os = "macos")]
        macos::add_menu(cx);
        if let Err(error) = load_fonts(cx) {
            // System fonts still render every screen, just less consistently.
            tracing::error!(?error, "could not load the bundled fonts");
        }
        let features = features(&data_dir, &executable, cx);
        bind_hotkeys(&features.hotkeys, cx);
        CallDesk::answer_keys(&features.desk, cx);
        let shell = cx.new(|cx| Shell::new(features, cx));
        shell.update(cx, |shell, cx| {
            shell.show(None, cx);
            shell.start_tray(cx);
            #[cfg(target_os = "linux")]
            match natizap_launcher::Launcher::new(data_dir.join("icons")) {
                Ok(launcher) => shell.start_launcher(launcher, cx),
                Err(error) => tracing::warn!(%error, "the launcher keeps the package's icon"),
            }
        });
        let asking = shell.clone();
        let asked = asked.clone();
        cx.spawn(async move |cx| {
            while let Ok(ask) = asked.recv().await {
                asking.update(cx, |shell, cx| match ask {
                    Asked::Show => shell.show(None, cx),
                    Asked::Mcp(stream) => shell.serve_agent(stream, cx),
                });
            }
        })
        .detach();
        let reopening = shell.clone();
        let reopened = reopened.clone();
        cx.spawn(async move |cx| {
            while reopened.recv().await.is_ok() {
                reopening.update(cx, |shell, cx| shell.show(None, cx));
            }
        })
        .detach();
        cx.activate(true);
    });
    Ok(())
}

/// `natizap mcp`: an MCP server over standard input and output for AI
/// agents, served by the natizap already running from `data_dir`.
fn serve_mcp(data_dir: &Path) -> anyhow::Result<()> {
    let natizap = reach_mcp(data_dir).context("natizap is not running; open it, then try again")?;
    natizap_mcp::relay(&natizap).context("lost natizap")
}

/// A natizap window: drawn frame, transparent corners, centered.
fn window_options(title: &str, open: Size<Pixels>, min: Size<Pixels>, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, open, cx))),
        titlebar: Some(titlebar_options(title.to_owned())),
        app_id: Some("natizap".into()),
        window_decorations: Some(WindowDecorations::Client),
        // See-through only where natizap draws its own rounded frame: macOS
        // rounds and shadows the window itself.
        window_background: if cfg!(target_os = "macos") {
            WindowBackgroundAppearance::Opaque
        } else {
            WindowBackgroundAppearance::Transparent
        },
        window_min_size: Some(min),
        ..Default::default()
    }
}

fn open_components_window(cx: &mut App) -> anyhow::Result<()> {
    let options = window_options(
        "natizap components",
        size(px(760.0), px(820.0)),
        size(px(480.0), px(360.0)),
        cx,
    );
    cx.open_window(options, |_, cx| cx.new(|_| Gallery::default()))?;
    Ok(())
}

/// The main window: it comes and goes, the features stay.
fn main_window_options(cx: &App) -> WindowOptions {
    window_options(
        "natizap",
        size(px(1100.0), px(720.0)),
        size(px(720.0), px(480.0)),
        cx,
    )
}

/// Every feature, built once for the whole run.
fn features(data_dir: &Path, executable: &Path, cx: &mut App) -> Features {
    // First, so everything draws in the chosen theme from the start.
    let themes = cx.new(|cx| ThemeBook::new(data_dir, cx));
    i18n::follow(&themes, cx);
    let Stores {
        protocol,
        session,
        chats,
        messages,
        stickers,
        status,
        calls,
        calendar,
        mcp,
        backups,
    } = Stores::new(data_dir, executable, cx);
    let pictures =
        cx.new(|cx| ProfilePictures::new(protocol.clone(), data_dir.join("avatars"), cx));
    let notifier = cx.new(|cx| Notifier::new(&protocol, data_dir.join("notifications.conf"), cx));
    let updater = cx.new(|cx| Updater::new(executable, data_dir.join("updates"), cx));
    let channels =
        cx.new(|cx| ChannelBook::new(protocol.clone(), &data_dir.join("channels.db"), cx));
    let communities =
        cx.new(|cx| CommunityBook::new(protocol.clone(), &data_dir.join("communities.db"), cx));
    let desk = cx.new(|cx| {
        CallDesk::new(
            protocol.clone(),
            calls.clone(),
            data_dir.join("calls.conf"),
            cx,
        )
    });
    Features {
        hotkeys: keys::hotkeys(),
        session,
        chats,
        messages,
        pictures,
        protocol,
        notifier,
        stickers,
        updater,
        status,
        calls,
        calendar,
        channels,
        communities,
        desk,
        themes,
        mcp,
        backups,
    }
}

/// Where natizap keeps its local data: the platform's per-user data
/// directory (e.g. `~/.local/share/natizap` on Linux).
fn data_dir() -> anyhow::Result<PathBuf> {
    let dir = dirs::data_dir()
        .context("no per-user data directory on this platform")?
        .join("natizap");
    std::fs::create_dir_all(&dir).with_context(|| format!("could not create {}", dir.display()))?;
    Ok(dir)
}
