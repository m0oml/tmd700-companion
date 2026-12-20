//! Parsing of the radio's replies on the PC (COM) port.
//!
//! Reply formats follow the community documents (K7JAR, F6DQM, N0RMO) summarised in
//! `docs/COMMAND-REFERENCE.md`: the radio echoes the command with its data, `?` means not
//! recognised, `N` means recognised but a parameter is wrong or the item is empty.
//! **None of this has been tested on a real radio yet**; the tests use strings written from the
//! documents. No I/O here.

use crate::command::Command;
use crate::model::*;
use crate::radio::{RadioError, Reply};

fn bad(cmd: &Command, line: &str) -> RadioError {
    RadioError::BadReply {
        cmd: cmd.encode(),
        reply: line.to_string(),
    }
}

fn band(s: &str) -> Option<Band> {
    Band::from_digit(s.trim())
}

/// `BUF b,ccc,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a,l` (the part after `BUF `).
pub fn parse_buf(data: &str) -> Option<(Band, BandState)> {
    let f: Vec<&str> = data.split(',').map(str::trim).collect();
    if f.len() < 15 {
        return None;
    }
    let flag = |s: &str| s == "1";
    let shift = match f[4] {
        "0" => Shift::Simplex,
        "1" => Shift::Plus,
        "2" => Shift::Minus,
        _ => return None,
    };
    Some((
        band(f[0])?,
        BandState {
            channel: f[1].to_string(),
            freq_hz: f[2].parse().ok()?,
            step_index: f[3].parse().ok()?,
            shift,
            reverse: flag(f[5]),
            tone: flag(f[6]),
            ctcss: flag(f[7]),
            dcs: flag(f[8]),
            tone_index: f[9].parse().ok()?,
            dcs_index: f[10].parse().ok()?,
            ctcss_index: f[11].parse().ok()?,
            offset_hz: f[12].parse().ok()?,
            mode: if f[13] == "1" { Mode::Am } else { Mode::Fm },
            lockout: flag(f[14]),
        },
    ))
}

/// Turn one reply line (no CR) into a typed [`Reply`] for the command that was sent.
pub fn parse_reply(cmd: &Command, line: &str) -> Result<Reply, RadioError> {
    let line = line.trim();
    if line == "?" {
        return Err(RadioError::Unknown(cmd.encode()));
    }
    if line == "N" {
        return Err(RadioError::Rejected(cmd.encode()));
    }
    let (head, data) = line.split_once(' ').unwrap_or((line, ""));
    let two = |data: &str| -> Option<(Band, String)> {
        let (b, v) = data.split_once(',')?;
        Some((band(b)?, v.trim().to_string()))
    };
    use Command::*;
    match cmd {
        Id if head == "ID" => Ok(Reply::Id(data.to_string())),
        GetBuf(_) if head == "BUF" => parse_buf(data)
            .map(|(b, s)| Reply::Band(b, s))
            .ok_or_else(|| bad(cmd, line)),
        GetPower(_) if head == "PC" => {
            let (b, v) = two(data).ok_or_else(|| bad(cmd, line))?;
            Power::from_digit(&v)
                .map(|p| Reply::Power(b, p))
                .ok_or_else(|| bad(cmd, line))
        }
        GetVolume(_) if head == "AG" => {
            let (b, v) = two(data).ok_or_else(|| bad(cmd, line))?;
            u8::from_str_radix(&v, 16)
                .map(|n| Reply::Volume(b, n))
                .map_err(|_| bad(cmd, line))
        }
        GetSquelch(_) if head == "SQ" => {
            let (b, v) = two(data).ok_or_else(|| bad(cmd, line))?;
            u8::from_str_radix(&v, 16)
                .map(|n| Reply::Squelch(b, n))
                .map_err(|_| bad(cmd, line))
        }
        Busy(_) if head == "BY" => {
            let (b, v) = two(data).ok_or_else(|| bad(cmd, line))?;
            Ok(Reply::Busy(b, v == "1"))
        }
        SMeter(_) if head == "SM" => {
            let (b, v) = two(data).ok_or_else(|| bad(cmd, line))?;
            v.parse()
                .map(|n| Reply::SMeter(b, n))
                .map_err(|_| bad(cmd, line))
        }
        Tnc if head == "TNC" => data
            .trim()
            .parse()
            .map(Reply::Tnc)
            .map_err(|_| bad(cmd, line)),
        GetBandControl if head == "BC" => {
            let (c, t) = data.split_once(',').ok_or_else(|| bad(cmd, line))?;
            match (band(c), band(t)) {
                (Some(control), Some(tx)) => Ok(Reply::BandControl { control, tx }),
                _ => Err(bad(cmd, line)),
            }
        }
        Fq if head == "FQ" => Ok(Reply::Raw(line.to_string())),
        // Writes and the rest: the radio echoes the command; anything that is not `?`/`N` is accepted.
        SetBuf { .. }
        | SetPower(..)
        | SetVolume(..)
        | SetSquelch(..)
        | SetTnc(_)
        | SetBandControl { .. }
        | AutoInfo(_)
        | Rx
        | Tx(_)
        | Tone1750(_)
        | WriteMemory { .. }
        | MasterReset => Ok(Reply::Ack),
        _ => Err(bad(cmd, line)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_and_errors() {
        assert_eq!(
            parse_reply(&Command::Id, "ID TM-D700").unwrap(),
            Reply::Id("TM-D700".into())
        );
        assert_eq!(
            parse_reply(&Command::Id, "?"),
            Err(RadioError::Unknown("ID".into()))
        );
        assert_eq!(
            parse_reply(&Command::GetBuf(Band::A), "N"),
            Err(RadioError::Rejected("BUF 0".into()))
        );
        assert!(matches!(
            parse_reply(&Command::Id, "XX 1"),
            Err(RadioError::BadReply { .. })
        ));
    }

    #[test]
    fn buf_round_trips_through_the_encoder() {
        let state = BandState {
            channel: "000".into(),
            freq_hz: 145_500_000,
            step_index: 3,
            shift: Shift::Minus,
            reverse: false,
            tone: true,
            ctcss: false,
            dcs: false,
            tone_index: 8,
            dcs_index: 10,
            ctcss_index: 8,
            offset_hz: 600_000,
            mode: Mode::Fm,
            lockout: false,
        };
        let wire = Command::SetBuf {
            band: Band::A,
            state: state.clone(),
        }
        .encode();
        let r = parse_reply(&Command::GetBuf(Band::A), &wire).unwrap();
        assert_eq!(r, Reply::Band(Band::A, state));
    }

    #[test]
    fn simple_reads() {
        assert_eq!(
            parse_reply(&Command::GetPower(Band::A), "PC 0,2").unwrap(),
            Reply::Power(Band::A, Power::Low)
        );
        assert_eq!(
            parse_reply(&Command::GetVolume(Band::B), "AG 1,2A").unwrap(),
            Reply::Volume(Band::B, 0x2A)
        );
        assert_eq!(
            parse_reply(&Command::GetSquelch(Band::A), "SQ 0,0A").unwrap(),
            Reply::Squelch(Band::A, 0x0A)
        );
        assert_eq!(
            parse_reply(&Command::Busy(Band::A), "BY 0,1").unwrap(),
            Reply::Busy(Band::A, true)
        );
        assert_eq!(
            parse_reply(&Command::SMeter(Band::B), "SM 1,4").unwrap(),
            Reply::SMeter(Band::B, 4)
        );
        assert_eq!(parse_reply(&Command::Tnc, "TNC 1").unwrap(), Reply::Tnc(1));
        assert_eq!(
            parse_reply(&Command::GetBandControl, "BC 1,0").unwrap(),
            Reply::BandControl {
                control: Band::B,
                tx: Band::A
            }
        );
        assert_eq!(
            parse_reply(&Command::SetTnc(1), "TNC 1").unwrap(),
            Reply::Ack
        );
    }

    #[test]
    fn short_buf_is_a_bad_reply() {
        assert!(matches!(
            parse_reply(&Command::GetBuf(Band::A), "BUF 0,000"),
            Err(RadioError::BadReply { .. })
        ));
    }
}
