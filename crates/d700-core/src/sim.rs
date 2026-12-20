//! A simulated radio for demo mode and tests. It keeps the state a real radio would keep
//! and answers the commands in [`crate::Command`]. It never claims to know more than the docs say.

use crate::command::Command;
use crate::model::*;
use crate::radio::{Radio, RadioError, Reply};

pub struct SimRadio {
    bands: [BandState; 2],
    power: [Power; 2],
    volume: [u8; 2],
    squelch: [u8; 2],
    tnc: u8,
    control: Band,
    tx: Band,
    transmitting: bool,
}

fn default_band(hz: u64) -> BandState {
    BandState {
        channel: "000".into(),
        freq_hz: hz,
        step_index: 3,
        shift: Shift::Simplex,
        reverse: false,
        tone: false,
        ctcss: false,
        dcs: false,
        tone_index: 8,
        dcs_index: 10,
        ctcss_index: 8,
        offset_hz: 600_000,
        mode: Mode::Fm,
        lockout: false,
    }
}

impl Default for SimRadio {
    fn default() -> Self {
        SimRadio {
            bands: [default_band(145_500_000), default_band(436_795_000)],
            power: [Power::High, Power::Medium],
            volume: [0x20, 0x10],
            squelch: [0x0A, 0x0E],
            tnc: 1,
            control: Band::A,
            tx: Band::A,
            transmitting: false,
        }
    }
}

impl SimRadio {
    fn i(b: Band) -> usize {
        b.digit() as usize
    }
    pub fn is_transmitting(&self) -> bool {
        self.transmitting
    }
}

impl Radio for SimRadio {
    fn send(&mut self, cmd: &Command) -> Result<Reply, RadioError> {
        use Command::*;
        Ok(match cmd {
            Id => Reply::Id("TM-D700".into()),
            GetBuf(b) => Reply::Band(*b, self.bands[Self::i(*b)].clone()),
            SetBuf { band, state } => {
                self.bands[Self::i(*band)] = state.clone();
                Reply::Ack
            }
            Fq => Reply::Raw(format!(
                "FQ {},{}",
                freq11(self.bands[Self::i(self.control)].freq_hz),
                self.bands[Self::i(self.control)].step_index
            )),
            GetPower(b) => Reply::Power(*b, self.power[Self::i(*b)]),
            SetPower(b, p) => {
                self.power[Self::i(*b)] = *p;
                Reply::Ack
            }
            GetVolume(b) => Reply::Volume(*b, self.volume[Self::i(*b)]),
            SetVolume(b, v) => {
                self.volume[Self::i(*b)] = (*v).min(0x3F);
                Reply::Ack
            }
            GetSquelch(b) => Reply::Squelch(*b, self.squelch[Self::i(*b)]),
            SetSquelch(b, v) => {
                self.squelch[Self::i(*b)] = (*v).min(0x1F);
                Reply::Ack
            }
            Busy(b) => Reply::Busy(*b, matches!(b, Band::A)),
            SMeter(b) => Reply::SMeter(*b, if matches!(b, Band::A) { 5 } else { 2 }),
            Tnc => Reply::Tnc(self.tnc),
            SetTnc(n) => {
                self.tnc = *n;
                Reply::Ack
            }
            GetBandControl => Reply::BandControl {
                control: self.control,
                tx: self.tx,
            },
            SetBandControl { control, tx } => {
                self.control = *control;
                self.tx = *tx;
                Reply::Ack
            }
            AutoInfo(_) => Reply::Ack,
            Tx(_) => {
                self.transmitting = true;
                Reply::Ack
            }
            Rx => {
                self.transmitting = false;
                Reply::Ack
            }
            Tone1750(_) | WriteMemory { .. } | MasterReset => Reply::Ack,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::radio::Confirmation;

    #[test]
    fn dangerous_commands_are_refused_without_confirmation() {
        let mut r = SimRadio::default();
        let e = r.execute(&Command::Tx(Band::A), None).unwrap_err();
        assert!(matches!(e, RadioError::NeedsConfirmation(_)));
        assert!(!r.is_transmitting());
    }

    #[test]
    fn confirmed_tx_works_and_rx_stops_it() {
        let mut r = SimRadio::default();
        r.execute(&Command::Tx(Band::A), Some(Confirmation::user_confirmed()))
            .unwrap();
        assert!(r.is_transmitting());
        r.execute(&Command::Rx, None).unwrap();
        assert!(!r.is_transmitting());
    }

    #[test]
    fn settings_round_trip() {
        let mut r = SimRadio::default();
        r.execute(&Command::SetPower(Band::A, Power::Low), None)
            .unwrap();
        assert_eq!(
            r.execute(&Command::GetPower(Band::A), None).unwrap(),
            Reply::Power(Band::A, Power::Low)
        );
    }
}
