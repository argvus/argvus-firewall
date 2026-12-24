//! GTK 4 window of ARGVUS Firewall, in the shared ARGVUS picker frame. The
//! state and its rules are in `argvus_firewall_core::app`; this crate builds
//! widgets and passes keys and clicks on.

mod dialogs;
mod widgets;
mod window;

use argvus_firewall_core::APPLICATION_ID;
use argvus_firewall_core::app::App;
use argvus_firewall_core::client::Client;
use argvus_firewall_core::texts::Texts;
use gtk::glib;
use gtk::prelude::*;
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

/// Opens the window and returns when it closes. A second launch raises the
/// open window.
pub fn run() -> ExitCode {
  let application = gtk::Application::builder()
    .application_id(APPLICATION_ID)
    .build();
  // The handlers of the window hold weak references; this keeps it alive for
  // as long as the application runs.
  let open = Rc::new(RefCell::new(None));
  application.connect_activate(move |application| {
    if let Some(window) = application.active_window() {
      window.present();
      return;
    }
    let texts = Texts::load();
    if texts.is_right_to_left() {
      gtk::Widget::set_default_direction(gtk::TextDirection::Rtl);
    }
    let app = App::new(texts, Client::from_environment());
    *open.borrow_mut() = Some(window::Ui::open(application, app));
  });
  if application.run_with_args::<&str>(&[]) == glib::ExitCode::SUCCESS {
    ExitCode::SUCCESS
  } else {
    ExitCode::FAILURE
  }
}
