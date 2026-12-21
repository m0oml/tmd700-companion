//! Serial back end for the TM-D700 panel (head) jack. Linux only.
//!
//! [`PanelLink`] wakes the body, answers its heartbeat, folds frames into a [`PanelState`] and
//! sends the few head frames we know. Everything about the protocol was found by experiment
//! (docs/PANEL-LINK-RESEARCH.md); this crate adds no knowledge of its own.
//!
//! The heartbeat only works while something calls [`PanelLink::pump`] often (the body pings about
//! every 1.4 s and drops to standby if a ping goes unanswered). Use [`PanelLink::spawn`] to run
//! that on a thread.
//!
//! Safety rules built in:
//! * Only named keys can be pressed freely. Unnamed codes and raw frames need a [`Confirmation`],
//!   because we do not know every key (and have not looked for transmit at all).
//! * Volume is capped ([`DEFAULT_VOLUME_LIMIT`]): `3F` was painfully loud in testing.
//! * This is the 5 V logic panel jack. Never connect it to the RS-232 COM port.

pub mod sim;
pub mod transport;
pub mod web;

use d700_core::panel::{self, Frame, Key, PanelState, VolumeChannel};
use d700_core::{Band, Confirmation};
use std::io;
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;
pub use transport::{SerialTransport, Transport};

/// Highest volume level sent unless the caller raises the limit. Not a measured value: a low,
/// comfortable-looking cap chosen because `3F` was far too loud.
pub const DEFAULT_VOLUME_LIMIT: u8 = 0x18;
/// Quiet time before waking, so the first byte reaches a sleeping body.
pub const SETTLE: Duration = Duration::from_millis(3200);

#[derive(Debug, thiserror::Error)]
pub enum PanelError {
    #[error("serial error: {0}")]
    Io(#[from] io::Error),
    #[error("the body did not answer the wake sequence with its start-up dump")]
    NoWake,
    #[error("the link thread has stopped")]
    Stopped,
    #[error("unnamed key codes need a Confirmation: use press_unnamed")]
    NeedsConfirmation,
}

pub struct PanelLink<T: Transport> {
    t: T,
    buf: Vec<u8>,
    state: PanelState,
    volume_limit: u8,
    answering: bool,
}

impl<T: Transport> PanelLink<T> {
    pub fn new(t: T) -> Self {
        PanelLink {
            t,
            buf: vec![],
            state: PanelState::default(),
            volume_limit: DEFAULT_VOLUME_LIMIT,
            answering: true,
        }
    }

    pub fn state(&self) -> &PanelState {
        &self.state
    }
    pub fn transport(&self) -> &T {
        &self.t
    }
    pub fn set_volume_limit(&mut self, limit: u8) {
        self.volume_limit = limit.min(0x3F);
    }
    /// Stop answering pings. The body then goes quiet and the radio drops to standby.
    pub fn stop_heartbeat(&mut self) {
        self.answering = false;
    }

    /// Turn the tuning knob by `steps` tuning steps (negative = down) on the control band.
    pub fn tune(&mut self, steps: i8) -> Result<(), PanelError> {
        self.t.write_all(&panel::knob_frame(steps))?;
        self.pump(Duration::from_millis(300))?;
        Ok(())
    }

    /// Change the control band's tuning step by `delta` entries in the radio's step list (positive =
    /// larger). Sequence checked on the real radio: VFO, [F], STEP (`0x8A`), the knob frame to move through
    /// the sizes, then [OK] (`0x8C`) to commit; the radio shows the size as `N0 12.5` while choosing.
    /// Leaves the band in VFO mode.
    pub fn change_step(&mut self, delta: i8) -> Result<(), PanelError> {
        self.press(Key::Vfo)?;
        self.pump(Duration::from_millis(500))?;
        self.press(Key::Function)?;
        self.pump(Duration::from_millis(400))?;
        self.t.write_all(&[0x8A, panel::CR])?; // STEP, the third multi-function key after [F]
        self.pump(Duration::from_millis(600))?;
        self.t.write_all(&panel::knob_frame(delta))?;
        self.pump(Duration::from_millis(600))?;
        self.press(Key::Ok)?;
        self.pump(Duration::from_millis(600))?;
        Ok(())
    }

    /// Switch the radio off with the `0x13` byte and stop answering pings. The next [`wake`](Self::wake)
    /// switches it on again.
    pub fn power_off(&mut self) -> Result<(), PanelError> {
        self.t.write_all(&panel::POWER_OFF)?;
        self.answering = false;
        self.pump(Duration::from_millis(500))?;
        Ok(())
    }

    /// Read for `d`, decode frames, answer pings. Returns the frames seen (CR removed).
    pub fn pump(&mut self, d: Duration) -> Result<Vec<Frame>, PanelError> {
        let end = self.t.now() + d;
        let mut seen = vec![];
        let mut chunk = [0u8; 256];
        loop {
            let left = end.saturating_sub(self.t.now());
            let n = self
                .t
                .read(&mut chunk, left.min(Duration::from_millis(20)))?;
            self.buf.extend_from_slice(&chunk[..n]);
            let (frames, used) = panel::split_frames(&self.buf);
            self.buf.drain(..used);
            for raw in frames {
                let f = panel::parse_frame(&raw);
                if self.state.apply_bytes(&raw) && self.answering {
                    self.t.write_all(&panel::PING)?;
                }
                seen.push(f);
            }
            if self.t.now() >= end {
                return Ok(seen);
            }
        }
    }

    /// Wake sequence: settle, `FF 0D`, 0.15 s, `80 31 0D`, then collect the start-up dump.
    pub fn wake(&mut self) -> Result<(), PanelError> {
        self.pump(Duration::from_millis(600))?;
        self.t.sleep(SETTLE);
        self.t.write_all(&panel::WAKE)?;
        self.pump(Duration::from_millis(panel::WAKE_DELAY_MS))?;
        self.t.write_all(&panel::POWER_ON)?;
        self.pump(Duration::from_millis(1500))?;
        if self.state.freq_a_hz.is_some() {
            Ok(())
        } else {
            Err(PanelError::NoWake)
        }
    }

    /// Press a named key. Frames come back through [`pump`](Self::pump).
    pub fn press(&mut self, key: Key) -> Result<(), PanelError> {
        if matches!(key, Key::Code(_)) {
            return Err(PanelError::NeedsConfirmation);
        }
        self.t.write_all(&key.frame())?;
        Ok(())
    }

    /// Press an unnamed key code. Needs proof a person agreed, because we do not know what it does.
    pub fn press_unnamed(&mut self, code: u8, confirm: Confirmation) -> Result<(), PanelError> {
        self.send_raw(&[code, panel::CR], confirm)
    }

    /// Send arbitrary bytes. Needs a confirmation: unknown frames can do anything a head can.
    pub fn send_raw(&mut self, data: &[u8], _confirm: Confirmation) -> Result<(), PanelError> {
        self.t.write_all(data)?;
        Ok(())
    }

    pub fn set_squelch(&mut self, band: Band, level: u8) -> Result<(), PanelError> {
        self.t.write_all(&panel::squelch_frame(band, level))?;
        Ok(())
    }

    /// Volume, clamped to the limit. Which channel is which band is not known yet.
    pub fn set_volume(&mut self, channel: VolumeChannel, level: u8) -> Result<(), PanelError> {
        self.t
            .write_all(&panel::volume_frame(channel, level.min(self.volume_limit)))?;
        Ok(())
    }
}

enum Cmd {
    Key(Key),
    Squelch(Band, u8),
    Volume(VolumeChannel, u8),
    Tune(i8),
    Step(i8),
    Stop,
}

/// A running link on its own thread. Dropping it (or calling [`PanelHandle::stop`]) stops the
/// heartbeat, so the radio drops to standby.
pub struct PanelHandle {
    tx: mpsc::Sender<Cmd>,
    state: Arc<Mutex<PanelState>>,
    join: Option<JoinHandle<()>>,
}

impl PanelHandle {
    pub fn state(&self) -> PanelState {
        self.state.lock().unwrap().clone()
    }
    pub fn press(&self, key: Key) -> Result<(), PanelError> {
        if matches!(key, Key::Code(_)) {
            return Err(PanelError::NeedsConfirmation); // unnamed codes are not available through the handle
        }
        self.tx.send(Cmd::Key(key)).map_err(|_| PanelError::Stopped)
    }
    pub fn set_squelch(&self, band: Band, level: u8) -> Result<(), PanelError> {
        self.tx
            .send(Cmd::Squelch(band, level))
            .map_err(|_| PanelError::Stopped)
    }
    pub fn set_volume(&self, channel: VolumeChannel, level: u8) -> Result<(), PanelError> {
        self.tx
            .send(Cmd::Volume(channel, level))
            .map_err(|_| PanelError::Stopped)
    }
    /// Change the control band's tuning step size by `delta` list entries (see `PanelLink::change_step`).
    pub fn change_step(&self, delta: i8) -> Result<(), PanelError> {
        self.tx
            .send(Cmd::Step(delta))
            .map_err(|_| PanelError::Stopped)
    }
    /// Turn the tuning knob by `steps` tuning steps on the control band (negative = down).
    pub fn tune(&self, steps: i8) -> Result<(), PanelError> {
        self.tx
            .send(Cmd::Tune(steps))
            .map_err(|_| PanelError::Stopped)
    }
    pub fn stop(mut self) {
        self.shutdown();
    }
    fn shutdown(&mut self) {
        let _ = self.tx.send(Cmd::Stop);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for PanelHandle {
    fn drop(&mut self) {
        self.shutdown();
    }
}

impl<T: Transport + Send + 'static> PanelLink<T> {
    /// Wake the radio, then keep the heartbeat going on a thread. Fails if the body does not wake.
    pub fn spawn(mut self) -> Result<PanelHandle, PanelError> {
        self.wake()?;
        let state = Arc::new(Mutex::new(self.state.clone()));
        let shared = state.clone();
        let (tx, rx) = mpsc::channel();
        let join = std::thread::spawn(move || loop {
            while let Ok(c) = rx.try_recv() {
                let r = match c {
                    Cmd::Stop => return,
                    Cmd::Key(k) => self.press(k),
                    Cmd::Squelch(b, l) => self.set_squelch(b, l),
                    Cmd::Volume(ch, l) => self.set_volume(ch, l),
                    Cmd::Tune(n) => self.tune(n),
                    Cmd::Step(n) => self.change_step(n),
                };
                if r.is_err() {
                    return;
                }
            }
            if self.pump(Duration::from_millis(50)).is_err() {
                return;
            }
            *shared.lock().unwrap() = self.state.clone();
        });
        Ok(PanelHandle {
            tx,
            state,
            join: Some(join),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SimBody;

    #[test]
    fn wake_reads_the_start_up_dump() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        assert_eq!(l.state().freq_a_hz, Some(145_500_000));
        assert_eq!(l.state().freq_b_hz, Some(433_500_000));
        assert_eq!(l.state().power_on_message.as_deref(), Some("HELLO !!"));
        assert!(l.transport().is_awake());
    }

    #[test]
    fn heartbeat_is_answered_and_the_body_stays_awake() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.pump(Duration::from_secs(30)).unwrap();
        let t = l.transport();
        assert!(t.pings_sent >= 15, "sent {}", t.pings_sent);
        assert_eq!(t.pings_sent, t.pings_answered);
        assert!(t.is_awake());
    }

    #[test]
    fn tune_writes_the_knob_frame() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.tune(1).unwrap();
        l.tune(-1).unwrap();
        l.tune(16).unwrap();
        let w = &l.transport().written;
        assert!(w.iter().any(|f| f.as_slice() == [0x8F, 0x30, 0x31, 0x0D]));
        assert!(w.iter().any(|f| f.as_slice() == [0x8F, 0x46, 0x46, 0x0D]));
        assert!(w.iter().any(|f| f.as_slice() == [0x8F, 0x31, 0x30, 0x0D]));
    }

    #[test]
    fn change_step_sends_vfo_f_step_knob_ok() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.change_step(1).unwrap();
        let w: Vec<Vec<u8>> = l
            .transport()
            .written
            .iter()
            .filter(|f| f[0] >= 0x83 && f[0] <= 0x8F)
            .cloned()
            .collect();
        let want: Vec<Vec<u8>> = vec![
            vec![0x83, 0x0D],
            vec![0x87, 0x0D],
            vec![0x8A, 0x0D],
            vec![0x8F, 0x30, 0x31, 0x0D],
            vec![0x8C, 0x0D],
        ];
        assert!(w.windows(5).any(|win| win == want.as_slice()), "{w:?}");
    }

    #[test]
    fn power_off_frame_puts_the_body_to_sleep_and_it_can_be_woken_again() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.power_off().unwrap();
        assert!(!l.transport().is_awake());
        assert!(l
            .transport()
            .written
            .iter()
            .any(|f| f.as_slice() == [0x13, 0x0D]));
        let mut again = l;
        again.answering = true;
        again.wake().unwrap();
        assert!(again.transport().is_awake());
    }

    #[test]
    fn body_drops_to_standby_when_we_stop_answering() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.pump(Duration::from_secs(5)).unwrap();
        l.stop_heartbeat();
        l.pump(Duration::from_secs(10)).unwrap();
        assert!(!l.transport().is_awake());
    }

    #[test]
    fn keys_change_state() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.press(Key::Call).unwrap();
        l.pump(Duration::from_millis(200)).unwrap();
        assert_eq!(l.state().text_a.as_deref(), Some("CALL"));
        assert_eq!(l.state().reverse_a, Some(true));
        l.press(Key::ScanStart).unwrap();
        l.pump(Duration::from_millis(200)).unwrap();
        assert_eq!(l.state().scanning, Some(true));
        l.press(Key::ScanStop).unwrap();
        l.pump(Duration::from_millis(200)).unwrap();
        assert_eq!(l.state().scanning, Some(false));
    }

    #[test]
    fn squelch_opens_and_is_reported() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.set_squelch(Band::A, 0).unwrap();
        l.pump(Duration::from_millis(200)).unwrap();
        assert_eq!(l.state().squelch_open_a, Some(true));
    }

    #[test]
    fn volume_is_capped_and_raw_frames_need_a_confirmation() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        l.set_volume(VolumeChannel::C1, 0x3F).unwrap();
        assert_eq!(l.transport().written.last().unwrap(), b"\xC118\r");
        l.send_raw(b"\x8D\r", Confirmation::user_confirmed())
            .unwrap();
        assert_eq!(l.transport().written.last().unwrap(), b"\x8D\r");
    }

    #[test]
    fn unnamed_key_codes_are_refused_without_a_confirmation() {
        let mut l = PanelLink::new(SimBody::new());
        l.wake().unwrap();
        let before = l.transport().written.len();
        assert!(matches!(
            l.press(Key::Code(0x8D)),
            Err(PanelError::NeedsConfirmation)
        ));
        assert_eq!(l.transport().written.len(), before);
        l.press_unnamed(0x8D, Confirmation::user_confirmed())
            .unwrap();
        assert_eq!(l.transport().written.last().unwrap(), b"\x8D\r");
    }

    #[test]
    fn spawned_link_keeps_the_heartbeat_and_exposes_state() {
        let h = PanelLink::new(SimBody::new()).spawn().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(h.state().freq_a_hz, Some(145_500_000));
        h.press(Key::Call).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(h.state().text_a.as_deref(), Some("CALL"));
        h.stop();
    }
}
