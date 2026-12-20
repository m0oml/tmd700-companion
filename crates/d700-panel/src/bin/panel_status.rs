//! Wake the radio over the panel jack, keep it awake and print its state. Sends no keys, no volume,
//! no squelch, nothing that changes settings: only the wake sequence and heartbeat answers.
//!
//!   cargo run -p d700-panel --bin panel_status -- /dev/serial/by-id/usb-1a86_USB_Serial-if00-port0 20
use d700_panel::{PanelLink, SerialTransport};
use std::time::Duration;

fn main() {
    let mut a = std::env::args().skip(1);
    let port = a.next().unwrap_or_else(|| {
        eprintln!(
            "usage: panel_status <port> [seconds]   (the 5 V panel adapter, NOT the RS-232 one)"
        );
        std::process::exit(2)
    });
    let secs: u64 = a.next().and_then(|s| s.parse().ok()).unwrap_or(15);
    let t = SerialTransport::open(&port, d700_core::panel::BAUD).expect("open port");
    let mut link = PanelLink::new(t);
    println!("waking the body...");
    if let Err(e) = link.wake() {
        eprintln!("wake failed: {e}");
        std::process::exit(1);
    }
    let s = link.state().clone();
    println!(
        "awake. message {:?}, A {:?} Hz, B {:?} Hz",
        s.power_on_message, s.freq_a_hz, s.freq_b_hz
    );
    link.pump(Duration::from_secs(secs)).expect("pump");
    println!(
        "pings answered: {}. stopping, the radio will drop to standby.",
        link.state().pings
    );
}
