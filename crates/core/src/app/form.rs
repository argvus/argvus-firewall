//! The form of one rule, as the texts and options a person edits.

use crate::error::Invalid;
use crate::model::{Action, PortRange, Protocol, Rule, Source, join, parse_networks, parse_ports};
use crate::texts::Texts;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldId {
  Name,
  Action,
  From,
  Networks,
  Protocol,
  Ports,
  Interface,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FieldValue {
  Text(String),
  Choice {
    options: Vec<String>,
    selected: usize,
  },
}

/// A field as an interface shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
  pub id: FieldId,
  pub label: String,
  pub hint: String,
  pub value: FieldValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum From {
  Local,
  Anyone,
  Networks,
}

const ACTIONS: [Action; 2] = [Action::Allow, Action::Block];
const PROTOCOLS: [Protocol; 3] = [Protocol::Tcp, Protocol::Udp, Protocol::Both];
const FROMS: [From; 3] = [From::Local, From::Anyone, From::Networks];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleForm {
  id: u32,
  enabled: bool,
  name: String,
  action: Action,
  from: From,
  networks: String,
  protocol: Protocol,
  ports: String,
  interface: String,
  /// Why the rule cannot be saved, already translated.
  pub error: Option<String>,
}

impl RuleForm {
  pub fn empty(id: u32) -> Self {
    Self {
      id,
      enabled: true,
      name: String::new(),
      action: Action::Allow,
      from: From::Local,
      networks: String::new(),
      protocol: Protocol::Tcp,
      ports: String::new(),
      interface: String::new(),
      error: None,
    }
  }

  pub fn edit(rule: &Rule) -> Self {
    let (from, networks) = match &rule.from {
      Source::Anyone => (From::Anyone, String::new()),
      Source::LocalNetwork => (From::Local, String::new()),
      Source::Networks(networks) => (From::Networks, join(networks)),
    };
    Self {
      enabled: rule.enabled,
      name: rule.name.clone(),
      action: rule.action,
      from,
      networks,
      protocol: rule.protocol,
      ports: join(&rule.ports),
      interface: rule.interface.clone().unwrap_or_default(),
      ..Self::empty(rule.id)
    }
  }

  /// A new rule that opens one port.
  pub fn allow(id: u32, name: String, protocol: Protocol, port: u16, from: Source) -> Self {
    Self::edit(&Rule {
      id,
      name,
      enabled: true,
      action: Action::Allow,
      protocol,
      ports: PortRange::single(port).into_iter().collect(),
      from,
      interface: None,
    })
  }

  /// The fields in order. The networks show only when they are used.
  pub fn fields(&self, texts: &Texts) -> Vec<Field> {
    let field = |id, key: &str, value| Field {
      id,
      label: texts.tr(&format!("form.{key}")),
      hint: texts.tr(&format!("form.{key}_hint")),
      value,
    };
    let text = |text: &String| FieldValue::Text(text.clone());
    let mut fields = vec![
      field(FieldId::Name, "name", text(&self.name)),
      field(
        FieldId::Action,
        "action",
        choice(&ACTIONS, self.action, |action| {
          crate::summary::action(texts, action)
        }),
      ),
      field(
        FieldId::From,
        "from",
        choice(&FROMS, self.from, |from| {
          texts.tr(match from {
            From::Local => "source.local",
            From::Anyone => "source.anyone",
            From::Networks => "source.networks",
          })
        }),
      ),
    ];
    if self.from == From::Networks {
      fields.push(field(FieldId::Networks, "networks", text(&self.networks)));
    }
    fields.extend([
      field(
        FieldId::Protocol,
        "protocol",
        choice(&PROTOCOLS, self.protocol, |protocol| {
          protocol.label().to_owned()
        }),
      ),
      field(FieldId::Ports, "ports", text(&self.ports)),
      field(FieldId::Interface, "interface", text(&self.interface)),
    ]);
    fields
  }

  pub fn set_text(&mut self, field: FieldId, text: &str) {
    let target = match field {
      FieldId::Name => &mut self.name,
      FieldId::Networks => &mut self.networks,
      FieldId::Ports => &mut self.ports,
      FieldId::Interface => &mut self.interface,
      FieldId::Action | FieldId::From | FieldId::Protocol => return,
    };
    if target != text {
      text.clone_into(target);
      self.error = None;
    }
  }

  pub fn select(&mut self, field: FieldId, index: usize) {
    match field {
      FieldId::Action => pick(&mut self.action, &ACTIONS, index),
      FieldId::From => pick(&mut self.from, &FROMS, index),
      FieldId::Protocol => pick(&mut self.protocol, &PROTOCOLS, index),
      FieldId::Name | FieldId::Networks | FieldId::Ports | FieldId::Interface => {}
    }
  }

  pub fn build(&self) -> Result<Rule, Invalid> {
    let ports = parse_ports(&self.ports)?;
    let name = match self.name.trim() {
      // The ports describe it well enough.
      "" if !ports.is_empty() => format!("{} {}", self.protocol.label(), join(&ports)),
      name => name.to_owned(),
    };
    let interface = self.interface.trim();
    let rule = Rule {
      id: self.id,
      name,
      enabled: self.enabled,
      action: self.action,
      protocol: self.protocol,
      ports,
      from: match self.from {
        From::Local => Source::LocalNetwork,
        From::Anyone => Source::Anyone,
        From::Networks => Source::Networks(parse_networks(&self.networks)?),
      },
      interface: (!interface.is_empty()).then(|| interface.to_owned()),
    };
    rule.validate()?;
    Ok(rule)
  }
}

fn choice<T: Copy + PartialEq>(
  options: &[T],
  selected: T,
  label: impl Fn(T) -> String,
) -> FieldValue {
  FieldValue::Choice {
    selected: options
      .iter()
      .position(|option| *option == selected)
      .unwrap_or_default(),
    options: options.iter().map(|option| label(*option)).collect(),
  }
}

fn pick<T: Copy>(target: &mut T, options: &[T], index: usize) {
  if let Some(option) = options.get(index) {
    *target = *option;
  }
}
