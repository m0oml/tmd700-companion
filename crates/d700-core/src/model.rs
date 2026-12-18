//! Plain data types for what the radio reports and accepts.

/// The radio has two bands: A and B. On the wire they are `0` and `1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Band {
    A,
    B,
}

impl Band {
    pub fn digit(self) -> u8 {
        match self {
            Band::A => 0,
            Band::B => 1,
        }
    }
    pub fn from_digit(d: &str) -> Option<Band> {
        match d {
            "0" => Some(Band::A),
            "1" => Some(Band::B),
            _ => None,
        }
    }
}

/// Transmit power. Wire values 0/1/2. About 50 W (VHF) or 35 W (UHF) / ~10 W / ~5 W.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Power {
    High,
    Medium,
    Low,
}

impl Power {
    pub fn digit(self) -> u8 {
        match self {
            Power::High => 0,
            Power::Medium => 1,
            Power::Low => 2,
        }
    }
    pub fn from_digit(d: &str) -> Option<Power> {
        match d {
            "0" => Some(Power::High),
            "1" => Some(Power::Medium),
            "2" => Some(Power::Low),
            _ => None,
        }
    }
}

/// The radio does FM and AM only. There is no SSB.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Fm,
    Am,
}

/// Repeater shift direction (`h` field of BUF).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shift {
    Simplex,
    Plus,
    Minus,
}

/// Tuning steps, wire values 0-9 (kHz). The smallest is 5 kHz.
pub const STEPS_KHZ: [f64; 10] = [5.0, 6.25, 10.0, 12.5, 15.0, 20.0, 25.0, 30.0, 50.0, 100.0];

/// What `BUF b,...` reports for one band. Field order follows K7JAR/F6DQM:
/// `ccc,fffffffffff,s,h,r,t,c,d,nn,dddd,cc,ooooooooo,a,l`.
#[derive(Debug, Clone, PartialEq)]
pub struct BandState {
    /// Memory channel text as sent ("000" for VFO, "001"-"200", "L0".."U9").
    pub channel: String,
    pub freq_hz: u64,
    pub step_index: u8,
    pub shift: Shift,
    pub reverse: bool,
    pub tone: bool,
    pub ctcss: bool,
    pub dcs: bool,
    pub tone_index: u8,
    pub dcs_index: u16,
    pub ctcss_index: u8,
    pub offset_hz: u64,
    pub mode: Mode,
    pub lockout: bool,
}

impl BandState {
    pub fn step_khz(&self) -> Option<f64> {
        STEPS_KHZ.get(self.step_index as usize).copied()
    }
}

/// Format a frequency as the 11-digit Hz string used on the wire.
pub fn freq11(hz: u64) -> String {
    format!("{hz:011}")
}
