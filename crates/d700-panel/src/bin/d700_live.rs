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
use std::io::{BufRead, BufReader, Write};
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
    for stream in listener.incoming().flatten() {
        let mut r = BufReader::new(&stream);
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 {
            continue;
        }
        let mut it = line.split_whitespace();
        let (method, path) = (
            it.next().unwrap_or("").to_string(),
            it.next().unwrap_or("").to_string(),
        );
        let (mut host, mut x) = (String::new(), String::new());
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "host" => host = v.trim().to_string(),
                    "x-d700" => x = v.trim().to_string(),
                    _ => {}
                }
            }
        }
        let resp = web::route(&handle, &method, &path, &host, &x, http);
        let reason = if resp.status == 200 { "OK" } else { "Error" };
        let head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            resp.status, resp.content_type, resp.body.len()
        );
        let mut s = &stream;
        let _ = s
            .write_all(head.as_bytes())
            .and_then(|_| s.write_all(resp.body.as_bytes()));
    }
}
