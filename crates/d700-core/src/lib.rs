//! Kenwood TM-D700 (A/E) command model.
//!
//! Everything here is plain data and string handling, with **no serial port code**.
//! A real serial back end implements [`Radio`] later; [`sim::SimRadio`] implements it today.
//!
//! The command syntax comes from community documents (K7JAR, F6DQM, N0RMO), not from Kenwood,
//! and none of it has been tested on a real radio. See `docs/COMMAND-REFERENCE.md`.

pub mod command;
pub mod model;
pub mod panel;
pub mod radio;
pub mod reply;
pub mod sim;

pub use command::{Command, Risk};
pub use model::*;
pub use radio::{Confirmation, Radio, RadioError, Reply};
