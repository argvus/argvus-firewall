//! Reading and writing `firewall.toml`.

use crate::model::{CONFIG_VERSION, Firewall};
use crate::{Error, Result, atomic};
use std::path::Path;

const HEADER: &str = "\
# ARGVUS Firewall. Edit it with `argvus firewall`. To write it by hand, edit a
# copy and run `argvus firewall apply FILE`. Rules are read in order: the first match decides.
";

/// Reads a validated configuration from its text.
pub fn parse(text: &str, path: &Path) -> Result<Firewall> {
  let invalid = |detail: String| Error::Config {
    path: path.to_owned(),
    detail,
  };
  // The version comes first: a newer file may have fields unknown here.
  let table: toml::Table = text
    .parse()
    .map_err(|error: toml::de::Error| invalid(error.message().to_owned()))?;
  let version = table
    .get("version")
    .and_then(toml::Value::as_integer)
    .and_then(|version| u32::try_from(version).ok())
    .ok_or_else(|| invalid("missing version".to_owned()))?;
  if version > CONFIG_VERSION {
    return Err(Error::NewerVersion {
      found: version,
      supported: CONFIG_VERSION,
    });
  }
  let firewall: Firewall =
    toml::from_str(text).map_err(|error| invalid(error.message().to_owned()))?;
  firewall.validate()?;
  Ok(firewall)
}

/// Reads `path`; `None` when it does not exist.
pub fn load(path: &Path) -> Result<Option<Firewall>> {
  match std::fs::read_to_string(path) {
    Ok(text) => parse(&text, path).map(Some),
    Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
    Err(error) => Err(Error::io("read", path, error)),
  }
}

pub fn render(firewall: &Firewall) -> Result<String> {
  firewall.validate()?;
  let body = toml::to_string(firewall).map_err(|error| Error::Helper(error.to_string()))?;
  Ok(format!("{HEADER}{body}"))
}

pub fn save(firewall: &Firewall, path: &Path) -> Result<()> {
  atomic::write(path, &render(firewall)?).map_err(|error| Error::io("write", path, error))
}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::{Source, sample_rule};

  #[test]
  fn a_saved_configuration_loads_back() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("firewall.toml");
    assert_eq!(load(&path).unwrap(), None);
    let mut firewall = Firewall::default();
    firewall.nat.wan = Some("eno1".into());
    let mut on_interface = sample_rule(3, "5000-5010", Source::LocalNetwork);
    on_interface.interface = Some("virbr*".into());
    firewall.rules = vec![
      sample_rule(1, "80, 443", Source::Anyone),
      sample_rule(
        2,
        "22",
        Source::Networks(vec!["192.168.0.5/24".parse().unwrap()]),
      ),
      on_interface,
    ];
    save(&firewall, &path).unwrap();
    assert_eq!(load(&path).unwrap(), Some(firewall));
  }

  #[test]
  fn missing_fields_have_defaults_and_unknown_ones_are_refused() {
    let path = Path::new("test");
    assert_eq!(parse("version = 1", path).unwrap(), Firewall::default());
    assert!(parse("version = 1\nbackendd = \"nftables\"", path).is_err());
    assert!(parse("", path).is_err());
    assert!(matches!(
      parse("version = 2\nnew = 1", path),
      Err(Error::NewerVersion { found: 2, .. })
    ));
  }
}
