//! Commands we know how to build. Each has a [`Risk`] so the UI cannot send something
//! dangerous by accident.

use crate::model::*;

/// How much harm a command can do. See `docs/COMMAND-REFERENCE.md` section 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    /// Only asks the radio something.
    Read,
    /// Changes a setting you can change back (frequency, power, volume).
    Setting,
    /// Transmits, overwrites stored data or resets. Needs a [`crate::Confirmation`].
    Dangerous,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Id,
    Fq,
    GetBuf(Band),
    SetBuf {
        band: Band,
        state: BandState,
    },
    GetPower(Band),
    SetPower(Band, Power),
    GetVolume(Band),
    SetVolume(Band, u8),
    GetSquelch(Band),
    SetSquelch(Band, u8),
    /// Squelch state: closed/open.
    Busy(Band),
    /// Signal strength, reported as 0-7 (not S-units).
    SMeter(Band),
    Tnc,
    SetTnc(u8),
    /// Band control and TX band.
    GetBandControl,
    SetBandControl {
        control: Band,
        tx: Band,
    },
    /// Start sending to the radio: AI 1 makes it report front-panel changes.
    AutoInfo(bool),
    /// Transmit now. Dangerous.
    Tx(Band),
    Rx,
    /// 1750 Hz tone, transmits immediately. Dangerous.
    Tone1750(bool),
    /// Write a memory channel. Overwrites immediately. Dangerous.
    WriteMemory {
        channel: u16,
        name: String,
    },
    /// Master reset. Never expose in a UI without a double confirmation.
    MasterReset,
}

impl Command {
    pub fn risk(&self) -> Risk {
        use Command::*;
        match self {
            Id | Fq | GetBuf(_) | GetPower(_) | GetVolume(_) | GetSquelch(_) | Busy(_)
            | SMeter(_) | Tnc | GetBandControl => Risk::Read,
            SetBuf { .. }
            | SetPower(..)
            | SetVolume(..)
            | SetSquelch(..)
            | SetTnc(_)
            | SetBandControl { .. }
            | AutoInfo(_)
            | Rx => Risk::Setting,
            Tx(_) | Tone1750(_) | WriteMemory { .. } | MasterReset => Risk::Dangerous,
        }
    }

    /// The text to put on the wire, without the carriage return.
    pub fn encode(&self) -> String {
        use Command::*;
        match self {
            Id => "ID".into(),
            Fq => "FQ".into(),
            GetBuf(b) => format!("BUF {}", b.digit()),
            SetBuf { band, state } => {
                let shift = match state.shift {
                    Shift::Simplex => 0,
                    Shift::Plus => 1,
                    Shift::Minus => 2,
                };
                // 13-field VFO form: the one the real radio sends for a VFO band and accepted as a
                // write (verified 2026-12-21). Only a band in VFO mode (channel "000") is supported;
                // the memory-channel form is unverified and is not produced.
                format!(
                    "BUF {},{},{},{},{},{},{},{},{:02},{:04},{:02},{:09},{}",
                    band.digit(),
                    freq11(state.freq_hz),
                    state.step_index,
                    shift,
                    state.reverse as u8,
                    state.tone as u8,
                    state.ctcss as u8,
                    state.dcs as u8,
                    state.tone_index,
                    state.dcs_index,
                    state.ctcss_index,
                    state.offset_hz,
                    match state.mode {
                        Mode::Fm => 0,
                        Mode::Am => 1,
                    }
                )
            }
            GetPower(b) => format!("PC {}", b.digit()),
            SetPower(b, p) => format!("PC {},{}", b.digit(), p.digit()),
            GetVolume(b) => format!("AG {}", b.digit()),
            SetVolume(b, v) => format!("AG {},{:02X}", b.digit(), (*v).min(0x3F)),
            GetSquelch(b) => format!("SQ {}", b.digit()),
            SetSquelch(b, v) => format!("SQ {},{:02X}", b.digit(), (*v).min(0x1F)),
            Busy(b) => format!("BY {}", b.digit()),
            SMeter(b) => format!("SM {}", b.digit()),
            Tnc => "TNC".into(),
            SetTnc(n) => format!("TNC {n}"),
            GetBandControl => "BC".into(),
            SetBandControl { control, tx } => format!("BC {},{}", control.digit(), tx.digit()),
            AutoInfo(on) => format!("AI {}", *on as u8),
            Tx(b) => format!("TX {}", b.digit()),
            Rx => "RX".into(),
            Tone1750(on) => format!("TT {}", *on as u8),
            WriteMemory { channel, name } => format!("MNA 0,{channel:03},{name}"),
            MasterReset => "SR 1".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_buf_matches_the_real_radios_13_field_form() {
        let wire = "BUF 0,00145500000,3,0,0,1,0,0,09,0010,09,000600000,0";
        let (b, state) = crate::reply::parse_buf(&wire[4..]).unwrap();
        assert_eq!(Command::SetBuf { band: b, state }.encode(), wire);
    }

    #[test]
    fn reads_are_reads() {
        assert_eq!(Command::GetBuf(Band::A).risk(), Risk::Read);
        assert_eq!(Command::GetBuf(Band::A).encode(), "BUF 0");
    }

    #[test]
    fn dangerous_commands_are_flagged() {
        assert_eq!(Command::Tx(Band::A).risk(), Risk::Dangerous);
        assert_eq!(Command::MasterReset.risk(), Risk::Dangerous);
        assert_eq!(Command::Tone1750(true).risk(), Risk::Dangerous);
    }

    #[test]
    fn encodes_documented_forms() {
        assert_eq!(Command::SetPower(Band::B, Power::Low).encode(), "PC 1,2");
        assert_eq!(
            Command::SetBandControl {
                control: Band::A,
                tx: Band::A
            }
            .encode(),
            "BC 0,0"
        );
        assert_eq!(Command::SetVolume(Band::A, 0x20).encode(), "AG 0,20");
    }
}
