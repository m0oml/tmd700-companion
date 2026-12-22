# TM-D700 Companion

A Linux companion that **replaces the front panel (head) of a Kenwood TM-D700 (A/E)** body. It talks to the
radio over the undocumented 4-wire panel serial link (the same one the head uses), so the radio's COM port
stays free for other uses. The panel protocol was reverse-engineered on real hardware; everything known is
in [docs/PANEL-LINK-RESEARCH.md](docs/PANEL-LINK-RESEARCH.md).

GPL-3.0-or-later. **Use a dummy load for anything that can transmit.**

## What works (verified on a real radio)

| Area | State |
|---|---|
| Wake, heartbeat, full state dump (both bands) | done |
| Frequency, band, tone, offset, reverse, power, squelch indication, transmit indication | done |
| Tuning (knob frames), tuning step, MHz, tone frequency (T.SEL), SHIFT, VFO/MR/CALL, scans | done |
| Memory channels: list stored, recall, store | done (clearing needs a key combination the link cannot send) |
| Menu: read every item, jump to an item, edit values, type text | done |
| TNC on/off, APRS station list and detail, messages, position, terminal screens | decoded; list, detail and message screens drawn |
| Visual scan bars | decoded (level scale unverified) |
| Volume and squelch (head to body frames) | routes and sliders; `C1` volume is band A (confirmed by ear), `C3` is band B by elimination |
| PTT, mic keys | **not on this link** (the microphone connects to the body) |
| COM back end (`d700-com`) | read-only status tool; used only as research ground truth |

## Run it

```
cargo run -p d700-panel --bin d700_live -- /dev/serial/by-id/<your-5V-uart> 8700
```

Native window (Tauri, no browser): `cargo run -p d700-app` (finds the CH340 adapter by itself; or pass a port, or `--sim`). Needs the WebKitGTK development packages.

With no radio: `cargo run -p d700-panel --bin d700_live -- --sim 8700` serves the page from a simulated body.

Then open <http://127.0.0.1:8700/head> (head replacement) or `/` (design mock-up with a live header).
The page only accepts requests from `127.0.0.1`/`localhost`, and POSTs need an `X-D700: 1` header.

Wiring (panel jack, 6-position modular, middle four contacts): 3 GND, 4 body TXD, 5 body RXD, 2 PB (about 10 V,
**leave unconnected**). Use a 5 V logic UART, never RS-232. See [docs/PORTS.md](docs/PORTS.md).

## Build and test

```
cargo test --workspace
```

## Layout

```
crates/d700-core    panel and COM protocol types, decoders, simulated radio
crates/d700-panel   panel link, heartbeat, web server, head.html (the app page), d700_live
crates/d700-com     COM back end (read-only status tool)
tools/              Python research scripts (capture, probe, sweeps, COM probes)
docs/               research notes, architecture, command reference, port notes
ui/design/          HTML design mock-ups
```

## Safety

Key sweeps against the real radio have side effects that persist (locks, scans, modes, the TNC, even
power-off with byte `0x13`). The research notes list the hazards. The web route refuses raw key codes: only
named keys are accepted, and volume is capped.

## Licence

GNU General Public License v3.0 or later. See [LICENSE](LICENSE).
