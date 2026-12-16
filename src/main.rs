mod app;
mod config;
mod table;
mod ui;

use anyhow::{Result, ensure};
use clap::Parser;
use config::{Cli, Config};
use kijanka::{model::clean, preview::Preview};
use ratatui::crossterm::{
    event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
    execute,
};
use std::{
    io::{self, IsTerminal, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

fn run() -> Result<()> {
    kijanka::video_policy::dispatch_helper()?;
    if std::env::args_os()
        .nth(1)
        .is_some_and(|s| s == "--internal-check-inputs")
    {
        // SAFETY: startup, before threads or signal handlers.
        let _video = unsafe { kijanka::video_policy::install()? };
        return kijanka::scan::check_worker();
    }
    let args = Cli::parse();
    let config = Config::load(&args)?;
    ensure!(
        io::stdin().is_terminal() && io::stdout().is_terminal(),
        "Interactive terminal required; use ssh -t for a remote command"
    );
    // SAFETY: argument/config parsing is synchronous. Install before
    // registering signal handlers, probing the terminal or spawning workers.
    let _video = unsafe { kijanka::video_policy::install()? };
    let interrupted = Arc::new(AtomicBool::new(false));
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    for signal in [SIGTERM, SIGHUP, SIGINT] {
        signal_hook::flag::register(signal, interrupted.clone())?;
    }
    let mut preview = Preview::new(
        args.protocol
            .as_deref()
            .unwrap_or(&config.settings.protocol),
    );
    let mut app = app::App::new(config, args.scan);
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = execute!(io::stdout(), DisableBracketedPaste);
            let _ = ratatui::try_restore();
        }
    }
    let restore = Restore;
    // Terminal::drop calls eprintln! if it can't show a hidden cursor.
    // After an SSH hangup stderr can be the same dead PTY; that panics
    // again inside Ratatui's panic hook. Handle cursor errors fallibly on
    // every exit, including a failed draw. There is only one TUI per process.
    struct Screen(Option<ratatui::DefaultTerminal>);
    impl Drop for Screen {
        fn drop(&mut self) {
            if let Some(mut term) = self.0.take()
                && term.show_cursor().is_err()
            {
                // Don't retry in Drop on a lost terminal. These final frame
                // buffers will be reclaimed at process exit.
                std::mem::forget(term);
            }
        }
    }
    let mut screen = Screen(Some(ratatui::try_init()?));
    let term = screen.0.as_mut().unwrap();
    execute!(io::stdout(), EnableBracketedPaste)?;
    // Crossterm's Unix reader can spin on EOF after a PTY hangup. Keep it
    // off the owner of the cancellation flags and terminal restoration. The
    // bounded reader is process-scoped; never wait for input to join on exit.
    let (keys, input) = crossbeam_channel::bounded(16);
    std::thread::Builder::new()
        .name("terminal-input".into())
        .spawn(move || {
            loop {
                let event = event::read();
                let failed = event.is_err();
                if keys.send(event).is_err() || failed {
                    break;
                }
            }
        })?;
    let mut redraw = true;
    while !app.done {
        if interrupted.load(Ordering::Relaxed) {
            app.interrupt();
            break;
        }
        redraw |= app.tick();
        if app.done {
            break;
        }
        redraw |= preview.changed();
        if redraw {
            term.draw(|frame| ui::render(frame, &mut app, &mut preview))?;
            redraw = app.after_draw();
        }
        match input.recv_timeout(Duration::from_millis(32)) {
            Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
            Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                anyhow::bail!("Terminal input stopped")
            }
            Ok(event) => match event? {
                Event::Key(k)
                    if k.kind == KeyEventKind::Press && !interrupted.load(Ordering::Relaxed) =>
                {
                    app.key(k);
                    redraw = true;
                }
                Event::Resize(..) => {
                    preview.hide();
                    // Fullscreen draw autoresizes and clears the viewport.
                    // clear() would compete with the reader for a cursor reply.
                    redraw = true;
                }
                Event::Paste(s) => {
                    app.paste(&s);
                    redraw = true;
                }
                _ => (),
            },
        }
    }
    drop(screen);
    drop(restore);
    if app.config.warning.is_none() && !interrupted.load(Ordering::Relaxed) {
        // Interactive saves have drained. Keep the final working-setup
        // write off the event loop too, and propagate any failure to stderr.
        let mut config = app.config.clone();
        std::thread::Builder::new()
            .name("save-on-exit".into())
            .spawn(move || config.persist())?
            .join()
            .map_err(|_| anyhow::anyhow!("Settings worker failed"))??;
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        let _ = writeln!(io::stderr(), "kijanka: {}", clean(&format!("{e:#}")));
        std::process::exit(1)
    }
}
