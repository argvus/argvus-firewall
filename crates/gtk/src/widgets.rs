//! Small widget builders and the style the shared picker frame does not have.

use argvus_firewall_core::app::Tone;
use argvus_theme::Theme;
use gtk::prelude::*;

const EXTRA_CSS: &str = "
  .argvus-picker .firewall-sidebar { padding-right: 12px; }
  .argvus-picker .firewall-page { padding-left: 16px; }
  .argvus-picker .firewall-sidebar list row:not(:selected) { border-bottom-color: transparent; }
  .argvus-picker .firewall-sidebar list row { padding: 8px 10px; }
  .argvus-picker .firewall-heading { font-size: 20px; font-weight: bold; }
  .argvus-picker .firewall-value { font-weight: bold; }
  .argvus-picker row.firewall-info .row-title { font-weight: normal; }
  .argvus-picker row.firewall-disabled .row-title { opacity: .5; }
  .argvus-picker .firewall-code { font-family: monospace; font-size: 13px; }
  .argvus-picker .firewall-countdown { font-size: 40px; font-weight: bold; }
  .argvus-picker button { padding: 6px 16px; border: 1px solid alpha(currentColor, .4); border-radius: 4px; background: none; box-shadow: none; color: inherit; text-shadow: none; }
  .argvus-picker button:hover { background: alpha(currentColor, .1); }
  .argvus-picker button:focus-visible { outline: 2px solid currentColor; outline-offset: 1px; }
  .argvus-picker button:disabled { opacity: .4; }
  .argvus-picker button.firewall-icon { padding: 4px; border-color: transparent; }
  .argvus-picker .firewall-form-label { font-weight: bold; }
";

/// CSS class of a tone; `Normal` and `Muted` differ in opacity only.
pub fn tone_class(tone: Tone) -> &'static str {
  match tone {
    Tone::Normal => "firewall-normal",
    Tone::Good => "firewall-good",
    Tone::Warning => "firewall-warning",
    Tone::Bad => "firewall-bad",
    Tone::Muted => "firewall-muted",
  }
}

pub fn install_css(window: &gtk::Window) {
  let provider = gtk::CssProvider::new();
  // Every color comes from the theme, which has a light and a dark variant.
  let theme = Theme::load();
  provider.load_from_string(&format!(
    "{EXTRA_CSS}
  .argvus-picker .firewall-good {{ color: {good}; }}
  .argvus-picker .firewall-warning, .argvus-picker .firewall-warning .row-title {{ color: {warning}; }}
  .argvus-picker .firewall-bad {{ color: {bad}; }}
  .argvus-picker .firewall-muted, .argvus-picker .firewall-muted .row-title {{ color: {muted}; }}
  .argvus-picker button.firewall-primary, .argvus-picker button.firewall-option:checked {{ background: {accent}; color: {background}; border-color: {accent}; font-weight: bold; }}
  .argvus-picker switch {{ background: alpha(currentColor, .2); border: none; box-shadow: none; }}
  .argvus-picker switch:checked {{ background: {accent}; }}",
    good = theme.success,
    warning = theme.warning,
    bad = theme.error,
    muted = theme.muted,
    accent = theme.accent,
    background = theme.background,
  ));
  gtk::style_context_add_provider_for_display(
    &WidgetExt::display(window),
    &provider,
    gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
  );
}

/// Lets dead keys build accented letters (´ + a → á) when no input method
/// runs: since GTK 4.20 the Wayland input context drops them.
pub fn compose_dead_keys(widget: &impl IsA<gtk::Editable>) {
  if let Some(text) = widget.delegate().and_downcast::<gtk::Text>() {
    text.set_im_module(Some("gtk-im-context-simple"));
  }
}

/// A wrapping label at the start of its line.
pub fn label(text: &str, class: &str) -> gtk::Label {
  gtk::Label::builder()
    .label(text)
    .xalign(0.0)
    .wrap(true)
    .css_classes([class])
    .build()
}

pub fn button(text: &str, is_primary: bool, run: impl Fn() + 'static) -> gtk::Button {
  let button = gtk::Button::with_label(text);
  if is_primary {
    button.add_css_class("firewall-primary");
  }
  button.connect_clicked(move |_| run());
  button
}

pub fn icon_button(icon: &str, tooltip: &str, run: impl Fn() + 'static) -> gtk::Button {
  let button = gtk::Button::builder()
    .icon_name(icon)
    .valign(gtk::Align::Center)
    // The same action has a key.
    .focusable(false)
    .tooltip_text(tooltip)
    .css_classes(["firewall-icon"])
    .build();
  button.update_property(&[gtk::accessible::Property::Label(tooltip)]);
  button.connect_clicked(move |_| run());
  button
}

pub fn clear(holder: &gtk::Box) {
  while let Some(child) = holder.first_child() {
    holder.remove(&child);
  }
}
