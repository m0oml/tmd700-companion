# UI design

`design/app-demo.html` is a single file with four clickable tabs (Memories, APRS, Satellite, Visual scan).
Open it in a browser. `design/app-*.png` are renders of each tab. `design/2-dashboard`, `3-aprs`,
`4-satellite` are earlier concept sheets kept for reference (the radio-panel concept was dropped on purpose).

Rules: dark flat cards, tabular numerals, pill badges, blue accent, amber for cautions. Show the
`DEMO · NO RADIO` pill whenever the simulated radio is in use. All sample stations, passes and
frequencies in the mockups are invented.

## Live header (panel link)

`cargo run -p d700-panel --bin d700_live -- <panel-adapter-port>` serves this mock-up at http://127.0.0.1:8700/ with
the header (band A and B frequency, band text, squelch, scan and function flags) driven by the real radio's panel jack,
plus buttons for the named keys (CALL, A/B, F, scan). The tabs below the header are still mock-up data. The pill reads
`LIVE · PANEL LINK` instead of `DEMO · NO RADIO` while the link is up. The server accepts only `127.0.0.1`/`localhost`
hosts and needs an `X-D700` header on key presses.
