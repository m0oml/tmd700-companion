//! Prints what the simulated radio reports. Run with `cargo run -p d700-demo`.
use d700_core::{sim::SimRadio, Band, Command, Radio};

fn main() {
    let mut radio = SimRadio::default();
    for cmd in [
        Command::Id,
        Command::GetBuf(Band::A),
        Command::GetBuf(Band::B),
        Command::SMeter(Band::A),
        Command::Tnc,
    ] {
        println!("-> {}", cmd.encode());
        println!("<- {:?}", radio.execute(&cmd, None).unwrap());
    }
    println!("-> {} (no confirmation)", Command::Tx(Band::A).encode());
    println!("<- {:?}", radio.execute(&Command::Tx(Band::A), None));
}
