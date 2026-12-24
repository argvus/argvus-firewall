//! The shared behavior, with a script in place of the helper.

use super::*;
use crate::model::{Action, sample_rule};
use std::path::Path;

const STATUS: &str = r#"{"running":"on","backend":"nftables","starts_at_boot":true}"#;

/// A helper that is on and asks to confirm every request. A kept change is
/// not written, which these tests do not need.
fn app(directory: &Path) -> App {
  let script = format!(
    r#"if [ "$1" = status ]; then echo '{STATUS}'; exit; fi
read request; echo '{{"event":"pending","seconds":30}}'
read answer; case "$answer" in *keep*) echo '{{"event":"done"}}';; *) echo '{{"event":"reverted"}}';; esac
"#
  );
  let helper = directory.join("helper");
  std::fs::write(&helper, script).unwrap();
  App::new(
    Texts::for_locale("en-US"),
    Client::with_helper(["sh".as_ref(), helper.as_os_str()], directory),
  )
}

fn wait_until(app: &mut App, done: impl Fn(&App) -> bool) {
  let deadline = Instant::now() + Duration::from_secs(10);
  while !done(app) {
    assert!(Instant::now() < deadline, "timed out: {:?}", app.notice);
    app.poll();
    std::thread::sleep(Duration::from_millis(5));
  }
}

#[test]
fn a_new_rule_is_applied_and_confirmed() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  wait_until(&mut app, |app| app.status.is_some());
  app.show_page(Page::Rules);
  app.activate(&RowId::NewRule);
  app.choose(1);
  app.submit_form();
  assert_eq!(app.draft.rules[0].name, "SSH");
  assert_eq!(app.draft.rules[0].from, Source::LocalNetwork);
  assert!(app.has_changes());

  app.apply();
  assert!(app.is_busy());
  wait_until(&mut app, |app| app.dialog.is_some());
  assert!(app.seconds_left() > 25);
  app.cancel();
  wait_until(&mut app, |app| !app.is_busy());
  assert!(app.has_changes(), "a reverted draft can be corrected");

  app.apply();
  wait_until(&mut app, |app| app.dialog.is_some());
  app.answer_pending(true);
  wait_until(&mut app, |app| !app.is_busy());
  assert!(!app.notice.as_ref().unwrap().is_error);
}

#[test]
fn an_invalid_form_stays_open_with_the_reason() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  app.new_rule();
  app.choose(0);
  app.submit_form();
  assert!(app.form_mut().unwrap().error.is_some());
  let form = app.form_mut().unwrap();
  form.set_text(FieldId::Ports, "8080, 9000-9010");
  assert_eq!(form.error, None);
  form.select(FieldId::Action, 1);
  app.submit_form();
  assert_eq!(app.dialog, None);
  let rule = &app.draft.rules[0];
  assert_eq!(rule.name, "TCP 8080, 9000-9010");
  assert_eq!(rule.action, Action::Block);
}

#[test]
fn deleting_and_leaving_ask_first() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  app.draft.rules.push(sample_rule(7, "80", Source::Anyone));
  app.quit();
  assert!(!app.should_quit);
  app.cancel();
  app.delete_rule(7);
  app.accept();
  assert!(app.draft.rules.is_empty());
  app.quit();
  assert!(app.should_quit);
}

#[test]
fn a_filter_finds_rules_by_name_or_port() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  app.page = Page::Rules;
  app.draft.rules = vec![
    sample_rule(1, "8080", Source::Anyone),
    sample_rule(2, "22", Source::Anyone),
  ];
  app.search = "808".into();
  let ids: Vec<RowId> = app.rows().iter().map(|row| row.id).collect();
  assert_eq!(ids, [RowId::Rule(1), RowId::NewRule]);
}

#[test]
fn a_configuration_is_exported_and_imported() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  app.draft.rules.push(sample_rule(1, "80", Source::Anyone));
  let path = directory.path().join("export.toml");
  let path = path.to_str().unwrap();
  app.activate(&RowId::Export);
  app.submit_input(path);
  assert_eq!(app.dialog, None);
  app.activate(&RowId::Export);
  app.submit_input(path);
  assert!(app.dialog.is_some(), "an existing file is not replaced");
  app.draft.rules.clear();
  app.activate(&RowId::Import);
  app.submit_input(path);
  assert_eq!(app.draft.rules.len(), 1);
}

#[test]
fn sharing_the_connection_asks_for_the_interface() {
  let directory = tempfile::tempdir().unwrap();
  let mut app = app(directory.path());
  app.activate(&RowId::NatEnabled);
  app.submit_input("bad name");
  assert!(app.dialog.is_some());
  app.submit_input("eno1");
  app.activate(&RowId::NatEnabled);
  assert!(app.draft.nat.enabled);
  app.activate(&RowId::NatWan);
  app.submit_input("");
  assert!(!app.draft.nat.enabled);
}
