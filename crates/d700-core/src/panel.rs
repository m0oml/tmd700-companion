//! The panel (head) link: frames the TM-D700 body sends to, and expects from, its front panel.
//!
//! **Everything here was learned by experiment** on a real radio with no head fitted. It is
//! documented in `docs/PANEL-LINK-RESEARCH.md`, together with how sure each item is. Where a field
//! is only a guess, the code says so. Plain data and string handling only, no serial port code.
//!
//! Link: 57600 baud, 8N1, frames end in CR (0x0D). Body to head frame: one command character
//! followed by an ASCII payload. `FF` alone is the heartbeat ping, which the head must answer
//! with `FF 0D`.

use crate::model::{Band, Power, Shift};

/// What a band's tone setting is (panel fields `@`/`A`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToneMode {
    Off,
    Tone,
    Ctcss,
    Dcs,
}
use std::collections::BTreeMap;

pub const BAUD: u32 = 57_600;
pub const CR: u8 = 0x0D;

/// Heartbeat: the body sends this about every 1.4 s; answer each one with the same frame.
pub const PING: [u8; 2] = [0xFF, CR];
/// Throw-away first frame. The first byte after a quiet spell only wakes the body's UART.
pub const WAKE: [u8; 2] = [0xFF, CR];
/// Power-on / initialise. Send about 0.15 s after [`WAKE`]; the body then sends its start-up dump.
pub const POWER_ON: [u8; 3] = [0x80, 0x31, CR];
/// Power off: the single byte `0x13` plus `CR`. Found 2026-12-21: from a woken radio any frame containing
/// the byte `0x13` (tried alone, after `C4`, `C5` and `30`) stops the heartbeat pings at once and puts the
/// radio in standby; `0x11` does not bring it back. It is most likely the head's POWER key code. Wake it
/// again with [`WAKE`] and [`POWER_ON`]. Never put `0x13` in any other frame or sweep.
pub const POWER_OFF: [u8; 2] = [0x13, CR];
/// Lead byte of the tuning-knob frame (see [`knob_frame`]).
pub const KNOB_LEAD: u8 = 0x8F;

/// The tuning knob: `8F` + two ASCII hex digits + `CR`, the digits being a signed 8-bit step count
/// (two's complement, uppercase): `+1` is `8F 30 31 0D`, `-1` is `8F 46 46 0D`, `0` does nothing.
/// Found 2026-12-21 and checked on a real radio against COM `BUF`: it acts on the control band, moves the
/// VFO by that many tuning steps (wrapping at the programmable-VFO edges), steps memory channels in
/// memory mode, and in call mode copies the call channel to the VFO then steps. Same ASCII-hex payload
/// style as the squelch and volume frames. Never send fewer or more than two digits.
pub fn knob_frame(steps: i8) -> [u8; 4] {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let b = steps as u8;
    [
        KNOB_LEAD,
        HEX[(b >> 4) as usize],
        HEX[(b & 15) as usize],
        CR,
    ]
}

/// Delay between [`WAKE`] and [`POWER_ON`], in milliseconds.
pub const WAKE_DELAY_MS: u64 = 150;

/// Split `buf` into complete CR-terminated frames (without the CR). Returns the frames and how
/// many bytes were consumed; the rest is an incomplete frame to keep for the next read.
pub fn split_frames(buf: &[u8]) -> (Vec<Vec<u8>>, usize) {
    let mut frames = Vec::new();
    let mut start = 0;
    for (i, &b) in buf.iter().enumerate() {
        if b == CR {
            frames.push(buf[start..i].to_vec());
            start = i + 1;
        }
    }
    (frames, start)
}

/// One decoded body-to-head frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// `FF` alone: heartbeat ping. Answer with [`PING`].
    Ping,
    /// Empty frame: the lone `0D` the body sends in reply to a head byte while it is asleep.
    WakeAck,
    /// `;n`: a key beep. 1 = normal key press, 2 = a second beep type (meaning of 2 is a guess).
    Beep(u8),
    /// `d`: power-on message text (the default is "HELLO !!").
    PowerOnMessage(String),
    /// `N`: band A frequency, `O`: band B frequency, in Hz. `flag` is the first payload character.
    Frequency { band: Band, hz: u64, flag: char },
    /// `R`: band A text field, `S`: band B text field (8 characters, shows e.g. "CALL").
    BandText { band: Band, text: String },
    /// `J` (band A) / `K` (band B): 1 when the squelch is open (likely, from the squelch test).
    SquelchOpen { band: Band, open: bool },
    /// `I`: scan flag, "800" while a scan is running, "000" otherwise (likely).
    Scan(String),
    /// `F`: band A reverse flag (checked over COM; band B's is `G`).
    ReverseA(bool),
    /// `@`: band A tone mode (checked over COM): 0 off, 1 tone, 2 CTCSS, 3 DCS. Band B uses `A`.
    ToneA(u8),
    /// `C`: band B transmit power (checked over COM): 0 High, 1 Medium, 2 Low. Band A uses `B`. The
    /// key `0x8A` cycles the control band's power, like the LOW key.
    PowerLevel(Power),
    /// Any other frame: command character and raw payload. Most of the dump is still undecoded.
    Other { code: char, payload: String },
}

/// Decode `001` / `1` style 0/1 payloads.
fn payload_flag(p: &str) -> bool {
    p.trim().chars().next().is_some_and(|c| c != '0')
}

/// Parse the frequency payload, for example `"0145.500  "` or `"0 88.5"`: first character is a
/// flag, the rest is megahertz with a decimal point.
fn parse_freq(payload: &str) -> Option<(char, u64)> {
    let mut chars = payload.chars();
    let flag = chars.next()?;
    let mhz: f64 = chars.as_str().trim().parse().ok()?;
    Some((flag, (mhz * 1_000_000.0).round() as u64))
}

/// Decode one frame (CR removed). Never fails: unknown frames come back as [`Frame::Other`].
pub fn parse_frame(bytes: &[u8]) -> Frame {
    if bytes.is_empty() {
        return Frame::WakeAck;
    }
    if bytes == [0xFF] {
        return Frame::Ping;
    }
    let code = bytes[0] as char;
    let payload: String = bytes[1..].iter().map(|&b| b as char).collect();
    let other = || Frame::Other {
        code,
        payload: payload.clone(),
    };
    match code {
        ';' => payload
            .trim()
            .parse()
            .map(Frame::Beep)
            .unwrap_or_else(|_| other()),
        'd' => Frame::PowerOnMessage(payload.clone()),
        'N' | 'O' => {
            let band = if code == 'N' { Band::A } else { Band::B };
            parse_freq(&payload).map_or_else(other, |(flag, hz)| Frame::Frequency {
                band,
                hz,
                flag,
            })
        }
        'R' | 'S' => {
            let band = if code == 'R' { Band::A } else { Band::B };
            // First payload character is a flag, the rest is the 8-character text.
            let text: String = payload
                .chars()
                .skip(1)
                .collect::<String>()
                .trim_end()
                .to_string();
            Frame::BandText { band, text }
        }
        'J' | 'K' => Frame::SquelchOpen {
            band: if code == 'J' { Band::A } else { Band::B },
            open: payload_flag(&payload),
        },
        'I' => Frame::Scan(payload.clone()),
        'F' => Frame::ReverseA(payload_flag(&payload)),
        '@' => payload
            .trim()
            .parse()
            .map(Frame::ToneA)
            .unwrap_or_else(|_| other()),
        'C' => Power::from_digit(payload.trim()).map_or_else(other, Frame::PowerLevel),
        _ => other(),
    }
}

/// What a head can send. Keys are the single-byte codes found by sweeping; only a few are
/// identified. See the research note before trusting a name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// `0x85`: very likely the CALL key (the band text became "CALL").
    Call,
    /// `0x88`: the TONE key (field `A`, band B's tone mode, cycles 0, 1, 2 on each press, and `A` was
    /// confirmed over COM to be the tone mode: 0 off, 1 tone, 2 CTCSS, 3 DCS).
    Tone,
    /// `0x89`: the REV key: toggles band A's reverse flag (checked with `BUF` over COM). It was
    /// previously guessed to be F.
    Reverse,
    /// `0x8D`: selects band A as the control band (the band the other keys act on).
    ControlA,
    /// `0x8E`: selects band B as the control band.
    ControlB,
    /// `0x9D`: [VOL A] held: toggles the single-band display (bit 2 of field `=`). It is not a transmit
    /// key (tested 2026-12-24: `=` 3 -> 7 -> 3, band A never transmitted; confirmed by the KWControlHead
    /// capture notes). The real head sends it after the knob has been held for about 1 s.
    SingleBandA,
    /// `0x9E`: [VOL B] held: the same toggle from band B's knob.
    SingleBandB,
    /// `0x99`: [REV] held (ASC, automatic simplex checker). Only works after `0x89` has been sent first, as
    /// the real head does on key-down: `89` then `99` gave field `F` = 2 (tested 2026-12-24).
    ReverseLong,
    /// `0x83`: probably VFO (guess: on band B it showed the VFO frequency 439.450 and set field `A` to 1).
    Vfo,
    /// `0x84`: probably MR (guess: on band B it recalled a stored 430.000 memory and set `A` to 0).
    Mr,
    /// `0x8A`: likely the LOW key (cycles transmit power High, Medium, Low).
    Low,
    /// `0x93` / `0x95`: start a band B scan / call scan (receive only). `0x94` / `0x96` clear it.
    ScanStart,
    ScanStop,
    /// Any other key code found by the sweep, name unknown.
    /// `0x87`: the [F] key (found 2026-12-21: with the Transceiver Lock on it and `0x86` are the only keys
    /// the radio still accepts). Tap it, then a multi-function key: with F first, `0x8A` is STEP.
    Function,
    /// `0x86`: the [MHz] key. [F] then [MHz] toggles the Transceiver Lock (see the research note); while the
    /// lock is on every other key is answered with a `g` frame and ignored.
    Mhz,
    /// `0x8B`: probably the MUTE key (toggles field `5` bit 2).
    Mute,
    /// `0x8C`: [OK] while a setting is being changed (confirmed: it commits the step size); when no
    /// setting is open it toggles the control band like the CTRL key.
    Ok,
    /// `0x82`: [MNU]: opens and closes the menu (field `2` = 2 while open).
    Menu,
    /// `0x81`: cancels a menu edit and closes the menu. The same code is the [PM] modifier outside the
    /// menu (see `Pm`).
    Escape,
    /// `0x81`: [PM] modifier; the next key `0x88`..`0x8C` recalls PM1..PM5.
    Pm,
    /// `0x97`: [F] held for 1 s; the next key is read in the second row (`0x84` TNC, `0x88` LIST,
    /// `0x89` terminal, `0x8B` MSG, `0x8C` POS).
    FunctionLong,
    Code(u8),
}

impl Key {
    pub fn code(self) -> u8 {
        match self {
            Key::Call => 0x85,
            Key::Tone => 0x88,
            Key::Reverse => 0x89,
            Key::Low => 0x8A,
            Key::ControlA => 0x8D,
            Key::ControlB => 0x8E,
            Key::SingleBandA => 0x9D,
            Key::SingleBandB => 0x9E,
            Key::ReverseLong => 0x99,
            Key::Function => 0x87,
            Key::Mhz => 0x86,
            Key::Mute => 0x8B,
            Key::Ok => 0x8C,
            Key::Menu => 0x82,
            Key::Escape => 0x81,
            Key::Pm => 0x81,
            Key::FunctionLong => 0x97,
            Key::Vfo => 0x83,
            Key::Mr => 0x84,
            Key::ScanStart => 0x93,
            Key::ScanStop => 0x94,
            Key::Code(c) => c,
        }
    }
    /// The frame to send: key code then CR.
    pub fn frame(self) -> [u8; 2] {
        [self.code(), CR]
    }
}

/// Highest squelch level sent. The head's knob reports 0 to 31. Tested 2026-12-24 on band A against
/// the dummy load's noise (`J` flag, three runs each): 0x00 open; 0x08, 0x10, 0x1F and 0x20 closed;
/// 0x21 and anything above, up to 0x3F, **open the squelch again** (the radio treats them as invalid).
pub const SQUELCH_MAX: u8 = 0x1F;

/// Squelch level frame. `C0` = band A, `C2` = band B (confirmed by the busy flags `J` and `K`).
/// `level` is two hex digits on the wire, clamped to [`SQUELCH_MAX`]. 0x00 opens the squelch.
pub fn squelch_frame(band: Band, level: u8) -> Vec<u8> {
    let lead = match band {
        Band::A => 0xC0,
        Band::B => 0xC2,
    };
    let mut f = vec![lead];
    f.extend(format!("{:02X}", level.min(SQUELCH_MAX)).bytes());
    f.push(CR);
    f
}

/// Volume frame: `C1` and `C3` (likely, from a listening test, higher is louder). Which of them is
/// which band is **not known yet**, so the caller picks the channel. **`0x3F` is very loud.**
pub fn volume_frame(channel: VolumeChannel, level: u8) -> Vec<u8> {
    let lead = match channel {
        VolumeChannel::C1 => 0xC1,
        VolumeChannel::C3 => 0xC3,
    };
    let mut f = vec![lead];
    f.extend(format!("{:02X}", level.min(0x3F)).bytes());
    f.push(CR);
    f
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VolumeChannel {
    C1,
    C3,
}

/// Running state built from body frames.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PanelState {
    pub power_on_message: Option<String>,
    pub freq_a_hz: Option<u64>,
    pub freq_b_hz: Option<u64>,
    pub text_a: Option<String>,
    pub text_b: Option<String>,
    pub squelch_open_a: Option<bool>,
    pub squelch_open_b: Option<bool>,
    pub scanning: Option<bool>,
    pub reverse_a: Option<bool>,
    pub tone_a: Option<u8>,
    pub power: Option<Power>,
    /// Latest raw payload of every state frame, keyed by its command character. Lets a UI show fields
    /// we have not decoded. Bitfield-like ones seen so far: `4` (bits 1, 2, 8 toggled by keys 87,
    /// 97, 81), `5` (2/0, key 8B), `2` (0/2, key 82), `=` (3-bit mode, keys 8C-8E, 9D, 9E) and
    /// `A` (0/1/2, key 88; also 83/84), all unnamed so far.
    pub fields: BTreeMap<char, String>,
    /// Multi-line screens, keyed by frame code then row: `o` (APRS list rows 1-5; text is
    /// `<n>:<call> hh:mm <status>`), `r` (message lines 1-5), `y` (terminal lines 1-5) and the backtick
    /// frames (station detail fields, keyed by their first character).
    pub lines: BTreeMap<char, BTreeMap<char, String>>,
    /// Visual scan bars: position (0..=60) to level digit.
    pub visual: BTreeMap<u8, u8>,
    pub beeps: u32,
    pub pings: u32,
}

/// One APRS station as the radio's detail screen shows it. Strings are as displayed (trimmed).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StationDetail {
    /// Position in the radio's packet list (field `0`).
    pub index: Option<u32>,
    pub callsign: String,
    /// Time last heard, `hh:mm` (field `2`).
    pub heard: String,
    /// Field `3`: not understood (looks like a flag digit plus an APRS symbol table and code).
    pub raw3: String,
    pub grid: String,
    /// Distance from the radio's own position; `----km` when the radio has no position set.
    pub distance: String,
    /// Bearing from the radio's own position in degrees (field `A`, three digits); `---` without a position.
    pub bearing: String,
    pub latitude: String,
    pub longitude: String,
    pub comment: String,
    /// FIXED, MOVING, Mic-E, WEATHER, OBJECT, STATUS, TM-D700, TH-D7, COMPRESS, GOOD/RMC.
    pub kind: String,
    /// Field `C`: PHG for fixed stations, course and speed for moving ones, `from:<call>` for objects.
    pub extra: String,
}

impl PanelState {
    /// Decode one raw frame (CR removed), remember its raw payload and fold it in.
    /// Returns `true` if a heartbeat answer is due.
    pub fn apply_bytes(&mut self, raw: &[u8]) -> bool {
        if let Some(&c) = raw.first() {
            if c != 0xFF && c != b';' {
                let payload: String = raw[1..].iter().map(|&b| b as char).collect();
                self.fields.insert(c as char, payload.clone());
                self.fold_screen_line(c as char, &payload);
            }
        }
        self.apply(&parse_frame(raw))
    }

    /// Keep the rows of the multi-line screens and the visual-scan bars.
    fn fold_screen_line(&mut self, code: char, payload: &str) {
        let mut ch = payload.chars();
        match code {
            // `o1<row><text>` and `r1<row><text>`: the page digit, the row digit, then the text
            'o' | 'r' => {
                if let (Some(_), Some(row)) = (ch.next(), ch.next()) {
                    self.lines.entry(code).or_default().insert(row, ch.as_str().replace('\0', " "));
                }
            }
            // `y<row><text>` and `` `<field><text> ``
            'y' | '`' => {
                if let Some(row) = ch.next() {
                    self.lines.entry(code).or_default().insert(row, ch.as_str().replace('\0', " "));
                }
            }
            // `9<pos hex 2><level>`
            '9' if payload.len() == 3 => {
                if let (Ok(pos), Ok(level)) = (
                    u8::from_str_radix(&payload[..2], 16),
                    u8::from_str_radix(&payload[2..], 16),
                ) {
                    self.visual.insert(pos, level);
                }
            }
            _ => {}
        }
    }

    /// Tone mode of a band (fields `@` for A and `A` for B, checked over COM).
    pub fn tone_mode(&self, band: Band) -> Option<ToneMode> {
        let v = self.field_bits(if band == Band::A { '@' } else { 'A' })?;
        Some(match v {
            0 => ToneMode::Off,
            1 => ToneMode::Tone,
            2 => ToneMode::Ctcss,
            3 => ToneMode::Dcs,
            _ => return None,
        })
    }

    /// Offset direction of a band (fields `D` for A and `E` for B, checked over COM).
    pub fn shift(&self, band: Band) -> Option<Shift> {
        match self.field_bits(if band == Band::A { 'D' } else { 'E' })? {
            0 => Some(Shift::Simplex),
            1 => Some(Shift::Plus),
            2 => Some(Shift::Minus),
            _ => None,
        }
    }

    /// Reverse flag of a band (fields `F` for A and `G` for B, checked over COM).
    pub fn reverse(&self, band: Band) -> Option<bool> {
        Some(self.field_bits(if band == Band::A { 'F' } else { 'G' })? != 0)
    }

    /// Transmit power of a band (fields `B` for A and `C` for B, checked over COM).
    pub fn tx_power(&self, band: Band) -> Option<Power> {
        Power::from_digit(
            self.fields
                .get(&if band == Band::A { 'B' } else { 'C' })?
                .trim(),
        )
    }

    /// Control band (the band the other keys act on), from bit 1 of field `=`: set = band B.
    /// Verified 2026-12-24 with the COM `BC` command: `=` 0, 1, 3 read `BC 0,0`, `0,1`, `1,1`.
    pub fn control_band(&self) -> Option<Band> {
        Some(if self.field_bits('=')? & 2 != 0 { Band::B } else { Band::A })
    }

    /// TX ("PTT") band, from bit 0 of field `=`: set = band B (same `BC` check as above; `BC x,y` has
    /// y = 1 when band B transmits). Keys `8D`/`8E` move both bits, `8C` moves only the control bit.
    pub fn tx_band(&self) -> Option<Band> {
        Some(if self.field_bits('=')? & 1 != 0 { Band::B } else { Band::A })
    }

    /// Single-band display, from bit 2 of field `=` (toggled by the held volume keys `9D`/`9E`; the COM
    /// `DL 0` command sets the same bit).
    pub fn single_band(&self) -> Option<bool> {
        Some(self.field_bits('=')? & 4 != 0)
    }

    /// The active programmable memory (PM) number 1 to 5, from tag `7` (`10` = PM 1 ... `50` = PM 5), or
    /// `None` while the radio runs its plain settings (`00`). Tested 2026-12-26 by recalling PM 1, 2 and 5
    /// and from the 2026-12-24 survey (PM 3 read `30`).
    pub fn active_pm(&self) -> Option<u8> {
        let n = self.fields.get(&'7')?.trim().chars().next()?.to_digit(10)?;
        (1..=5).contains(&n).then_some(n as u8)
    }

    /// The highlighted row (1 to 5) of the APRS station list, from the first digit after the `o`. Every
    /// list row frame is `o<cursor><row><text>`, and moving the cursor sends a bare `o<cursor>` first, then
    /// the whole list again (tested 2026-12-24: knob `-1` moved the cursor from row 1 down to 2, 3, 4).
    pub fn aprs_cursor(&self) -> Option<u8> {
        self.fields.get(&'o')?.chars().next()?.to_digit(10).filter(|d| (1..=5).contains(d)).map(|d| d as u8)
    }

    /// The APRS station detail screen (field `2` = `N`), from the backtick frames `` `<field><text> ``.
    /// Field meanings were taken from a decoded capture by another project and checked here against the
    /// radio's own screen text for FIXED, OBJECT and GOOD/RMC stations. `None` before the first frame.
    pub fn station_detail(&self) -> Option<StationDetail> {
        let l = self.lines.get(&'`')?;
        let g = |k: char| {
            l.get(&k)
                .map(|t| t.replace('\u{df}', "\u{b0}").trim_matches(|c: char| c == ' ' || c == '\0').to_string())
                .unwrap_or_default()
        };
        if l.get(&'1').is_none() {
            return None;
        }
        Some(StationDetail {
            index: g('0').parse().ok(),
            callsign: g('1'),
            heard: g('2'),
            raw3: g('3'),
            grid: g('4'),
            distance: g('5'),
            bearing: g('A'),
            latitude: g('7'),
            longitude: g('8'),
            comment: g('9'),
            kind: g('B'),
            extra: g('C'),
        })
    }

    /// A stored field's payload read as one hexadecimal number, for the bitfield-like fields.
    pub fn field_bits(&self, code: char) -> Option<u32> {
        u32::from_str_radix(self.fields.get(&code)?.trim(), 16).ok()
    }

    /// The menu item on screen, from the `b` frame (`b0 G I S L 00`): `(group, item, sub, level)`
    /// as the raw characters, or `None` while the menu is closed. Menu number is `G-I-S` for group 1
    /// and `G-S` for groups 2 and 3. Level 0 and 1 are lists, 2 shows a value, 3 is editing.
    pub fn menu_address(&self) -> Option<(char, char, char, char)> {
        if self.field_bits('2') != Some(2) {
            return None;
        }
        let mut c = self.fields.get(&'b')?.chars();
        c.next()?;
        Some((c.next()?, c.next()?, c.next()?, c.next()?))
    }

    /// The value text of the menu item on screen (the `c` frame, `000` then 15 right-aligned characters).
    pub fn menu_value(&self) -> Option<String> {
        let v = self.fields.get(&'c')?;
        Some(v.get(3..)?.trim().to_string())
    }

    /// Memory channel shown in the `P` frame: its marker (`<` stored, `:` empty, `0` recalled,
    /// `8` tone index) and the number text.
    pub fn memory_channel(&self) -> Option<(char, u32)> {
        let p = self.fields.get(&'P')?;
        let mut c = p.chars();
        let marker = c.next()?;
        let n: u32 = c.as_str().trim().parse().ok()?;
        Some((marker, n))
    }

    /// Whether a band is transmitting (`J` for band A and `K` for band B are 2 while transmitting).
    pub fn transmitting(&self, band: Band) -> bool {
        self.field_bits(if band == Band::A { 'J' } else { 'K' }) == Some(2)
    }

    /// Fold one frame in. Returns `true` if a pinged heartbeat answer is due.
    pub fn apply(&mut self, frame: &Frame) -> bool {
        match frame {
            Frame::Ping => {
                self.pings += 1;
                return true;
            }
            Frame::Beep(_) => self.beeps += 1,
            Frame::PowerOnMessage(m) => self.power_on_message = Some(m.trim_end().to_string()),
            Frame::Frequency {
                band: Band::A, hz, ..
            } => self.freq_a_hz = Some(*hz),
            Frame::Frequency {
                band: Band::B, hz, ..
            } => self.freq_b_hz = Some(*hz),
            Frame::BandText {
                band: Band::A,
                text,
            } => self.text_a = Some(text.clone()),
            Frame::BandText {
                band: Band::B,
                text,
            } => self.text_b = Some(text.clone()),
            Frame::SquelchOpen {
                band: Band::A,
                open,
            } => self.squelch_open_a = Some(*open),
            Frame::SquelchOpen {
                band: Band::B,
                open,
            } => self.squelch_open_b = Some(*open),
            Frame::Scan(p) => self.scanning = Some(p.trim() != "000" && !p.trim().is_empty()),
            Frame::ReverseA(f) => self.reverse_a = Some(*f),
            Frame::ToneA(b) => self.tone_a = Some(*b),
            Frame::PowerLevel(p) => self.power = Some(*p),
            Frame::WakeAck | Frame::Other { .. } => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A slice of the real start-up dump captured from the radio (2026-12-20).
    const DUMP: &[u8] = b"01\ri\r;2\r\xcc6\rj0\rdHELLO !!\r12\r50\rR0        \rN0145.500  \rP0   \rS0        \rO0433.500  \rQ0   \r\xff0\r\xff\r";

    #[test]
    fn splits_the_dump_into_frames_and_keeps_a_partial_tail() {
        let (frames, used) = split_frames(DUMP);
        assert_eq!(used, DUMP.len());
        assert_eq!(frames[0], b"01");
        assert_eq!(frames.last().unwrap(), &[0xFF]);
        let (f2, used2) = split_frames(b"N0145.5");
        assert!(f2.is_empty() && used2 == 0);
    }

    #[test]
    fn decodes_the_start_up_dump_into_state() {
        let mut st = PanelState::default();
        let (frames, _) = split_frames(DUMP);
        let mut answers = 0;
        for f in &frames {
            if st.apply(&parse_frame(f)) {
                answers += 1;
            }
        }
        assert_eq!(st.power_on_message.as_deref(), Some("HELLO !!"));
        assert_eq!(st.freq_a_hz, Some(145_500_000));
        assert_eq!(st.freq_b_hz, Some(433_500_000));
        assert_eq!(st.text_a.as_deref(), Some(""));
        assert_eq!(st.beeps, 1);
        assert_eq!(answers, 1); // the trailing FF ping
    }

    #[test]
    fn decodes_frequencies_seen_on_the_radio() {
        assert_eq!(
            parse_frame(b"N0 88.5"),
            Frame::Frequency {
                band: Band::A,
                hz: 88_500_000,
                flag: '0'
            }
        );
        assert_eq!(
            parse_frame(b"O0432.325  "),
            Frame::Frequency {
                band: Band::B,
                hz: 432_325_000,
                flag: '0'
            }
        );
    }

    #[test]
    fn decodes_flags_and_text() {
        assert_eq!(
            parse_frame(b"R0CALL    "),
            Frame::BandText {
                band: Band::A,
                text: "CALL".into()
            }
        );
        assert_eq!(
            parse_frame(b"J1"),
            Frame::SquelchOpen {
                band: Band::A,
                open: true
            }
        );
        assert_eq!(
            parse_frame(b"K0"),
            Frame::SquelchOpen {
                band: Band::B,
                open: false
            }
        );
        assert_eq!(parse_frame(b"F1"), Frame::ReverseA(true));
        assert_eq!(parse_frame(b"@2"), Frame::ToneA(2));
        assert_eq!(parse_frame(b";1"), Frame::Beep(1));
        assert_eq!(parse_frame(b""), Frame::WakeAck);
        assert_eq!(parse_frame(&[0xFF]), Frame::Ping);
    }

    #[test]
    fn power_level_and_raw_fields_are_kept() {
        let mut st = PanelState::default();
        for f in [&b"C1"[..], b"40", b"=7", b"A2", b"R0CALL    "] {
            st.apply_bytes(f);
        }
        assert_eq!(st.power, Some(Power::Medium));
        assert_eq!(st.field_bits('4'), Some(0));
        assert_eq!(st.field_bits('='), Some(7));
        assert_eq!(st.fields.get(&'A').map(String::as_str), Some("2"));
        assert_eq!(st.text_a.as_deref(), Some("CALL"));
        st.apply_bytes(b"C2");
        assert_eq!(st.power, Some(Power::Low));
        assert_eq!(Key::Low.frame(), [0x8A, 0x0D]);
        assert_eq!((Key::Vfo.code(), Key::Mr.code()), (0x83, 0x84));
    }

    #[test]
    fn per_band_settings_come_from_their_fields() {
        // Field letters were mapped over COM on the real radio (2026-12-21).
        let mut st = PanelState::default();
        for f in [&b"@2"[..], b"A3", b"D1", b"E2", b"F1", b"G0", b"B2", b"C0"] {
            st.apply_bytes(f);
        }
        assert_eq!(st.tone_mode(Band::A), Some(ToneMode::Ctcss));
        assert_eq!(st.tone_mode(Band::B), Some(ToneMode::Dcs));
        assert_eq!(
            (st.shift(Band::A), st.shift(Band::B)),
            (Some(Shift::Plus), Some(Shift::Minus))
        );
        assert_eq!(
            (st.reverse(Band::A), st.reverse(Band::B)),
            (Some(true), Some(false))
        );
        assert_eq!(
            (st.tx_power(Band::A), st.tx_power(Band::B)),
            (Some(Power::Low), Some(Power::High))
        );
        assert_eq!(PanelState::default().tone_mode(Band::A), None);
    }

    #[test]
    fn tag_7_is_the_active_pm_number() {
        let mut s = PanelState::default();
        assert_eq!(s.active_pm(), None);
        for (frame, want) in [("750", Some(5)), ("710", Some(1)), ("720", Some(2)), ("730", Some(3)), ("700", None)] {
            s.apply_bytes(frame.as_bytes());
            assert_eq!(s.active_pm(), want, "{frame}");
        }
    }

    #[test]
    fn control_and_tx_band_come_from_the_equals_field() {
        // Bits: 1 = PTT on B, 2 = control on B, 4 = single-band display. Sequence seen on the radio with
        // the COM `BC` readings: 0 (BC 0,0) -8E-> 3 (1,1) -8C-> 1 (0,1); 3 -9D-> 7 -9D-> 3.
        let mut st = PanelState::default();
        let cases = [
            (b"=0", Band::A, Band::A, false),
            (b"=1", Band::A, Band::B, false),
            (b"=2", Band::B, Band::A, false),
            (b"=3", Band::B, Band::B, false),
            (b"=4", Band::A, Band::A, true),
            (b"=7", Band::B, Band::B, true),
        ];
        for (frame, ctrl, tx, single) in cases {
            st.apply_bytes(frame);
            assert_eq!(st.control_band(), Some(ctrl), "{frame:?}");
            assert_eq!(st.tx_band(), Some(tx), "{frame:?}");
            assert_eq!(st.single_band(), Some(single), "{frame:?}");
        }
        assert_eq!(PanelState::default().control_band(), None);
        assert_eq!(
            (
                Key::ControlA.code(),
                Key::ControlB.code(),
                Key::SingleBandA.code(),
                Key::SingleBandB.code()
            ),
            (0x8D, 0x8E, 0x9D, 0x9E)
        );
    }

    #[test]
    fn scan_flag_tracks_800_and_000() {
        let mut st = PanelState::default();
        st.apply(&parse_frame(b"I800"));
        assert_eq!(st.scanning, Some(true));
        st.apply(&parse_frame(b"I000"));
        assert_eq!(st.scanning, Some(false));
    }

    #[test]
    fn unknown_frames_are_kept_not_dropped() {
        assert_eq!(
            parse_frame(b"b0161000"),
            Frame::Other {
                code: 'b',
                payload: "0161000".into()
            }
        );
        assert_eq!(
            parse_frame(b"N0nonsense"),
            Frame::Other {
                code: 'N',
                payload: "0nonsense".into()
            }
        );
    }

    #[test]
    fn builds_head_frames_as_sent_in_the_experiments() {
        assert_eq!(Key::Call.frame(), [0x85, 0x0D]);
        assert_eq!(squelch_frame(Band::A, 0x00), b"\xC000\r");
        assert_eq!(squelch_frame(Band::B, 0x10), b"\xC210\r");
        assert_eq!(squelch_frame(Band::A, 0x3F), b"\xC01F\r"); // above 0x20 would open the squelch
        assert_eq!(volume_frame(VolumeChannel::C1, 0x08), b"\xC108\r");
        assert_eq!(volume_frame(VolumeChannel::C3, 0xFF), b"\xC33F\r"); // capped at 0x3F
        assert_eq!(POWER_ON, [0x80, 0x31, 0x0D]);
        assert_eq!(POWER_OFF, [0x13, 0x0D]);
        // Checked on the real radio: 8F 30 31 = +1 step, 8F 46 46 = -1, 8F 31 30 = +16, 8F 30 30 = none.
        assert_eq!(knob_frame(1), [0x8F, 0x30, 0x31, 0x0D]);
        assert_eq!(knob_frame(-1), [0x8F, 0x46, 0x46, 0x0D]);
        assert_eq!(knob_frame(16), [0x8F, 0x31, 0x30, 0x0D]);
        assert_eq!(knob_frame(0), [0x8F, 0x30, 0x30, 0x0D]);
        assert_eq!(knob_frame(-16), [0x8F, 0x46, 0x30, 0x0D]);
        assert_eq!(knob_frame(i8::MIN), [0x8F, 0x38, 0x30, 0x0D]);
    }

    #[test]
    fn menu_memory_and_transmit_accessors() {
        let mut st = PanelState::default();
        st.apply_bytes(b"22");
        st.apply_bytes(b"b0112200");
        st.apply_bytes(b"c000          LEVEL  8");
        assert_eq!(st.menu_address(), Some(('1', '1', '2', '2')));
        assert_eq!(st.menu_value().as_deref(), Some("LEVEL  8"));
        st.apply_bytes(b"20");
        assert_eq!(st.menu_address(), None);
        st.apply_bytes(b"P<  2");
        assert_eq!(st.memory_channel(), Some(('<', 2)));
        st.apply_bytes(b"P:  3");
        assert_eq!(st.memory_channel(), Some((':', 3)));
        st.apply_bytes(b"J2");
        assert!(st.transmitting(Band::A));
        assert!(!st.transmitting(Band::B));
    }

    #[test]
    fn aprs_cursor_and_station_detail() {
        let mut st = PanelState::default();
        assert_eq!(st.aprs_cursor(), None);
        st.apply_bytes(b"o11 1:G3VXX\0\0\0\0 22:33 FIXED   ");
        assert_eq!(st.aprs_cursor(), Some(1));
        st.apply_bytes(b"o3"); // bare cursor move
        assert_eq!(st.aprs_cursor(), Some(3));
        assert_eq!(st.station_detail(), None);
        // Detail frames captured from the radio (a GOOD/RMC station, no own position set)
        for f in [
            &b"`0 4"[..], b"`D0", b"`1G1SPQ\0\0\0\0", b"`222:32", b"`31C03", b"`4IO90AR", b"`5----km", b"`60",
            b"`7N 50.44.01'\0\0", b"`8W001.56.23'\0\0", b"`9,280611,,,A*68    ", b"`A---", b"`BGOOD/RMC",
            b"`Ccse000. s000k      ",
        ] {
            st.apply_bytes(f);
        }
        st.apply_bytes(b"`7N 50\xdf44.01'\0\0");
        let d = st.station_detail().unwrap();
        assert_eq!(d.index, Some(4));
        assert_eq!((d.callsign.as_str(), d.heard.as_str(), d.grid.as_str()), ("G1SPQ", "22:32", "IO90AR"));
        assert_eq!(d.latitude, "N 50\u{b0}44.01'");
        assert_eq!((d.kind.as_str(), d.extra.as_str(), d.distance.as_str()), ("GOOD/RMC", "cse000. s000k", "----km"));
        assert_eq!(d.bearing, "---");
    }

    #[test]
    fn screen_lines_and_visual_bars() {
        let mut st = PanelState::default();
        st.apply_bytes(b"o11 1:M1ENA-9\0\0 22:33 MOVING  ");
        st.apply_bytes(b"o1510:M3GDW-14  22:28 MOVING  ");
        assert_eq!(st.lines[&'o'][&'1'], " 1:M1ENA-9   22:33 MOVING  ");
        assert!(st.lines[&'o'][&'5'].starts_with("10:M3GDW"));
        st.apply_bytes(b"`1MB7UW");
        assert_eq!(st.lines[&'`'][&'1'], "MB7UW");
        st.apply_bytes(b"y2cmd:");
        assert_eq!(st.lines[&'y'][&'2'], "cmd:");
        st.apply_bytes(b"91E0");
        st.apply_bytes(b"93C3");
        assert_eq!(st.visual[&0x1E], 0);
        assert_eq!(st.visual[&0x3C], 3);
    }
}
