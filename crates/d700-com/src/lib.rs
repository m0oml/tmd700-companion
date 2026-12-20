//! Back end for the TM-D700's PC (COM) port, the documented command interface.
//!
//! [`ComRadio`] implements [`Radio`] over any [`Transport`], so the same code runs against the
//! simulator in tests and a real serial port. The dangerous-command rule still applies: `execute`
//! refuses `Risk::Dangerous` commands without a `Confirmation`.
//!
//! **Not yet tried on a real radio.** The command and reply formats come from community documents
//! (docs/COMMAND-REFERENCE.md). Use a true RS-232 adapter and a straight cable; never the 5 V
//! panel-jack adapter.

use d700_core::reply::parse_reply;
use d700_core::{Command, Radio, RadioError, Reply};
pub use d700_panel::transport::{SerialTransport, Transport};
use std::time::Duration;

/// How long to wait for a reply line.
pub const REPLY_TIMEOUT: Duration = Duration::from_millis(1500);
/// Unsolicited lines (for example `AI 1` updates) are skipped, up to this many, while waiting for the reply.
const MAX_SKIPPED: usize = 8;

pub struct ComRadio<T: Transport> {
    t: T,
    buf: Vec<u8>,
    /// Lines that arrived while waiting for a reply (auto-info updates), oldest first.
    pub unsolicited: Vec<String>,
}

impl<T: Transport> ComRadio<T> {
    pub fn new(t: T) -> Self {
        ComRadio {
            t,
            buf: vec![],
            unsolicited: vec![],
        }
    }

    pub fn transport(&self) -> &T {
        &self.t
    }

    fn read_line(&mut self, timeout: Duration) -> Result<Option<String>, RadioError> {
        let end = self.t.now() + timeout;
        let mut chunk = [0u8; 128];
        loop {
            if let Some(i) = self.buf.iter().position(|&b| b == b'\r') {
                let line: Vec<u8> = self.buf.drain(..=i).collect();
                let s = String::from_utf8_lossy(&line[..line.len() - 1])
                    .trim()
                    .to_string();
                if s.is_empty() {
                    continue;
                }
                return Ok(Some(s));
            }
            let left = end.saturating_sub(self.t.now());
            if left.is_zero() {
                return Ok(None);
            }
            let n = self
                .t
                .read(&mut chunk, left.min(Duration::from_millis(20)))
                .map_err(|e| RadioError::Link(e.to_string()))?;
            self.buf.extend_from_slice(&chunk[..n]);
        }
    }
}

impl<T: Transport> Radio for ComRadio<T> {
    fn send(&mut self, cmd: &Command) -> Result<Reply, RadioError> {
        let text = cmd.encode();
        self.buf.clear();
        let mut out = text.clone().into_bytes();
        out.push(b'\r');
        self.t
            .write_all(&out)
            .map_err(|e| RadioError::Link(e.to_string()))?;
        // The reply echoes the command word; skip lines that start with something else.
        let word = text.split(' ').next().unwrap_or("").to_string();
        for _ in 0..=MAX_SKIPPED {
            match self.read_line(REPLY_TIMEOUT)? {
                None => return Err(RadioError::Link(format!("no reply to {text}"))),
                Some(line) => {
                    let is_ours =
                        line == "?" || line == "N" || line.split(' ').next() == Some(word.as_str());
                    if is_ours {
                        return parse_reply(cmd, &line);
                    }
                    self.unsolicited.push(line);
                }
            }
        }
        Err(RadioError::Link(format!(
            "too many unrelated lines while waiting for {text}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use d700_core::{Band, Confirmation, Power};
    use std::collections::VecDeque;
    use std::io;

    /// A scripted COM-port radio with virtual time.
    struct Script {
        now: Duration,
        out: VecDeque<u8>,
        sent: Vec<String>,
        replies: Vec<(&'static str, &'static str)>,
    }
    impl Script {
        fn new(replies: Vec<(&'static str, &'static str)>) -> Self {
            Script {
                now: Duration::ZERO,
                out: VecDeque::new(),
                sent: vec![],
                replies,
            }
        }
    }
    impl Transport for Script {
        fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
            let cmd = String::from_utf8_lossy(&data[..data.len() - 1]).to_string();
            self.sent.push(cmd.clone());
            if let Some((_, r)) = self.replies.iter().find(|(c, _)| *c == cmd) {
                self.out.extend(r.bytes());
                self.out.push_back(b'\r');
            }
            Ok(())
        }
        fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
            if self.out.is_empty() {
                self.now += timeout;
                return Ok(0);
            }
            let mut n = 0;
            while n < buf.len() {
                match self.out.pop_front() {
                    Some(b) => {
                        buf[n] = b;
                        n += 1;
                    }
                    None => break,
                }
            }
            Ok(n)
        }
        fn now(&self) -> Duration {
            self.now
        }
        fn sleep(&mut self, d: Duration) {
            self.now += d;
        }
    }

    #[test]
    fn id_and_a_typed_read() {
        let mut r = ComRadio::new(Script::new(vec![("ID", "ID TM-D700"), ("PC 0", "PC 0,1")]));
        assert_eq!(
            r.execute(&Command::Id, None).unwrap(),
            Reply::Id("TM-D700".into())
        );
        assert_eq!(
            r.execute(&Command::GetPower(Band::A), None).unwrap(),
            Reply::Power(Band::A, Power::Medium)
        );
    }

    #[test]
    fn unsolicited_lines_are_set_aside() {
        let mut s = Script::new(vec![]);
        s.out.extend(b"BY 0,1\r".iter());
        s.replies.push(("ID", "ID TM-D700"));
        let mut r = ComRadio::new(s);
        // The queued auto-info line is flushed when a command starts, then the reply is read.
        assert_eq!(r.send(&Command::Id).unwrap(), Reply::Id("TM-D700".into()));
    }

    #[test]
    fn question_mark_and_silence_are_errors() {
        let mut r = ComRadio::new(Script::new(vec![("ID", "?")]));
        assert_eq!(r.send(&Command::Id), Err(RadioError::Unknown("ID".into())));
        let mut quiet = ComRadio::new(Script::new(vec![]));
        assert!(matches!(quiet.send(&Command::Id), Err(RadioError::Link(_))));
    }

    #[test]
    fn dangerous_commands_still_need_a_confirmation() {
        let mut r = ComRadio::new(Script::new(vec![("TX 0", "TX 0")]));
        assert!(matches!(
            r.execute(&Command::Tx(Band::A), None),
            Err(RadioError::NeedsConfirmation(_))
        ));
        assert!(
            r.transport().sent.is_empty(),
            "nothing may reach the wire without confirmation"
        );
        r.execute(&Command::Tx(Band::A), Some(Confirmation::user_confirmed()))
            .unwrap();
        assert_eq!(r.transport().sent, vec!["TX 0".to_string()]);
    }
}
