//! Work that blocks, each piece in its own thread.

use crate::blocked::{self, Blocked};
use crate::client::{Client, Decision, Outcome, PendingChange};
use crate::listening::{self, Listener};
use crate::protocol::{Request, Status};
use crate::{Error, Result};
use std::sync::mpsc::{self, Receiver, Sender};

pub enum Reply {
  Status(Result<Status>),
  Listeners(Vec<Listener>),
  Blocked(Result<Vec<Blocked>>),
  Sent(Result<Outcome>),
  Decided(Result<Decision, Error>),
}

pub struct Worker {
  client: Client,
  sender: Sender<Reply>,
  replies: Receiver<Reply>,
}

impl Worker {
  pub fn new(client: Client) -> Self {
    let (sender, replies) = mpsc::channel();
    Self {
      client,
      sender,
      replies,
    }
  }

  pub fn try_reply(&self) -> Option<Reply> {
    self.replies.try_recv().ok()
  }

  fn run(&self, work: impl FnOnce(&Client) -> Reply + Send + 'static) {
    let (client, sender) = (self.client.clone(), self.sender.clone());
    std::thread::spawn(move || {
      // Nobody receives it when the program is closing. A pending change in
      // it is then dropped, which reverts the rules.
      let _ = sender.send(work(&client));
    });
  }

  pub fn status(&self) {
    self.run(|client| Reply::Status(client.status()));
  }

  pub fn listeners(&self) {
    self.run(|_| Reply::Listeners(listening::list()));
  }

  pub fn blocked(&self) {
    self.run(|_| Reply::Blocked(blocked::recent()));
  }

  pub fn send(&self, request: Request) {
    self.run(move |client| Reply::Sent(client.send(&request)));
  }

  pub fn answer(&self, change: PendingChange, keep: bool) {
    self.run(move |_| Reply::Decided(if keep { change.keep() } else { change.revert() }));
  }
}
