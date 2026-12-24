//! Every page and dialog, driven by keys and drawn into a test terminal.

use argvus_firewall_core::app::{App, Page, RowId};
use argvus_firewall_core::client::Client;
use argvus_firewall_core::texts::Texts;
use argvus_firewall_tui::{View, draw_for_test};
use argvus_theme::Theme;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use std::time::{Duration, Instant};

const HELPER: &str = r#"if [ "$1" = status ]; then echo '{"running":"on","backend":"nftables","starts_at_boot":true}'; exit; fi
read request; echo '{"event":"pending","seconds":30}'; read answer
case "$answer" in *keep*) echo '{"event":"done"}';; *) echo '{"event":"reverted"}';; esac
"#;

fn view(directory: &std::path::Path) -> View {
  let helper = directory.join("helper");
  std::fs::write(&helper, HELPER).unwrap();
  let client = Client::with_helper(["sh".as_ref(), helper.as_os_str()], directory);
  let mut view = View::new(App::new(Texts::for_locale("pt-BR"), client));
  wait_until(&mut view, |view| view.app.status.is_some());
  view
}

fn wait_until(view: &mut View, done: impl Fn(&View) -> bool) {
  let deadline = Instant::now() + Duration::from_secs(10);
  while !done(view) {
    assert!(
      Instant::now() < deadline,
      "timed out: {:?}",
      view.app.notice
    );
    view.poll();
    std::thread::sleep(Duration::from_millis(5));
  }
}

fn press(view: &mut View, code: KeyCode) {
  view.key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn write(view: &mut View, text: &str) {
  for character in text.chars() {
    press(view, KeyCode::Char(character));
  }
}

fn screen(view: &View, width: u16, height: u16) -> String {
  let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
  let theme = Theme::load_for_theme_name("argvus-dark");
  terminal
    .draw(|frame| draw_for_test(frame, view, &theme))
    .unwrap();
  let buffer = terminal.backend().buffer();
  let text: String = buffer
    .content()
    .chunks(usize::from(width))
    .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>() + "\n")
    .collect();
  // Seen with `cargo test -- --nocapture`.
  println!("{text}");
  text
}

#[test]
fn a_rule_is_created_and_applied_with_the_keyboard() {
  let directory = tempfile::tempdir().unwrap();
  let mut view = view(directory.path());
  let overview = screen(&view, 100, 30);
  assert!(overview.contains("Ligado") && overview.contains("Bloquear"));

  press(&mut view, KeyCode::Char('n'));
  assert!(screen(&view, 100, 30).contains("KDE Connect"));
  press(&mut view, KeyCode::Enter);
  // The name, then down to the ports.
  press(&mut view, KeyCode::Enter);
  write(&mut view, "Servidor");
  assert!(screen(&view, 100, 30).contains("Servidor"));
  press(&mut view, KeyCode::Enter);
  for _ in 0..3 {
    press(&mut view, KeyCode::Down);
  }
  press(&mut view, KeyCode::Enter);
  write(&mut view, "80800");
  press(&mut view, KeyCode::Enter);
  view.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
  assert!(screen(&view, 100, 30).contains("entre 1 e 65535"));
  press(&mut view, KeyCode::Up);
  press(&mut view, KeyCode::Enter);
  press(&mut view, KeyCode::Backspace);
  press(&mut view, KeyCode::Enter);
  view.key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
  assert!(view.app.dialog.is_none());
  let rules = screen(&view, 100, 30);
  assert!(rules.contains("TCP 8080 · Rede local") && rules.contains("não aplicadas"));

  press(&mut view, KeyCode::Char('a'));
  wait_until(&mut view, |view| view.app.dialog.is_some());
  assert!(screen(&view, 100, 30).contains("Manter as novas regras?"));
  // Enter alone goes back: the safe answer has the focus.
  press(&mut view, KeyCode::Enter);
  wait_until(&mut view, |view| !view.app.is_busy());
  assert!(screen(&view, 100, 30).contains("regras anteriores voltaram"));
}

#[test]
fn rules_are_searched_moved_and_deleted() {
  let directory = tempfile::tempdir().unwrap();
  let mut view = view(directory.path());
  for service in 1..=3 {
    view.app.new_rule();
    view.app.choose(service);
    view.app.submit_form();
  }
  press(&mut view, KeyCode::Char('2'));
  press(&mut view, KeyCode::Char('J'));
  assert_eq!(view.app.draft.rules[1].name, "SSH");
  press(&mut view, KeyCode::Char(' '));
  assert!(!view.app.draft.rules[1].enabled);
  press(&mut view, KeyCode::Char('/'));
  write(&mut view, "samba");
  press(&mut view, KeyCode::Enter);
  assert!(!screen(&view, 100, 30).contains("SSH"));
  press(&mut view, KeyCode::Char('d'));
  press(&mut view, KeyCode::Char('y'));
  assert_eq!(view.app.draft.rules.len(), 2);
}

#[test]
fn every_page_fits_the_smallest_terminal_and_no_key_is_shown() {
  let directory = tempfile::tempdir().unwrap();
  let mut view = view(directory.path());
  for page in Page::ALL {
    view.app.show_page(page);
    for (width, height) in [(argvus_tui::MIN_WIDTH, argvus_tui::MIN_HEIGHT), (120, 40)] {
      let text = screen(&view, width, height);
      for prefix in ["page.", "protection.", "hint.", "advanced.", "nat."] {
        assert!(!text.contains(prefix), "{prefix} in {page:?}");
      }
    }
  }
  view.app.activate(&RowId::Preview);
  assert!(screen(&view, 100, 30).contains("table inet argvus_firewall"));
}
