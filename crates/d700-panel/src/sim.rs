//! A simulated radio body for tests, built from what the real one did (see docs/PANEL-LINK-RESEARCH.md).
//! Uses virtual time, so tests are instant. It is a model of what we observed, not of the firmware.

use crate::transport::Transport;
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

/// A real start-up dump, trimmed to the interesting frames.
pub const DUMP: &[u8] =
    b"01\r;2\rdHELLO !!\rR0        \rN0145.500  \rP0   \rS0        \rO0433.500  \rQ0   \r";

#[derive(PartialEq)]
enum Mode {
    Asleep,
    Woken(Duration), // got the wake byte at this time
    Awake,
}

pub struct SimBody {
    now: Duration,
    mode: Mode,
    out: VecDeque<u8>,
    inbuf: Vec<u8>,
    next_ping: Duration,
    ping_outstanding: bool,
    pub written: Vec<Vec<u8>>,
    pub pings_sent: u32,
    pub pings_answered: u32,
}

impl SimBody {
    pub fn new() -> Self {
        SimBody {
            now: Duration::ZERO,
            mode: Mode::Asleep,
            out: VecDeque::new(),
            inbuf: vec![],
            next_ping: Duration::ZERO,
            ping_outstanding: false,
            written: vec![],
            pings_sent: 0,
            pings_answered: 0,
        }
    }
    pub fn is_awake(&self) -> bool {
        self.mode == Mode::Awake
    }

    fn handle(&mut self, f: &[u8]) {
        match (&self.mode, f) {
            (Mode::Asleep, _) => {
                self.out.push_back(0x0D);
                self.mode = Mode::Woken(self.now);
            }
            (Mode::Woken(t), [0x80, 0x31]) if self.now - *t < Duration::from_secs(3) => {
                self.out.extend(DUMP.iter());
                self.mode = Mode::Awake;
                self.next_ping = self.now + Duration::from_millis(1100);
                self.ping_outstanding = false;
            }
            (Mode::Woken(_), _) => self.mode = Mode::Asleep,
            (Mode::Awake, [0xFF]) => {
                if self.ping_outstanding {
                    self.ping_outstanding = false;
                    self.pings_answered += 1;
                }
            }
            (Mode::Awake, [0x13]) => self.mode = Mode::Asleep,
            (Mode::Awake, [0x81]) => self.out.extend(b"48\r".iter()),
            (Mode::Awake, [0x87]) => self.out.extend(b"40\r".iter()),
            (Mode::Awake, [0x85]) => self.out.extend(b";1\rR0CALL    \rF1\r".iter()),
            (Mode::Awake, [0x93]) => self.out.extend(b";1\rI800\r".iter()),
            (Mode::Awake, [0x94]) => self.out.extend(b";1\rI000\r".iter()),
            (Mode::Awake, [0xC0, a, b]) => self.out.extend(if *a == b'0' && *b == b'0' {
                b"J1\r".iter()
            } else {
                b"J0\r".iter()
            }),
            _ => {}
        }
    }

    fn advance(&mut self, d: Duration) {
        let end = self.now + d;
        while self.now < end {
            if self.mode == Mode::Awake && self.next_ping <= end && self.next_ping >= self.now {
                self.now = self.next_ping;
                if self.ping_outstanding {
                    self.mode = Mode::Asleep; // head stopped answering: go quiet
                } else {
                    self.out.extend([0xFF, 0x0D]);
                    self.ping_outstanding = true;
                    self.pings_sent += 1;
                    self.next_ping = self.now + Duration::from_millis(1400);
                }
            } else {
                self.now = end;
            }
        }
    }
}

impl Default for SimBody {
    fn default() -> Self {
        Self::new()
    }
}

impl Transport for SimBody {
    fn write_all(&mut self, data: &[u8]) -> io::Result<()> {
        self.written.push(data.to_vec());
        self.inbuf.extend_from_slice(data);
        while let Some(i) = self.inbuf.iter().position(|&b| b == 0x0D) {
            let f: Vec<u8> = self.inbuf.drain(..=i).collect();
            self.handle(&f[..f.len() - 1]);
        }
        Ok(())
    }
    fn read(&mut self, buf: &mut [u8], timeout: Duration) -> io::Result<usize> {
        if self.out.is_empty() {
            self.advance(timeout);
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
        self.advance(d);
    }
}
