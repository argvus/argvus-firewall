//! The `firewall` catalogs pass `argvus i18n validate`, and every key the code
//! uses is in the English catalog.

use std::path::Path;

const CATALOGS: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../../packaging/archlinux/src/usr/share/argvus/i18n"
);
/// The locale descriptions (`locale.json`) belong to the `argvus` package, so
/// they are read from the workspace next to this one.
const ARGVUS_LOCALES: &str = concat!(
  env!("CARGO_MANIFEST_DIR"),
  "/../../../argvus/resources/locales"
);

#[test]
fn every_locale_has_every_key_of_the_english_catalog() {
  let root = tempfile::tempdir().expect("temporary directory");
  let mut locales = 0;
  for entry in std::fs::read_dir(CATALOGS).expect("catalog directory") {
    let locale = entry.expect("catalog entry").file_name();
    let target = root.path().join(&locale);
    std::fs::create_dir(&target).expect("locale directory");
    std::fs::copy(
      Path::new(ARGVUS_LOCALES).join(&locale).join("locale.json"),
      target.join("locale.json"),
    )
    .expect("an ARGVUS locale for every catalog");
    std::fs::copy(
      Path::new(CATALOGS).join(&locale).join("firewall.json"),
      target.join("firewall.json"),
    )
    .expect("firewall.json");
    locales += 1;
  }
  // Every locale ARGVUS offers, and no other.
  let offered = std::fs::read_dir(ARGVUS_LOCALES)
    .expect("ARGVUS locales")
    .filter(|entry| entry.as_ref().is_ok_and(|entry| entry.path().is_dir()))
    .count();
  assert_eq!(locales, offered);
  assert_eq!(argvus_i18n::validate_catalogs(root.path(), None), Ok(()));
}

/// Prefixes of the `firewall` keys; a quoted string with one of them in the
/// sources is a key that the English catalog must define.
const KEY_PREFIXES: [&str; 26] = [
  "action.",
  "advanced.",
  "app.",
  "blocked.",
  "boot",
  "cli.",
  "dialog.",
  "discard.",
  "error.",
  "exposure.",
  "form.",
  "hint.",
  "import.",
  "incoming.",
  "listening.",
  "nat.",
  "notice.",
  "overview.",
  "page.",
  "pending.",
  "power",
  "profile.",
  "protection.",
  "rules.",
  "source.",
  "warning.",
];

/// Names of files, which look like keys.
const FILES: [&str; 2] = ["rules.fw", "rules.fw.pacsave"];

#[test]
fn every_key_used_in_the_sources_is_in_the_english_catalog() {
  let english: serde_json::Map<String, serde_json::Value> = serde_json::from_str(
    &std::fs::read_to_string(Path::new(CATALOGS).join("en-US/firewall.json")).expect("en-US"),
  )
  .expect("valid JSON");
  let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
  let mut sources = Vec::new();
  collect_sources(&crates, &mut sources);
  let mut missing = Vec::new();
  let mut used = 0;
  for source in sources {
    let text = std::fs::read_to_string(&source).expect("source file");
    // Odd segments between double quotes are string contents.
    for literal in text.split('"').skip(1).step_by(2) {
      let is_key = KEY_PREFIXES
        .iter()
        .any(|prefix| literal.starts_with(prefix))
        && literal
          .chars()
          .all(|character| character.is_ascii_lowercase() || character == '_' || character == '.');
      if !is_key || literal.ends_with('.') || FILES.contains(&literal) {
        continue;
      }
      used += 1;
      if !english.contains_key(literal) {
        missing.push(format!("{}: {literal}", source.display()));
      }
    }
  }
  assert!(used > 100, "the key scan found only {used} keys");
  assert!(
    missing.is_empty(),
    "keys missing in en-US/firewall.json:\n{}",
    missing.join("\n")
  );
}

fn collect_sources(directory: &Path, sources: &mut Vec<std::path::PathBuf>) {
  for entry in std::fs::read_dir(directory).expect("directory") {
    let path = entry.expect("entry").path();
    if path.is_dir() {
      collect_sources(&path, sources);
    } else if path.extension().is_some_and(|extension| extension == "rs") {
      sources.push(path);
    }
  }
}
