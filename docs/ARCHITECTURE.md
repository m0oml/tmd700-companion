# Architecture

## Goals

- A demo mode that works with no radio at all, so the screens can be built and judged first.
- A real mode later, using the same screens, by swapping one object.
- No way for the UI to transmit or erase data by accident.

## Layers

```
 UI (Tauri window, HTML/CSS/JS, look = ui/design/app-demo.html)
        |  Tauri commands / events (JSON)
 App layer (Rust, to be written): holds one Box<dyn Radio>, polls state, owns the confirm dialogs
        |
 d700-core: Command -> text, Reply, Radio trait
        |
   +----+-----------------+
 SimRadio (done)     SerialRadio (to write, new crate d700-serial)
```

`d700-core` has no I/O. That keeps it easy to test and lets the serial crate carry the `serialport` dependency.

## The Radio trait

```rust
pub trait Radio {
    fn execute(&mut self, cmd: &Command, confirm: Option<Confirmation>) -> Result<Reply, RadioError>;  // default method, enforces risk
    fn send(&mut self, cmd: &Command) -> Result<Reply, RadioError>;                                     // back ends implement this
}
```

UI code must call `execute`, never `send`.

## Risk levels

| Risk | Meaning | Examples |
|---|---|---|
| `Read` | asks only | `ID`, `BUF`, `SM`, `BY`, `PC` read |
| `Setting` | reversible | frequency, power, volume, squelch, TNC mode |
| `Dangerous` | transmits, overwrites or resets | `TX`, `TT`, memory writes, `SR` reset |

`Dangerous` commands need a `Confirmation`. Add every new command to the match in `Command::risk()`; the
compiler forces you to, because the match has no wildcard. Treat anything on the list in
`docs/COMMAND-REFERENCE.md` section 2 as `Dangerous`: `CIN CW DM MIN MNA MW PS RC REP SR TT TX VW`.

## Planned serial back end (not written)

- 9600 baud, 8 data bits, no parity, 1 stop bit. Hardware flow control (RTS/CTS) is documented by Kenwood and F6DQM; Hamlib agrees. Verify on the radio.
- Terminator is carriage return (0x0D). The radio echoes a command to confirm it; `N` means a parameter is wrong or the item is empty; `?` means unknown command.
- One command in flight at a time, with a timeout. Retry reads only, never writes or dangerous commands.
- Radio menu 1-9-5 sets the baud rate (9600 / 19200 / 38400 / 57600). The manual says to leave 9600 when using the TNC.
- The built-in TNC has a KISS mode that takes over the port; the way back is the binary frame `C0 FF C0`. Do not enable KISS from this app.

## What the radio can and cannot give you (design limits)

- **S-meter:** a coarse 0-7 value (`SM`), not S-units.
- **Squelch open/closed:** `BY`.
- **Power:** High / Medium / Low only (about 50 W VHF, 35 W UHF, ~10 W, ~5 W).
- **Modes:** FM and AM. No SSB, so no linear satellites.
- **Steps:** 5 kHz is the smallest, so Doppler retuning is in 5 kHz steps.
- **APRS:** the radio keeps 40 stations (`LIST 01-40`). It cannot iGate. Raw packets come only over the separate DATA port, not the COM port.
- **Transmit band:** one band transmits at a time (`BC`). Receiving B while transmitting on A is **untested**.

## Demo mode

`SimRadio` keeps band state, power, volume, squelch, TNC mode and the control/TX band, and honours the
same `Confirmation` rule. It must not invent behaviour the docs do not describe. The mock data in the
design (SAMPLE-1 etc.) is deliberately fake.

## Choices already made

- Licence: GPL-3.0-or-later (chosen by the user).
- Rust for the core and the app, Tauri for the window (the HTML design becomes the front end).
- Static front end, no Node build step needed if it can be avoided (Tauri 2 can serve plain files).
- The "radio panel" look was rejected by the user. Use the dark card style in `ui/design/`.
