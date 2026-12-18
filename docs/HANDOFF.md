# Handoff

Written for the next agent. Read it fully before coding.

## The person and the radio

- Operator: M0OML, locator IO92AR (Rugeley, UK). The radio is a **TM-D700, probably the E version**, with **no front panel**. Nothing has been connected to it from this project.
- The goal: control and use the radio from a Linux PC (and perhaps a Pi) over its DB-9 COM port (RS-232). Uses: memories, APRS, FM satellite passes, Visual Scan.
- The user has **no 2 m antenna yet**. Any first test on a real radio is on a **dummy load**.

## Decided

- Language: Rust. Window: Tauri. Look: `ui/design/` (flat dark cards). **No radio-panel / knob / LCD skeuomorphism** (rejected).
- Tabs: Memories, APRS, Satellite, Visual scan. **There is deliberately no Control tab yet.** Demo mode only for now.
- Safety model: `Risk` plus `Confirmation` (see ARCHITECTURE.md).
- Mock data is fake and labelled as such. Do not present sample data as real predictions or real stations.

## Done

- `d700-core`: types, a small command set with encoding, `Risk`, `Radio` trait, `SimRadio`, 6 tests passing (`cargo test`).
- Design mockups: `ui/design/app-demo.html` (clickable tabs) and PNG renders.

## Not done, in suggested order

1. **Reply parser.** Turn the radio's text into `Reply`. Format is in `docs/COMMAND-REFERENCE.md` (the echo of the command, with data on reads). Write tests from the documented examples first. Handle `N` and `?`.
2. **Wider command set**, driven by the screens: memories (`MR`, `MW`, `MNA`, `MC`), APRS (`LIST`, `MYC`, `MP`, `POSC`, `STAT`, `TXI`, `PP`, `DTX`, `DIG`, `TNC`), Visual Scan (`VSC`, `VSL`, `VSM`).
3. **Tauri shell.** Needs `cargo install tauri-cli` (v2). The dev machine had `webkit2gtk-4.1` installed but **no Node/npm and no `libudev-dev`**. Prefer a static front end. If you use the `serialport` crate, either install `libudev-dev` or disable its default features.
4. **App layer.** State polling, demo/real switch, confirmation dialog for `Dangerous` commands.
5. **`d700-serial` crate** (new). `serialport` back end implementing `Radio::send`. Add a recorded-session test double so the parser can be tested without hardware.
6. **Satellite tab.** TLE parsing and pass prediction (SGP4; check crates such as `sgp4`), then Doppler offsets. Display only at first.
7. **APRS map.** Needs a map source (OSM tiles online, offline fallback). The mockup draws an abstract map.

## Open questions (do not guess; test or ask)

- Does `PS 1` power the radio on without a panel, or can it only turn off? (Sources conflict.)
- What does the radio do with no panel attached: stay on, or drop to standby after a short time?
- Can control and the built-in TNC share the COM port? How does it switch (`TC`, `TNC`)?
- Is receiving on band B while transmitting on band A possible (needed for satellites)? Manuals are silent.
- Is `TX` argument form really `TX 0`/`TX 1`? The encoder uses it, **unverified**.
- `SM` range: documented as `00-07 ???`.
- Many commands are listed as "recognised, structure unknown" (`TYD`, `GC`, `GM`, `LAN`, `SPD`, `UPOS`, `ULC`). Leave them alone.
- The panel (control head) link protocol is **unknown** and is a separate, parked effort. A V71-head capture exists elsewhere (57600 8N1). Do not mix it into this app.

## Rules for the next agent

- **Never send `TX`, `TT`, memory writes or `SR` to a real radio without an explicit person-confirmed action**, and not at all until a dummy-load test has been agreed.
- Do not connect an RS-232 adapter to the panel jack of the radio, and never connect its PB (supply) pin to anything.
- Read-only first: the first real-radio session should only send `ID`, `FQ`, `BUF`, `SM`, `BY` and the like.
- No purchases, no publishing, no pushing without the user saying so. The repo is local with no remote.
- Command documents come from community reverse engineering. Say "documented by K7JAR" rather than "the radio does".

## Source material (outside this repo)

In `manuals/` (git-ignored, copyrighted, present only on the developer machine; index in `manuals/README.md`) and under `~/radio/tmd700-docs/`: Kenwood manuals, K7JAR and F6DQM command lists, and `~/radio/pytmd700` (Python 2 reference implementation). `docs/COMMAND-REFERENCE.md` here is the consolidated reference.
