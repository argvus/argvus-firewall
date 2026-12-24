//! Terminal interface of ARGVUS Firewall. The state and its rules are in
//! `argvus_firewall_core::app`; this crate draws them and maps keys.

mod draw;
mod view;

pub use view::View;

use argvus_firewall_core::app::App;
use argvus_theme::{LiveTheme, Theme};
use argvus_tui::terminal::{TerminalGuard, install_panic_hook};
use crossterm::event::{self, Event, KeyEventKind};
use std::time::{Duration, Instant};

/// How long the loop waits for a key before it looks for finished work.
const TICK: Duration = Duration::from_millis(100);
/// How often the theme files are checked, and the countdown is drawn.
const SLOW_TICK: Duration = Duration::from_millis(500);

/// Runs until the user quits.
pub fn run(app: App) -> std::io::Result<()> {
  let mut view = View::new(app);
  let mut theme = LiveTheme::default();
  install_panic_hook();
  // Messages would be printed over the page; errors show in the status line.
  let log_level = log::max_level();
  log::set_max_level(log::LevelFilter::Off);
  let result = run_loop(&mut view, &mut theme);
  log::set_max_level(log_level);
  result
}

fn run_loop(view: &mut View, theme: &mut LiveTheme) -> std::io::Result<()> {
  let mut guard = TerminalGuard::new()?;
  let mut needs_redraw = true;
  let mut last_slow_tick = Instant::now();
  while !view.app.should_quit {
    needs_redraw |= view.poll();
    if last_slow_tick.elapsed() >= SLOW_TICK {
      last_slow_tick = Instant::now();
      needs_redraw |= theme.refresh() | view.is_counting_down();
    }
    if needs_redraw {
      guard
        .terminal_mut()
        .draw(|frame| draw::draw(frame, view, theme))?;
      needs_redraw = false;
    }
    if !event::poll(TICK)? {
      continue;
    }
    match event::read()? {
      Event::Key(key) if key.kind != KeyEventKind::Release => view.key(key),
      Event::Paste(text) => view.paste(&text),
      Event::Mouse(mouse) => view.mouse(mouse),
      Event::Resize(..) => {}
      _ => continue,
    }
    needs_redraw = true;
  }
  Ok(())
}

/// Draws one frame into a test terminal.
#[doc(hidden)]
pub fn draw_for_test(frame: &mut ratatui::Frame, view: &View, theme: &Theme) {
  draw::draw(frame, view, theme);
}
