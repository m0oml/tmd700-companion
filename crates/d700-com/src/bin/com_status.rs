//! Read-only first contact with the COM port using the Rust back end.
//!
//!   cargo run -p d700-com --bin com_status -- <rs232-adapter-port> [baud]
//!
//! Sends only reads: ID, BUF 0, BUF 1, BC, TNC, BY 0, BY 1. Hardware flow control is on. Use a true
//! RS-232 adapter and a straight cable; never the 5 V panel-jack adapter.
use d700_com::{ComRadio, SerialTransport};
use d700_core::{Band, Command, Radio};

fn main() {
    let mut a = std::env::args().skip(1);
    let port = a.next().unwrap_or_else(|| {
        eprintln!("usage: com_status <port> [baud]   (RS-232 adapter, straight cable)");
        std::process::exit(2)
    });
    let baud: u32 = a.next().and_then(|s| s.parse().ok()).unwrap_or(9600);
    let t = SerialTransport::open_rs232(&port, baud, true).expect("open port");
    let mut radio = ComRadio::new(t);
    for cmd in [
        Command::Id,
        Command::GetBuf(Band::A),
        Command::GetBuf(Band::B),
        Command::GetBandControl,
        Command::Tnc,
        Command::Busy(Band::A),
        Command::Busy(Band::B),
    ] {
        println!("-> {}", cmd.encode());
        match radio.execute(&cmd, None) {
            Ok(r) => println!("<- {r:?}"),
            Err(e) => println!("<- error: {e}"),
        }
    }
}
