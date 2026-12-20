//! The [`Radio`] trait: what any back end (simulated or serial) must do.

use crate::command::{Command, Risk};
use crate::model::*;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RadioError {
    #[error("command is dangerous and needs a Confirmation: {0}")]
    NeedsConfirmation(String),
    #[error("radio answered N (parameter wrong or item empty) to {0}")]
    Rejected(String),
    #[error("radio did not recognise {0} (answered ?)")]
    Unknown(String),
    #[error("could not understand reply {reply:?} to {cmd}")]
    BadReply { cmd: String, reply: String },
    #[error("link error: {0}")]
    Link(String),
}

/// Proof that a person agreed to a dangerous action. Create it only from a UI confirmation
/// click, never automatically. Fields are private on purpose.
#[derive(Debug)]
pub struct Confirmation(());

impl Confirmation {
    /// Call this only after the user has explicitly confirmed this one action.
    pub fn user_confirmed() -> Self {
        Confirmation(())
    }
}

/// Typed replies. `Raw` is used for anything we have not modelled yet.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Id(String),
    Band(Band, BandState),
    Power(Band, Power),
    Volume(Band, u8),
    Squelch(Band, u8),
    Busy(Band, bool),
    SMeter(Band, u8),
    Tnc(u8),
    BandControl { control: Band, tx: Band },
    Ack,
    Raw(String),
}

pub trait Radio {
    /// Send one command. The default rule is enforced here: dangerous commands are refused
    /// unless a [`Confirmation`] is passed.
    fn execute(
        &mut self,
        cmd: &Command,
        confirm: Option<Confirmation>,
    ) -> Result<Reply, RadioError> {
        if cmd.risk() == Risk::Dangerous && confirm.is_none() {
            return Err(RadioError::NeedsConfirmation(cmd.encode()));
        }
        self.send(cmd)
    }

    /// Back ends implement this. It must not be called directly by UI code.
    fn send(&mut self, cmd: &Command) -> Result<Reply, RadioError>;
}
