//! Native window for the TM-D700 head replacement.
//!
//!   d700-app [<panel-adapter-port> | --sim]
//!
//! With no argument it uses the first `/dev/serial/by-id/*1a86*` adapter (the 5 V CH340 panel UART).
//! The panel-link server runs inside this process on loopback port 8710 (a random one if that is busy), so the page's saved settings persist; the window shows the designed UI (`/`, with live data); `/head` is the engineering control page.
//! Closing the window ends the program and the radio drops to standby. Never use an RS-232 adapter.
use d700_panel::{web, PanelLink, SerialTransport};
use std::net::TcpListener;
use tauri::{WebviewUrl, WebviewWindowBuilder};

fn find_adapter() -> Option<String> {
    let mut v: Vec<_> = std::fs::read_dir("/dev/serial/by-id")
        .ok()?
        .flatten()
        .map(|e| e.path().to_string_lossy().into_owned())
        .filter(|p| p.contains("1a86"))
        .collect();
    v.sort();
    v.into_iter().next()
}

fn main() {
    let arg = std::env::args().nth(1).or_else(find_adapter).unwrap_or_else(|| {
        eprintln!("no panel adapter found: pass its port, or --sim");
        std::process::exit(2)
    });
    let handle = if arg == "--sim" {
        PanelLink::new(d700_panel::sim::SimBody::new()).spawn()
    } else {
        let t = SerialTransport::open(&arg, d700_core::panel::BAUD).expect("open serial port");
        PanelLink::new(t).spawn()
    }
    .unwrap_or_else(|e| {
        eprintln!("could not wake the radio: {e}");
        std::process::exit(1)
    });
    let listener = TcpListener::bind(("127.0.0.1", 8710))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .expect("bind");
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || web::serve(&handle, listener, port));
    let url = format!("http://127.0.0.1:{port}/");
    tauri::Builder::default()
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.parse().unwrap()))
                .title("TM-D700 head")
                .inner_size(1180.0, 1000.0)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("run window");
}
