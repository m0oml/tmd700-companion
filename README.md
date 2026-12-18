# TM-D700 Companion

A Linux desktop companion for the **Kenwood TM-D700 (A/E)** dual-band transceiver, for a radio that has
**no front panel**. It shows and edits memories, APRS stations and the beacon, plans satellite passes
(FM voice satellites, with Doppler retuning), and draws the radio's Visual Scan.

**Status: early skeleton. Demo mode only. Nothing has been tested on a real radio.**

| Part | State |
|---|---|
| Command model, encoder, risk levels (`crates/d700-core`) | done for a small core set, unit-tested |
| Simulated radio for demo mode (`d700-core::sim`) | done |
| Reply parser for real radio text | **not written** |
| Serial back end | **not written** |
| Desktop app (Tauri) | **not started**; design mockups are in `ui/design/` |

## Start here

1. Read [docs/HANDOFF.md](docs/HANDOFF.md). It lists what is decided, what is not, and what to build next.
2. Read [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) for the layout and the safety rules.
3. Open `ui/design/app-demo.html` in a browser. That is the agreed look and feel.

## Build and run

```
cargo test                 # 6 tests
cargo run -p d700-demo     # drives the simulated radio and prints what it reports
```

Needs Rust 1.80 or newer. The core crate has one dependency (`thiserror`) and no serial code, so it builds anywhere.

## Layout

```
crates/d700-core   command types, encoder, Radio trait, SimRadio
crates/d700-demo   small command line demo
docs/              handoff, architecture, command reference, sources
ui/design/         HTML mockups and PNG renders (the visual spec)
```

## Safety, in one paragraph

The radio can transmit and can erase its memories over the same serial port. Every command carries a
`Risk` (`Read`, `Setting`, `Dangerous`). `Radio::execute` refuses a `Dangerous` command unless the caller
passes a `Confirmation`, which must only be created from a user's explicit click. First tests on a real
radio must be on a **dummy load** with the antenna disconnected. See ARCHITECTURE.md.

## Licence

GNU General Public License v3.0 or later. See [LICENSE](LICENSE).
