//! Serve the demo UI with a live header from the radio's panel jack.
//!
//!   cargo run -p d700-panel --bin d700_live -- <panel-adapter-port> [http-port]
//!   cargo run -p d700-panel --bin d700_live -- --sim [http-port]     (no radio: simulated body)
//!   then open http://127.0.0.1:8700/
//!
//! It wakes the radio (speaker pop), keeps the heartbeat going, and shows the frequencies and flags.
//! The buttons press only named keys (CALL, A/B, F, scan start/stop). Ctrl-C stops it and the
//! radio drops to standby. Use the 5 V panel adapter, never the RS-232 one.
use d700_panel::{web, PanelLink, SerialTransport};
use std::net::TcpListener;

fn main() {
    let mut a = std::env::args().skip(1);
    let port = a.next().unwrap_or_else(|| {
        eprintln!("usage: d700_live <port> [http-port]");
        std::process::exit(2)
    });
    let http: u16 = a.next().and_then(|s| s.parse().ok()).unwrap_or(8700);
    let handle = if port == "--sim" {
        println!("simulated body, no radio attached");
        PanelLink::new(d700_panel::sim::SimBody::new()).spawn()
    } else {
        let t = SerialTransport::open(&port, d700_core::panel::BAUD).expect("open serial port");
        println!("waking the radio...");
        PanelLink::new(t).spawn()
    }
    .unwrap_or_else(|e| {
        eprintln!("could not wake the radio: {e}");
        std::process::exit(1)
    });
    let listener = TcpListener::bind(("127.0.0.1", http)).expect("bind");
    println!("open http://127.0.0.1:{http}/   (Ctrl-C to stop)");
    web::serve(&handle, listener, http);
}
