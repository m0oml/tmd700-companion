# Panel (control head) serial link: TM-D700 A/E

Status 2026-12-20. **Nothing about the D700 panel protocol is published; everything below marked "observed" or "likely" was found by experiment** on a real body with no head fitted (dummy load, DC applied, CH340 adapter on 5 V logic). Do not confuse this with the PC (COM) port protocol, which is documented (see COMMAND-REFERENCE.md): a different UART on different pins.

The decoder lives in `crates/d700-core/src/panel.rs` (with tests built from real captures). Tools: `tools/panel_capture.py` (listen only), `panel_probe.py`, `panel_sweep.py`, `panel_listen_test.py`, `panel_head.py` (head emulator; transmit tools need `--go`, Enter or `--dummy-load`).

## 1. Quick reference

**Wiring** (body jack J602, latch tab down, contacts left to right): 1 NC, 2 PB (about 10 V panel power, **leave unconnected and insulated**), 3 GND, 4 body TXD, 5 body RXD, 6 NC. Adapter RX to contact 4, adapter TX to contact 5, GND to contact 3. 5 V logic only.

**Link**: 57600 baud, 8N1, frames end in CR (0x0D). Body to head frame = one command character + ASCII payload. The body is silent while idle.

**Session**
1. Send `FF 0D` (wake; the first byte after a quiet spell only wakes the body's UART, answered by a lone `0D`).
2. About 0.15 s later send `80 31 0D` (power on / initialise). The body replies with a 185-byte start-up dump (about 40 frames) within ~130 ms, and the audio amplifier pops on.
3. About 1.1 s later the body begins pinging `FF 0D` every ~1.4 s. **Answer each ping with `FF 0D`.** If you stop, the body sends one more ping and goes quiet, and the radio drops to standby (a few seconds of fade-out are the radio's own).
4. A power-off frame has not been found. Stopping the heartbeat is the working way to let it sleep. `80 30 0D` as the second frame of a fast pair gets `30 30 0D` (observed, meaning unknown).

**Body to head frames** (confidence in brackets)
| Frame | Meaning |
|---|---|
| `FF` | heartbeat ping (observed) |
| `;1` / `;2` | key beep, two beep types (observed that it arrives with every key; the number is a guess) |
| `dHELLO !!` | power-on message (observed) |
| `N0145.500  ` / `O0433.500  ` | band A / band B frequency; first payload character is an unexplained flag (observed; frequencies track the radio when it tunes) |
| `R0` + 8 chars / `S0` + 8 chars | band A / band B text field, shows `CALL`, `T SCAN` (likely) |
| `J0/J1`, `K0/K1` | band A / B squelch open flag (likely) |
| `I800` / `I000` | scan running / stopped (likely) |
| `F0/F1` | function-key flag (likely) |
| `@1/@2` | active band (likely) |
| `=n`, `4n`, `5n`, `2x`, `H...`, `P...`, `Q...`, `b...`, others | state fields, **not decoded**; `=` takes values 0, 1, 2, 3, 7 |

**Head to body frames**
| Frame | Meaning |
|---|---|
| `FF 0D` | wake / heartbeat answer (observed) |
| `80 31 0D` | power on / initialise (observed) |
| `85 0D` | CALL key (likely); `88` band select (likely); `89` F key (likely) |
| `93`, `94` / `95`, `96` | band B scan start, stop / call scan start, stop (likely; receive only) |
| `81 82 84 86 87 8A 8B 8C 8D 8E 8F 97 9D 9E A1 A3 A4 AD B0 B5 C2` | all reach the key handler (state fields change or a beep returns) but the names are **unknown** |
| `C0 hh 0D` / `C2 hh 0D` | band A / B squelch level, hh two hex digits; `00` opens it, `10` closed it in the test (likely) |
| `C1 hh 0D` / `C3 hh 0D` | volume, higher is louder, **`3F` is very loud** (likely, heard). Which one is band A is not known |
| everything else tried (`80 00`..`80 30`, `90 91 92 98 9A 9B 9C 9F`, most of `A0`..`FE`) | no reply |

**Not found yet**: tuning-knob/encoder frames, a power-off frame, key names for VFO/MR/MENU/PM/F1-F6/MHz (the service manual lists these keys but not their codes), any transmit-related frame (not searched; do it only on a dummy load).

The remaining sections are the working notes and the experiment log, oldest first. Where a later section contradicts an earlier one, the later one is right.

---
# Working notes

## Established from the TM-D700A/E service manual (B51-8504-00)
- Panel jack J1: 4 pins TXD, RXD, GND, PB (panel power, ~9.65 V on the panel side). 5 V logic via a gate buffer, not RS-232.
- Main CPU IC604 UART1 (pins 40 RxD1, 41 TxD1) is the panel link. PC port is UART2, TNC is UART3.
- Panel CPU IC4 = 30622M8759GP, serial on TXD0/RXD0. It also drives the LCD directly over a parallel bus, so the link carries keys and state, not pixels.
- Baud rate, framing and messages: **not stated**. Details in `manuals/ocr/TM-D700A-service-manual.panel-link.md` (local only).

## Body side (TX-RX unit X57-586, schematic p.61, read 2026-12-18)
- Body jack J602 "PANEL" (E58-0410-05 modular jack) is labelled RXD, TXD, GND, PB, listed in that order on the schematic; physical pin numbers are not shown. Labels are from the body's point of view: body RXD receives from the head, body TXD sends to the head. The panel's J1 is TXD, RXD, GND, PB, so a straight 4-way modular cable crosses TX to RX as expected.
- Jack is physically 6 positions with 6 contacts (confirmed on the real unit, 2026-12-20). The J602 symbol (p.61, 600 dpi) shows 6 pins: the two outer pins have no connection, the middle four are, in order along the symbol, RXD, TXD, GND, PB. So the link uses the 4 centre contacts, like a 6P4C cable. Which end is pin 1 is not shown: measure PB (about 10 V) and GND to fix the orientation.
- MEASURED 2026-12-20 on the real body (tab down, counting left to right): contact 3 has continuity to DC ground, no other contact does. With the schematic order that gives: 1 NC, 2 PB, 3 GND, 4 TXD, 5 RXD, 6 NC. Ground is measured; PB/TXD/RXD positions are inferred from the schematic and still need a voltage check (PB about 10 V on contact 2).
- Body TXD/RXD pass through small ferrite/resistor parts (L604/R604, L605/R605) on the way to IC604 UART1. PB (panel power) leaves through R607/L607 from an internal supply (about 9.65 V at the panel; check on the body with a meter before connecting anything).
- J800 on the same board is the microphone jack (UP, CB?, PTT, MIC, DWN...), not the panel link. Do not mix them up: both are modular.
- The PC link is the 9-pin D-sub on the rear through RS-232 driver IC600 (ADM3202). Separate from J602.

## Claims from the web, with how much to trust them
| Claim | Source | Trust |
|---|---|---|
| Head link is a different protocol from the PC port, different baud rates, no audio on the head cable | TMD700A groups.io thread "D700 Head protocol", 2016, post by agcme2002 | Opinion, no evidence given |
| "The display uses 115,200 baud" | same post | **Doubtful.** The service manual shows the LCD on a parallel bus. Treat as unverified |
| Nobody has published a D700 head protocol; RemoteRig just relays bytes | same thread (KI6ZHD, agcme2002) | Consistent with our searches |
| TM-V71 head link: 57600 baud, 8 data, no parity, CR (0x0D) terminated frames, command byte + ASCII/binary payload, key codes and encoder frames | github.com/stianeklund/tmv71 (Display.md, Buttons.md), sniffed 2023 | Real captures, but **a different radio**. Same Kenwood family, so a good first guess to test, not a fact for the D700 |
| TM-V7 external display built from a reverse-engineered serial protocol | kinzi.net/node/16 (OE9MKV, 2010) and pd2rld.nl; ATmega8 source/HEX on the Funkamateur download area | Older radio again; source code might document that framing |
| RC-D710 detects its mode from the state of TXD/RXD on its modular jack | RC-D710 service manual (local) | Official, D710/V71 only |

Consensus: **none yet for the D700.** The only concrete numbers (57600 8N1, CR-terminated frames) are for the TM-V71.

## Firmware
- No TM-D700 firmware or updater exists (Kenwood never issued one; groups.io thread "TM-D700A Firmware update/upgrades?", 2016).
- Kenwood does publish TM-D710 operation-panel updaters (v2.15, 2020) and TM-D710G (v1.04). Different radio and MCU lineage; the kenwood.com pages returned Access Denied to curl, so they need a real browser.
- github.com/Reid-n0rc/TM-D710_Firmware aims to decode and decompile the D710 images with Ghidra but, as of 2026-12-18, has decoded nothing.
- The D700 panel firmware appears to sit in an external flash chip (IC5 on the panel schematic, p.64; panel CPU pin 48 is a flash chip-select). Reading it would mean clipping onto or desoldering that chip. Unverified: part number read from a low-resolution page image.

## Safe way to find out
Passive sniffing only: a 5 V-tolerant USB-UART or logic analyser on J1 TXD and RXD (GND common), panel plugged into a radio on a dummy load. Try 57600 8N1 first, then scan 9600/19200/38400/115200. Never drive J1 until the framing is understood.

## Probe results, 2026-12-20 (real TM-D700 body, no head, dummy load, DC applied)
Setup: CH340 on 5 V logic, GND to contact 3, adapter RX from body TXD (contact 4), adapter TX to body RXD (contact 5), PB (contact 2) unconnected. Scripts: tools/panel_capture.py (listen only), tools/panel_probe.py (transmits, needs --go).
- Listening only: the body is silent while idle (59 s observed with DC applied). A lone 0x0D often appears around DC being applied; floods of junk appear when DC is removed or the line floats. The CH340 never reports framing errors, so error counts are meaningless.
- With the body powered, **any byte we send at 57600 8N1 gets exactly one reply byte, 0x0D, about 40 ms later**, with a hold-off of about 3 s (a second send within ~3 s of the last reply gets nothing). Content does not matter: FF 0D, 0D, 00 0D, 41 0D, 30 0D, FF FF 0D, 55, 00, FF, "ID\r", "PS 1\r" and the V71 power-on frame 80 41 0D all got the same single 0D.
- With DC off: no reply (two runs). So it is not an adapter or cable artefact, but it is also not yet shown to be a protocol answer.
- Other baud rates give differing junk bytes at the same 40 ms delay (38400 E2, 9600 FF, 115200 E6 80), consistent with one fixed waveform read at the wrong speed. 57600 decodes cleanly to 0D, so 57600 is the likely rate.
- (Superseded, see the wake sequence below.) Nothing tried at that point powered the radio on. The panel's POWER key (S1) feeds only the panel CPU (service manual p.64), so power-on must be a serial message the panel sends; its frame is still unknown. The V71 frame 80 41 0D and the PC-port commands do not work on this link. (Later: the power-on frame is `80 31 0D`, sent after a wake byte.)
- TM-V7 display mod (OE9MKV) was checked and is not useful: it reads the radio's RS-232 data port, not a head link.

## BREAKTHROUGH, 2026-12-20: the panel link wakes and talks (57600 8N1, CR-terminated)
Found by sweeping `80 XX 0D` frames 0.15 s apart (tools/panel_sweep.py). Reproduced by hand:

**Wake sequence: send `80 30 0D`, then `80 31 0D` about 0.15 s later.** The body answers with a 185-byte start-up dump and the speaker pops. Sending the same two frames 4 s apart only gets the usual lone `0D`, so the timing (or the pair) matters. Each repeat re-initialises and replays the dump, including the power-on message. A single `80 31 0D` after an idle period did not trigger it. (In the V71 the power key is `80 41`; on the D700 it is `80 31`.)

### Body -> head frames seen in the dump (each is one command character, a payload, then CR)
```
01        i         ;2        <CC>6     j0
dHELLO !!                (d = power-on message text, the radio's default message)
12  50  =0  Z0  [0  710  F0  J0  L00  B0  @1  D0  G0  K0  M00  C0  A0  E0  20  40  k0
X000  H000
R0 + 8 spaces            (8 character field: probably band A memory name)
N0145.500 + 2 spaces     (band A frequency, 145.500 MHz)
P0 + 3 spaces
Y000  I000
S0 + 8 spaces            (band B memory name)
O0433.500 + 2 spaces     (band B frequency, 433.500 MHz)
P0 + 3 spaces
Q0 + 3 spaces
FF 30 0D  P0 + 3 spaces  FF 0D        (trailing; FF 0D is the keep-alive, as on the V71)
```
Meanings of the letters other than the frequencies (N, O), names (R, S) and message (d) are not decoded yet. Same family as the TM-V71 head protocol (stianeklund/tmv71): command byte + payload + CR, `FF 0D` keep-alive.

### Head -> body frames known so far
- `80 30 0D` then `80 31 0D` (fast): wake / initialise. Meaning of `80 30` alone not known.
- Anything else tried gets only a lone `0D` (any byte, FF 0D, ID, PS 1, 80 41 0D).
- After waking, the body is quiet when idle (20 s observed) apart from leftover keep-alive frames.

### Not yet known
Key codes, encoder frames and volume/squelch frames for the D700 head, how to power the radio off, whether the body needs periodic keep-alives from us, what each letter in the dump means. PTT/TX frames must be treated as dangerous (dummy load only).

### Wake-then-talk model (2026-12-20, fits all observations so far)
The body's panel UART seems to sleep in standby. The first byte after more than ~3 s of quiet only wakes it: the body answers one lone `0D` about 40 ms later and does not act on that frame. Frames sent within the next ~3 s are parsed for real. That is why every slow, single-frame test got only `0D`, and why `80 30 0D` then `80 31 0D` 0.15 s apart works (the first frame is the sacrificial wake-up, `80 31 0D` is the command that gets processed). So: send a throw-away byte or frame (e.g. `FF 0D`), wait ~0.1-0.15 s, then send the real frame, all inside ~3 s.

Replies to the *second* frame of a fast pair: `80 31 0D` -> the 185-byte dump; `80 30 0D` -> `30 30 0D` ("00" CR, radio already on). `80 30 0D` is therefore a real command, maybe power off, not yet confirmed (the speaker-pop test will tell).

### Heartbeat (2026-12-20)
After the wake and the 185-byte dump (about 130 ms), the body sends `FF 30 0D` + `P0   ` about 1.1 s later, then **a ping `FF 0D` every ~1.4-1.5 s**. The head must answer each ping with `FF 0D`. Evidence:
- Answering every ping reactively for 30 s (21 answers): the body kept pinging for the whole run.
- Blind `FF 0D` every 0.5 s: body kept pinging for 26 s.
- Saying nothing after the dump: the body sent one ping, then went completely quiet for the remaining ~24 s, and the user heard the audio amp switch on then off about a second later.
- V71-style boot frames (`80 41 0D`, `BF FF FF FF 0D`, `C0..C3` ...) as a reply to the dump made no difference.
So: wake (`FF 0D`), `80 31 0D`, read the dump, then answer each `FF 0D` ping with `FF 0D`. Stopping the heartbeat is, at least, a way to let the radio drop back to standby. A dedicated power-off frame (`80 30 0D` is the suspect) is still unconfirmed.

### Key-code sweep (2026-12-20): head -> body single-byte keys `XX 0D`
Method: fresh wake (`FF 0D`, then `80 31 0D`) before each key, heartbeat answered, radio on a dummy load. The body's replies are state frames (one letter + payload). `*` = differs from the wake dump. The main CPU stays powered between wakes, so some state (current channel, frequency) persists and the keys are not fully independent. An earlier sweep with no fresh wakes gave misleading results (for example `89` looked like a tuning key); this table replaces it.

| Key | Body reply (changes) | Reading | Confidence |
|---|---|---|---|
| 81 | `;1` beep, `4`: 0->8 | status bit set | guess |
| 82 | `;1`, `2`->2, new `b0161000` | unknown, new `b` frame | guess |
| 83 | `;1` only | no visible effect | observed |
| 84 | `N` 145.500 -> 144.000, `P` text `18`, `@`->2 | tune / band step | guess |
| 85 | `R` text `CALL`, `F`->1, `@`->1 | CALL key | likely |
| 86 | `H` 000 -> 400 | unknown | guess |
| 87 | `4`->1, `P< 18` | unknown | guess |
| 88 | `@` 1->2 | switch active band (A/B) | likely |
| 89 | `F` toggles (1->0) | F (function) flag | likely |
| 8A | `B` 0->1 | unknown | guess |
| 8B | `5`->2 | unknown | guess |
| 8C | `=` 0->2 | one half of a toggle | guess |
| 8D | `=` 2->0 | other half of 8C | guess |

Established: every key 81..8D reaches the body's key handler and is answered with a beep frame `;1`. The user heard several distinct beep types, consistent with that. Field `@` looks like the active band, `F` the function flag, and `;` the beep. Everything marked guess needs matching against the real key labels or LCD.

### Key-code sweep 2, codes 8E..9F (2026-12-20, fresh wake per key, dummy load)
Panel CPU key inputs per the service manual (p.17): CALL, VFO, MR, PM, MENU, F (FUNC), F1-F6, MHz, A BAND SEL, B BAND SEL, POWER; the manual gives names, not the serial codes.

| Key | Body reply | Reading | Confidence |
|---|---|---|---|
| 8E | `=` -> 3 | unknown (like 8C/8D, `=` field) | guess |
| 8F | band B 433.500 -> 432.300 | band B tune step | guess |
| 90 91 92 | none | unused | observed |
| 93 | `I800`, then band B steps 432.325 -> 433.4+ every ~50 ms | **band B scan started** (`I` = scan flag?) | likely |
| 94 | `I000` | scan stopped / flag cleared | guess |
| 95 | `I800`, band B alternates `CALL` 430.000 and 434.125 | **call/VFO scan** on band B | likely |
| 96 | `I000` | scan off | guess |
| 97 | `4`->2 | unknown | guess |
| 98 99 | beep only / none | unused or no effect | observed |
| 9A 9B 9C | none | unused | observed |
| 9D 9E | `=` -> 7 / 3 | unknown | guess |
| 9F | none | unused | observed |

Scans (93, 95) leave a stream of frequency frames every ~50 ms until stopped. They run on the radio, so they only stop when the head sends the stop key or the radio is power-cycled/slept. The `=` field takes several values (0, 2, 3, 7), which looks like a small state or mode number.

### Sweep 3: codes A0..FE and knob frames (2026-12-20)
Single-byte `XX 0D`, A0..FE, one session at 0.5 s: only these replied: A1 (`;1` `f` `2C`), A3 (`20` `Q0`), A4 (`f` `2I`), AD (`;2`), B0 (`2A`), B5 (`;1` `20` `Q0`), B6/B7/B8 (`Q0`), C2 (`;2`). Everything else in A0..FE was silent. `;2` seems to be a second beep type; `f` is a new field.

Knob-style frames (`C0 hh 0D` etc. as in the V71 head, values are two ASCII hex digits):
- `C0 30 30` -> `J1`, `C0 31 30` -> `J0`, `C0 33 46` -> `J1`; `C2 ..` gives the same with field `K`. So C0 is probably band A's squelch (J = band A busy/squelch-open flag), C2 band B's (K). The reply flips with the value, as a squelch threshold would.
- `C1 ..` and `C3 ..`: no reply (probably band A/B volume, which acts inside the body and needs no state frame). `BF FF FF FF`: no reply.
These are inferred from the replies only; no change in what the speaker did was observed (nobody was listening).

### Heard test: squelch and volume frames (2026-12-20, user listening, dummy load)
With squelch closed, `C1`/`C3` produced no audible change (nothing to hear). After `C0 30 30` (reply `J1`) and `C2 30 30` (reply `K1`) opened the squelch on both bands, stepping `C1 hh` and `C3 hh` with hh = 00, 10, 20, 3F (4 s apart) gave: noise when the squelch opened, then louder, louder still, then (at the first `C3` step) quieter, then louder and louder. The user's description has fewer changes than steps, so the per-step mapping is approximate.
Reading: `C0`/`C2` = squelch level for the two bands (reply `J`/`K` = open flag); `C1`/`C3` = volume for the two bands, higher value louder, 00 quiet. Which of `C1`/`C3` is band A is not yet known (bands were not separated in the test), and the top of the range is unconfirmed. Body sends no reply to volume frames.

### Tuning-knob search (2026-12-20): not found
The V71 head sends encoder frames as `C4 hh` (menu encoder; signed speed: `01`..`1F` one way, `FF`..`F0` the other) and `C0`..`C3` for squelch/volume (stianeklund/tmv71, Buttons.md). On the D700, with band A/B in VFO mode, volume muted, squelch closed:
- `C4` with 16 different payloads (01, 02, 03, 05, 08, 0A, 10, 1F, 20, 7F, 80, F0, F8, FD, FE, FF): no frequency change and no state frame (one stray `;2` beep and one noise frame). Not an encoder frame on this radio, at least in this form.
- Single bytes `01`..`7F` plus CR: no reply at all.
- Leads `A0`..`FE` with ASCII `01`/`FF` and with raw bytes `01`/`FF`: only the already-known replies (A1, A3, A4, B0, B5-B8, C0/C2 squelch, beeps `;2` for AB, AD, BF).
- Leads `81`..`9F` followed by `01`/`FF` behave as the plain key press (the first byte is read as the key; the payload is ignored or sometimes changes the result): e.g. `8F 01` put band B on a memory (text `GB3PA`, 145.500) and `8F FF` returned it to 433.500; `94 01` / `94 FF` start and stop a scan. So the payload does matter for some keys, but this is not a tuning step, and no frame changed band A or band B by one step.
Not tried: multi-byte frames longer than lead+2 bytes, a key press followed by the `B0` release before an encoder frame, and any frame sent while the body shows a menu. The service manual says the encoder pulses reach the panel CPU directly (INT1/INT0), so the body must be told about them somehow, but a capture from a real head is the reliable way to find the frame. Via the COM port, `UP` / `DW` and `BUF`/`FQ` give tuning with a documented protocol.

### Tuning-knob search, round 2 (2026-12-20)
- Manual (TM-D700 instruction manual, CALL CHANNEL and front panel pages): CALL is a toggle (press [CALL] again to go back); with the Call channel recalled, turning the Tuning control copies it to the VFO and moves one step; factory Call channels are 144.000 MHz (VHF) and 430.000 or 440.000 MHz (UHF), so the 144.000 / 430.000 values seen after our tests were the CALL channels. The Tuning control also acts as the up/down arrow keys whenever arrows are shown as button labels. The head does not need to leave CALL mode before sending knob movement: the body handles that.
- Closest documented relative: stianeklund/TS-480-Panel (head link of the TS-480). Knob frames there are ASCII letter + hex digits: `S` + 4 digits for the main VFO knob (clockwise `S0010`, counter-clockwise `SFFF0`, 16-bit signed), `T` + 2 for the multi knob, `U` RIT, `V` volume, `W` squelch, `X` IF shift. The panel also ACKs the radio's keep-alive (radio every 5 s, panel every 2 s). Same family as the D700's `C0`..`C3` squelch/volume frames, but the D700's main-knob frame is still not found.
- Tried in VFO mode on band B: every printable ASCII lead (0x21..0x7E) with payloads `01`, `FF`, `001`, `FFF`, `0010`, `FFF0`, and leads `A0`..`FE` with `0010`/`FFF0` (and earlier with `01`/`FF` ASCII and raw bytes): no frequency change.
- Key press behaviour: `88` and `84` return a flag `A1` / `A0` and refresh band B's frames, but the next key acts on band B in both cases (band B looks like the control band); `85` toggles CALL on band B and back. The V71's `B0` release frame is accepted but changed nothing visible.

### Tuning-knob search, round 3: longer frames, held keys (2026-12-20): still no knob frame
- Longer frames: every printable ASCII lead and `A0`..`FE` with 6- and 8-digit payloads in both directions (`000010`, `FFFFF0`, `00000010`, `FFFFFFF0`): only the replies already known (A1, A3, A4, B0, B5-B8). No frequency change.
- Keys `81`..`9F` (except `89`) held 1.2 s, then `B0` release: the replies are the same as a short press; the release frame produces nothing, and a long press adds no new function. The `B0` release is accepted but unnecessary.
- Side effect worth knowing: keys `83` and `8F` moved band B to frequencies that look like stored memories (432.925, 438.800, 432.300, 433.500, 434.125 recur between runs), so they probably step memory channels or recall memories, not tune in 12.5 kHz steps. Scan (`93`) steps band B at about 25 kHz.
- Conclusion: the D700 main-tuning-knob frame was not found by guessing across the plausible shapes. A capture from a real head (or from the TMD700A group) is the reliable route. Memory-recall keys (`83`, `8F`) give a way to change frequency over the panel link without it.

### What the RC-2000 and RC-D710 panel service manuals add (2026-12-20)
- RC-2000 (the TS-2000's remote panel): same panel CPU family (IC4 with TXD0/RXD0 through a TC4S81F buffer, INT1/INT0 for the rotary encoder, parallel LCD), so its head link is electrically the same design as the D700's. The manual contains no serial format, baud rate or key codes.
- It states that the key inputs are polled by the panel CPU, the rotary encoder is wired directly to the CPU, and the volume/squelch controls are read through the CPU's A/D ports and "transferred to the main unit". That fits the `C0`..`C3` frames being potentiometer readings (00..3F range seen), and means the encoder is turned into some other serial message by the panel CPU, whose format is only knowable from a head capture.
- The TMD700A groups.io group (3770 topics, about 20 new topics a year, repairs and parts) shows no protocol discussion. Not a source for this.

### State-field decoding, round 1 (2026-12-20)
Method: fresh wake per key, volume muted, each key pressed twice, every changed field recorded (script kept in the session notes, data summarised here). `;` is the beep (`;2` in the dump, `;1` once a key is pressed).

| Key | Field change (press 1, press 2) | Reading | Confidence |
|---|---|---|---|
| `8A` | `C` 0->1, then 1->2 | LOW key; `C` is the transmit power level (0 High, 1 Medium, 2 Low; matches the manual's LOW key and the COM `PC` values) | likely |
| `81` | `4` 0->8, then 8->0 | toggles bit 8 of field `4` (an indicator bit) | observed |
| `87` | `4` 0->1, then 1->0 | toggles bit 1 of `4` | observed |
| `97` | `4` 0->2, then 2->0 | toggles bit 2 of `4` | observed |
| `82` | `2` 0->2, then 2->0; first press also sends `b0197000` | toggles bit 2 of `2` | observed |
| `8B` | `5` 2->0, then 0->2 | toggles a flag in `5` | observed |
| `8D`, `8E` | `=` 7->4 and 4->7 | toggle a bit pair of the `=` mode field | observed |
| `9D`, `9E` | `=` 7->3 and 3->7 | toggle another bit of `=` | observed |
| `88` | `A` 0->1, then 1->2 | cycles a three-state field `A` (mode? VFO/MR/CALL?) | guess |
| `83` / `84` | `A` 0->1 with band B text CALL->blank and 430.000->439.450; `84` reverses | switches band B between its CALL channel and a stored VFO frequency | observed |
| `85` | `S` text toggles `CALL` | CALL key | likely |
| `86` | none in this state (earlier `I` 000->400) | unknown | guess |
| `8C`, `8F`, `99`, `A4`, `B5` | none or only noise | unknown | observed |
| `A1`, `A3`, `A4` | `2` takes a letter value (`C`, `B`, `I`), new empty `f` frame | unknown | observed |

Bit meanings for `4`, `5`, `2`, `=` and `A` are not named: the keys' labels are not known and nothing here is displayed text. `d700-core::panel::PanelState` now keeps the raw payload of every field (`fields`) and decodes `C` as the power level (`Frame::PowerLevel`, `Key::Low`), so a UI can show what is decoded and expose the rest.

### Band logic trace (2026-12-20): what is solid and what is not
Trace: fresh wake, one key at a time, full state printed (band texts, frequencies, `@`, `A`, `C`).
- **Solid:** `85` toggles `CALL` on the band whose frames are `S`/`O` (labelled band B in the decoder); `8A` cycles `C` 0->1->2->0 (power); `83` and `84` move that band between a VFO-like state (439.450 MHz, `A`=1) and a memory-like state (430.000 MHz, unnamed, `A`=0). With the CALL channel toggled off, the band returns to whichever of those it was in.
- **Likely names, in the panel CPU's key-list order (CALL, VFO, MR ...):** `85` CALL, `83` VFO, `84` MR, `8A` LOW. VFO and MR are guesses from the frequency and the `A` flag.
- **Unresolved:** which band is the control band. In this state `@` stays 1 and band A's text stays `CALL` (144.000), while every key acts on the `S`/`O` band. In earlier runs `@` changed to 2 after keys `84` and `88`. 13 other key codes were tried (81, 82, 86, 87, 8B-8F, 97, 99, 9D, 9E): none made the keys act on the `R`/`N` band. The `S`/`O` frames may belong to the control band whichever it is, in which case "band A/B" in the decoder is a naming guess; this needs a test with a known state on both bands.
- `d700-core::panel::Key` gains `Vfo` (0x83) and `Mr` (0x84), documented as guesses. They are not wired into the live page's buttons.

### Control band and TX band solved (2026-12-20)
> **Superseded 2026-12-24: the bit assignments in this section are wrong. See "KWControlHead cross-check" at the end of this file.**

Field `=` is a bitfield. The manual separates the **control band** (the band the front-panel keys act on, chosen with [CTRL], shown as "Ctrl") from the **TX band** (chosen with the left/right [BAND SEL], shown as "PTT"). Tested by pressing keys and then CALL (`85`) and seeing which band's text toggled:

| `=` value | CALL acted on | Meaning |
|---|---|---|
| 7 | band B | control B, TX B |
| 4 | band A | control A, TX B |
| 3 | band B | control B, TX A |
| 0 | band A | control A, TX A |

- Low two bits (value 3): control band, 0 = A, 3 = B. Key `8D` clears them (control A), key `8E` sets them (control B).
- Bit value 4: TX band, set = B. Key `9D` clears it (TX A, left [BAND SEL]), key `9E` sets it (TX B, right [BAND SEL]).
- Transitions seen: 7 -8D-> 4 -8E-> 7 -9D-> 3 -9E-> 7; 4 -9D-> 0 -8E-> 3.
- Confirmed in the live page against the real radio: clicking Control A moved the `CTRL` marker to band A, clicking TX A moved `PTT` to band A.
- `@` is not the control band (it stayed 2 through all of this); its meaning is unknown. `0x88` is not band select: it cycles field `A` 0->1->2, most likely the [MHz] key (off, 1 MHz, 10 MHz steps).
- Also from this round: after `81` and `82` the CALL key is ignored, which fits `81` = MNU (menu mode) and `82` = PM (the earlier run showed a `b0197000` frame). Not yet verified further.
- Decoder: `PanelState::control_band()`, `tx_band()`, `Key::{ControlA, ControlB, TxBandA, TxBandB}`; `Key::BandSelect` was renamed `Key::Mhz` (guess). The live page has Control A/B and TX A/B buttons and CTRL/PTT markers.

### Toggle-key cycles (2026-12-20): which fields each key flips
Fresh wake per key, key pressed five times, full state after each press (frames listed are the ones the body sent after that press).
- `81`: field `4` bit 8 toggles 0/8 each press (`48`, `40`, ...), plus a `P0 18` refresh. No menu text is sent, so `81` is probably not MNU.
- `87`: field `4` bit 1 set and `P` becomes `<` (`P< 18`) on the first press; later presses did nothing in this run (they toggled it in an earlier two-press run). Possibly REV (`<` looks like a reverse marker), unconfirmed.
- `97`: field `4` bit 2 toggles 0/2 each press.
- `86`: `H` (band A) or `I` (band B), whichever is the control band, toggles `000`/`400`, with the control band's `R`/`N`/`P` frames refreshed. Scan sets `800` in the same field (`I800` seen), so the `H`/`I` pair holds per-band flag bits.
- `8B`: field `5` toggles 0/2 (`50`/`52`).
- `82`: field `2` toggles 0/2 (`20`/`22`); the first press also sends `b0197000`.
- Per-band frame groups, from the dump order: band A = `X`, `H`, `R`, `N`, `P`; band B = `Y`, `I`, `S`, `O`, `P`, `Q` (the `P` after `N` is band A's). `P` shows things like `0   `, `0 18`, `< 18`.
- No key produced any menu text. Menu navigation from the panel link is unproven: either MNU is a key not yet identified or the head draws the menu itself.
- The names TONE, REV, MUTE, MHz, MNU, PM and F1-F6 cannot be assigned from these effects alone (no LCD to see). Plan: when the COM port works, set known features with the documented commands (tone on/off, CTCSS, DCS, reverse, shift, step, power, mute) and see which panel-link fields change.

### Ready for when the COM cable arrives
- `crates/d700-core/src/reply.rs`: typed parsing of COM replies (`ID`, `BUF`, `PC`, `AG`, `SQ`, `BY`, `SM`, `TNC`, `BC`; `?` and `N` as errors). `BUF` round-trips through the encoder in a test. Formats are from the community documents, **not yet checked on a radio**.
- `crates/d700-com`: `ComRadio<T: Transport>` implements `Radio`, refuses dangerous commands without a `Confirmation`, sets aside unsolicited lines. `cargo run -p d700-com --bin com_status -- <rs232-port> [baud]` sends reads only.
- `tools/field_map.py`: runs both links together; for each VFO setting (shift, reverse, tone, CTCSS, DCS, step, mode, power) it sets one value over COM, records which panel-link fields changed, restores it and verifies. Dry run by default, `--go` to run; it refuses unless the band is in VFO mode, and it never transmits or writes a memory.
- Order once the gender changer arrives: `tools/com_probe.py` (ID) -> `com_status` -> `field_map.py --go`.

### COM port first contact (2026-12-21): it works
- `ID` answered `ID TM-D700` at 9600 8N1 on the first try, through the Prolific adapter and the user's existing cable. The earlier silence was because the radio had lost power, not the cable. CTS and DSR read low even while it answered, so the command interface did not need hardware flow control here (it also worked with RTS/CTS on).
- Read-only replies seen: `FQ 00145500000,3`, `BC 0,0`, `DL 1`, `BY 0,0`, `BY 1,0`, `TNC` -> `0`.
- **Correction to the documents:** with a band in VFO mode `BUF` returns **13 fields**, with no channel and no lockout field: `BUF 0,00145500000,3,0,0,1,0,0,09,0010,09,000600000,0`. The 15-field long form (channel after the band, lockout last) is what the K7JAR/F6DQM documents give; it probably applies to a band on a memory channel but has not been seen. `reply::parse_buf` accepts both; `tools/field_map.py` accepts only the 13-field form. The **`BUF` write encoder in `command.rs` still emits the 15-field form and is unverified**: do not send it to the radio until a write has been tried on a throwaway VFO setting.
- The radio was awake through the panel link while probing (heartbeat running). Whether the COM port answers with the panel link idle has not been tested.

### Field names from COM cross-check (2026-12-21, `tools/field_map.py --go`, band A)
Each setting was changed over COM with `BUF`/`PC`, the panel link watched, then restored and verified (band A `BUF` and power identical afterwards). Raw result: `captures/fieldmap-20261221-105337.json` (local).

| Panel field | Meaning (band A) | Values seen |
|---|---|---|
| `D` | offset direction (shift) | 0 none, 1 plus, 2 minus |
| `F` | reverse | 0 off, 1 on |
| `@` | tone mode | 1 tone, 2 CTCSS, 3 DCS (tone on = 1 was already the start state) |
| `B` | TX power | 0 High, 1 Medium, 2 Low (same digits as `PC`) |
| `N` | frequency frame | AM mode replaced the `.` with byte `0x15` (`N0145\x15500`) |

- Tuning step (`BUF` step index) changed no panel field: the head is not told the step. CTCSS/DCS/tone *index* changes were not tried.
- Band B is expected to use the matching neighbours (`C` for power is consistent: `PC 1` read High and `C` started at 0). Band B shift/reverse/tone fields are unconfirmed; run `field_map.py --go --band 1`.
- This corrects the earlier guess that `@` was a control-band marker: it is the tone mode, which fits `@` changing after keys 84 and 88 (one of them is probably TONE).
- **The COM port answers only while the radio is awake over the panel link.** With the heartbeat stopped for 20 s the COM port was silent (CTS high, no reply). The radio also sends an unsolicited `PS 1` line on COM as it wakes. The app should always keep the panel link up, which it needs anyway.
- A write over COM works: `BUF` writes in the 15-field form were NOT used (the tool writes back the 13-field form it read), and the radio accepted them and restored band A exactly. So the 13-field form is the one to use for VFO writes.

### Band B field names and the tone key (2026-12-21, `field_map.py --go --band 1`)
Same method as band A; band B's `BUF` and power were identical afterwards.

| Setting | Band A field | Band B field |
|---|---|---|
| offset direction (0 none, 1 plus, 2 minus) | `D` | `E` |
| reverse | `F` | `G` |
| tone mode (0 off, 1 tone, 2 CTCSS, 3 DCS) | `@` | `A` |
| TX power (0 High, 1 Medium, 2 Low) | `B` | `C` |

- Tuning step changes no panel field; AM changed no band B field (band A's frequency frame changed instead: its `.` became `0x15`).
- Key `0x88` cycles field `A` (band B's tone mode), so it is the **TONE key** (`Key::Tone`; it acted on band B because band B was the control band). `Key::Mhz` is gone.
- `@` is band A's tone mode, not an active-band marker; the decoder's `ActiveBand` became `ToneA`. Typed accessors: `PanelState::{tone_mode, shift, reverse, tx_power}(band)`.
- `command.rs`: `Command::SetBuf` now encodes the 13-field VFO form (a test checks it reproduces the radio's own `BUF` reply byte for byte). The memory-channel form is not produced.
- Open lead: the pytmd700 project (Python 2) is said to power the radio on over RS-232 with `PS 1` and keep it alive. The reference notes conflict (K7JAR: `PS` can only turn off). Untested here. If `PS 1` works, the COM port can wake the radio, but the COM port only answered while the panel link was running, so the panel link remains the main route.

### `PS` over COM settles the conflict (2026-12-21)
Radio put in standby (panel heartbeat stopped, 30 s wait; DC supply stayed on), COM port at 9600 8N1, no panel link running:
- While it dropped to standby the radio sent `PS 1` then `PS 0` unsolicited on COM. `ID` got no reply; `PS` (read) answered `PS 0`.
- **`PS 1` powers the radio on over COM** (pytmd700 is right; K7JAR's "can only turn off" is wrong for this unit). It echoed `PS 1`, sent a short `\ri\r` toward the panel jack, and the next `ID` answered `ID TM-D700`.
- With no panel link at all, polling `ID` and `PS` every ~15 s for about three minutes got an answer every time (`PS 1`). It is not yet known whether the polling is what keeps it alive; how long it stays on with the COM port completely idle was not tested.
- So the COM port can wake the radio and talk to it on its own; the panel link is needed only for what COM cannot do (the head view and its keys).

### Encoder sweep, round 4 (2026-12-21): negative
Leads `C4`-`CF` (C0-C3 are the known squelch/volume frames and were skipped) against all 256 raw payload bytes, `lead val CR`, fresh wake, band A selected as control band (`8D`) on a VFO frequency, volume muted and squelch closed, 0.13 s between frames. **No frequency or text frame changed.** The only reply in 3072 frames was one `;2` beep during `C5`, which did not reproduce on a second pass over `C5`. Log: `captures/encoder-sweep-*.log` (local).
Together with rounds 1-3 this rules out `Cx hh` raw-byte encoder frames in `C4`-`CF`. Not ruled out: multi-byte payloads on these leads, encoder steps that need a state the body only has after a menu or key sequence, frames that need a different terminator, or a lead outside `C0`-`CF` with a raw payload (only `01`/`FF` were tried there).

### Memory-recall keys mapped (2026-12-21): 8F steps the frequency
Fresh wake, band A control (`8D`), 10 presses of each key with the panel frames and band A `BUF` (over COM, read-only) logged after each press. Log: `captures/memrecall-*.log` (local). Band A was restored afterwards with a verified `BUF` write.
- **`8F` steps band A's frequency down by 600 kHz per press**, wrapping inside the 144-146 MHz band edges: 145.500, 144.900, 144.300, 145.700, 145.100, 144.500, 145.900, 145.300, 144.700, 144.100, 145.500 (period 10). The radio applied its own repeater rule along the way (shift became minus at 145.700). The panel frame `N` carries each new frequency, and the COM `BUF` matches it, so the panel link both causes and reports the change. 600 kHz equals band A's stored offset (`000600000`); whether the step follows the offset or the tuning step is untested.
- **`84` recalls the 144.000 call channel**: frequency 144.000, tone off, CTCSS on, panel `P` shows `0 18`; pressing again changes nothing. (`85` earlier made the text field read `CALL`, so 84 and 85 are both call-related; which is which is still open.)
- **`83` did nothing** in this state for band A. Earlier it changed band B when band B was the control band, so its effect depends on state (the earlier "memory recall" frequencies for 83 and 8F were probably this stepping, not stored memories).
- So frequency changes over the panel link alone are possible, in coarse steps, without the knob. Open: find the key that steps up and the key or step that gives fine tuning; check the other unnamed keys (`8C`, `99`, `9D`..) for frequency effects with `BUF` as ground truth.

### Key scan against band A `BUF` (2026-12-21)
Keys `81`-`9F` except `8D 8E 9D 9E 8F`, five presses each, fresh wake, band A written to a known baseline first, band A `BUF` read over COM after every press. Log: `captures/keyscan-*.log` (local).
- **`89` toggles band A's reverse flag**: it is the **REV key**, not F. The `F0/F1` frame the decoder called "function" is band A's reverse flag (`F`; band B's is `G`). Renamed `Key::Reverse` and `Frame::ReverseA`/`reverse_a`. There is no known F key code now.
- **`88` cycles band A tone, CTCSS, DCS (BUF fields tone/ctcss/dcs)**: the TONE key, confirmed on band A too.
- `84` and `85` both go to 144.000 (call channel); `85` also toggled reverse in the window. `95` also tuned 144.000 (call scan start).
- **`96` changed band A's whole setup**: 433.500 (step 6, reverse on, tone index 14, CTCSS index 3, offset 1.6 MHz), then 145.500, then 430.000 across five presses (a band or memory change; exact meaning unknown). It is the only key besides `8F` that moves the frequency to something new.
- Keys with no `BUF` effect for band A (they may still change panel-only state): `81 82 83 86 87 8A 8B 8C 90-94 97-9C 9F`.
- No key steps the frequency up and no key gives a fine step: `8F` (600 kHz down) is the only stepper.
- Caution: after the scan band A was found at 433.500 on the next wake, although the scan's own final restore had put 145.500 back and the `BUF` read confirmed it. It was restored again and stayed stable for 16 s. Why the earlier restore did not stick across standby is unknown; check `BUF 0` after a standby cycle before trusting a restore.

### One-hour exploration, part 1 (2026-12-21): modes, keys, power-off
Ground truth throughout: COM `BUF`, `VMC` (mode: 0 VFO, 2 memory, 3 call), `PS`. Logs in local `captures/`.

**Big caveat for all earlier panel-link tests.** The radio wakes with band A in **memory mode** on a stored channel (433.500, reverse on, tone index 14, offset 1.6 MHz; panel `P` = `0 20`). Earlier sweeps and the first key scan ran in that mode, so their "no effect" results are weak: a knob step in memory mode changes nothing if there is no other memory to step to. Force VFO first (key `83`) before testing anything.

**Keys now confirmed against `VMC`/`BUF`:**

| Key | Effect |
|---|---|
| `83` | **VFO** (`VMC` 0), band A goes back to its VFO frequency |
| `84` | **MR** (`VMC` 2), memory channel (433.500 here) |
| `85` | **CALL**: toggles call channel (`VMC` 3, 144.000 on the VHF band, 430.000 on UHF) and back to the previous mode |
| `88` | **TONE**: cycles tone, CTCSS, DCS, off |
| `89` | **REV**: toggles reverse |
| `8A` | LOW (power); no `BUF` effect |
| `8D`/`8E` | control band A/B; `9D`/`9E` TX band A/B |
| `96` | starts/stops a **scan** of band A (`H` shows `800` while running; the frequency wanders by itself; pressing again restores the original frequency) |
| `8F` | steps the VFO down by **48 tuning steps** per press (240 kHz at 5 kHz step, 300 at 6.25, 600 at 12.5, 1.2 MHz at 25 kHz), wraps at the band edge. The offset does not matter. Only goes down. No effect in memory mode |

In VFO mode no other key in `81`-`9F` changed band A's `BUF` or mode (`81 82 86 87 8B 8C 90-92 97-9C 9F`; some may change panel-only state).

**Power-off found: the byte `0x13`.** Sweeping `C4 00..FF` with a fresh wake, the heartbeat stopped at `C4 13`. Follow-up tests from a fresh wake: `C5 13`, `30 13` and `13 CR` on its own all do the same, `0x11` afterwards does not bring the radio back, and COM `ID` goes silent (`PS` reads `PS 0` or nothing). So the trigger is the byte `0x13` wherever it appears in a frame; it is most likely the head's POWER key code (key codes are single bytes). It looks like XOFF but the radio really goes to standby. Wake again with `FF 0D`, `80 31 0D`. Constant `panel::POWER_OFF = [0x13, 0x0D]`, `PanelLink::power_off()`.
- **Never send `0x13` in any other frame or sweep.** Every earlier sweep that passed `0x13` (single bytes `01`-`7F`, and anything that included a `0x13` payload) ran against a sleeping radio from that point and its negative result is void.
- Not yet redone: single bytes `01`-`12` and `14`-`7F`. One of them could be a PTT or other transmit code, so they need the user present with a dummy load connected before they are sent.

**Invalidated:** the round-4 sweep (`C4`-`CF` x 256) and its VFO rerun both put the radio to sleep at `C4 13`, so nearly all of those frames went to a sleeping radio. Redone with `0x13` excluded and a check that the radio stays awake (next section).

### One-hour exploration, part 2 (2026-12-21): redone sweeps, all negative for tuning
Dummy load confirmed by the user (150 W 20 dB attenuator plus a 20 W load), so PTT-type codes are safe to send. Band A forced to VFO (`83`) and written to a known baseline, `0x13` excluded, radio-alive check every frame (re-wake and log if the pings stop; it never did).
- **Leads `C4`-`CF` x 256 raw payload bytes** (3060 frames, `0x13` payload excluded): no frequency change, no deaths. This is the valid version of the old round 4.
- **Single bytes `01`-`7F` and `A0`-`FE`, each plus `CR`** (`0x13` excluded): no frequency change. Replies: `04` -> `;2` beep; `C5` -> `;2` beep; `A1` -> `;1`, `f`, `2C`; `A3` and `B5` -> `20`, `P0   `; `A4` -> `f`, `2I`; `B0` -> `2A`, `;2` (key release); `B6`, `B7`, `B8` -> `P0   `. These touch panel fields `2`, `f` and `P` (possibly menu or display state) and are still unnamed. Transmit codes were allowed (dummy load) and none was seen; COM `RX` afterwards returned `RX`.
- Cumulative status of the knob: simple `Cx hh` raw frames, single bytes, ASCII-digit payloads on every printable lead (older rounds, weaker because of the memory-mode and `0x13` caveats) all show nothing. Not tried in VFO mode with a clean radio: ASCII-digit payloads on all leads (the old round 3), two-byte payloads, other terminators.
- **What works for frequency from the panel link, in VFO mode:** `83` (VFO), `84` (MR), `85` (CALL), `8F` (down 48 steps, wraps), `96` (scan); `88` TONE, `89` REV. COM `BUF` can write any frequency, step, shift, tone and offset; COM `UP`/`DW` should step one tuning step (not yet tried).
- **ASCII payloads on every lead** (`0x21`-`0x7E`, `0xA0`-`0xFE`; payloads `01 0A FF 0001 0010 FFFF 0145.600 0146000` + `CR`; 1512 frames, VFO mode, radio alive throughout): no frequency change. Together with the leads and single-byte sweeps above, the encoder frame is not any of these forms.

### COM checks and a lead from the manual (2026-12-21)
- **COM `UP` and `DW` work**: each moves the VFO by exactly one tuning step (5 kHz at step index 0: 145.500, .505, .510, .515, then back down), reply is the echoed command. So COM gives single-step tuning as well as `BUF` writes.
- **`ST` takes a parameter to set**: `ST 0` set the step index to 0 (it did not read it). Read the step with `FQ` (`FQ 00145500000,<step index>`) or `BUF`. Restored afterwards.
- `A1`/`A3` toggle panel field `2` (`2C`/`2B` then `20`) with an `f` frame; `A4` makes the COM port stop answering until `B0` is sent (`2I`), which looks like a menu-like mode that disables COM. Unnamed.
- **Manual (mic keys):** the mic plugs into the head, so Mic [UP]/[DWN] (raise/lower the frequency, memory channel or menu number; holding repeats), the PF keys and the MC-53DM keypad must all reach the body as codes over the panel link. Direct frequency entry is: [BAND SEL], [VFO], Mic [ENTER] (a PF key set to ENTER in menu 1-8-x), then digits. None of those codes has been identified; they are the best remaining targets for the knob problem, since Mic [UP]/[DWN] would give one-step tuning.

### THE TUNING KNOB FRAME FOUND (2026-12-21): `8F` + two ASCII hex digits
**`8F hh CR` where `hh` are two uppercase ASCII hex digits holding a signed 8-bit step count.** `8F 30 31 0D` = +1 step, `8F 46 46 0D` = -1, `8F 31 30 0D` = +16, `8F 46 30 0D` = -16, `8F 30 30 0D` = nothing. Same ASCII-hex payload style as the squelch and volume frames.
How it was found: the first-byte-only sweeps had excluded `8F` because it moves the frequency by itself. Sending `8F` followed by every second byte (`captures/` log, local) gave different frequency deltas; a repeat showed the result depended on the payload, and the ASCII hex digits `30 31` etc. gave exact counts. The "bare 8F steps down 48 steps" effect was the radio parsing a frame with no digits.
Verified on the real radio against COM `BUF`/`VMC`:
- Acts on the **control band** (`8D`/`8E`). Band B, control B: `+2` / `-2` moved it between memory channels (430.000 and 433.500).
- **VFO mode:** moves by that many **tuning steps** (step 12.5 kHz here: +1 = +12.5 kHz), wrapping at the programmable-VFO edges (`7F` = +127 steps from 145.000 wrapped to 144.5875).
- **Memory mode:** steps memory channels (band A 433.500 -> 145.500 -> back).
- **Call mode:** the first step copies the call channel into the VFO and steps once (430.000 -> 430.025, `VMC` 3 -> 0), exactly as the manual describes.
- Through the Rust path (`PanelHandle::tune`, `POST /tune/<n>`), `+2 -2 +16 -16 +1 -1` all moved band A as expected with a 2.5 s settle; the link thread applies a command about a second after the request.
Code: `panel::knob_frame(i8)`, `PanelLink::tune`, `PanelHandle::tune`, route `/tune/<-127..127>` (needs the `X-D700` header), live page buttons -10/-1/+1/+10, plus VFO, MR, CALL, TONE, LOW buttons.
**Consequence:** arbitrary frequencies reach the panel link alone: pick the tuning step size (the grid), then send step counts. What is still missing is a way to choose the tuning step from the panel link (it is not changed by any key found so far; COM `ST n` sets it). 12.5 kHz covers UK 2 m channels (144.800 is on the grid).
Other results of the same hour: pairs sweep (leads `82`-`B8` x 256 second bytes) found nothing else; answering heartbeat pings with `FF vv` is accepted and does nothing; COM `UP`/`DW` step one tuning step.

### F, MHz, OK, STEP and the Transceiver Lock (2026-12-21)
Keys: **`87` = [F]**, **`86` = [MHz]**, **`8C` = [OK]** while a setting is open (otherwise CTRL), `8A` = LOW, or STEP after [F]; `88` TONE, `89` REV, `8B` MUTE (field `5`).
- **Transceiver Lock.** The manual: [F] then [MHz] toggles it; while on, only PWR, [F], SQL, VOL and the mic keys work. My key-pair sweeps pressed `87` then `86` and left the lock on; it is saved in the radio and survives standby and a COM `PS 0` / `PS 1` cycle. Symptoms: every valid key (and the knob) is answered with a `g` frame plus `P0   ` and ignored; only `87`/`88` produced other frames; panel field `4` read 9 and `5` read 3. **Unlock: press `87` then `86`** (confirmed; the knob then works again).
- **Change the tuning step.** Verified on the radio: `83` (VFO), `87` (F), `8A` (STEP), then the radio shows the step as `N0 12.5` (with `H?30`); the knob frame moves through the sizes (12.5, 15.0, 20.0 for +1, +1; keys `88`/`89`/`8A`/`8B` also moved the choice); **`8C` commits** (COM `BUF` step index 3 -> 4). `83` instead abandons the change. Code: `PanelLink::change_step(delta)`, `PanelHandle::change_step`, route `POST /step/<-10..10>`, keys `Key::{Function, Mhz, Mute, Ok}`.
- End to end through the web page against COM `BUF`: `/step/1` set step index 3 to 4, `/step/-1` back to 3; `/tune/1` and `/tune/-1` moved band A by exactly one tuning step each way. Band A was restored afterwards.
- Lesson for sweeps: never send `87` followed by `86`, and read field `4`/`5` after any sweep; a `g` reply to ordinary keys means the lock is on.
- The settings-display idea generalises: pressing F then a function key opens a setting whose value the body sends in `N` (for example `N0 12.5`); the knob changes it and `8C` commits. Tone frequency (`N0 88.5`) and the other function-key settings (T.SEL, SHIFT, VISUAL, DIM) should work the same way and are the next targets.

### The menu is readable over the panel link (2026-12-21)
- **`82` is the MNU key** (enter and leave; field `2` is 2 while the menu is open and 0 otherwise). While it is open the knob frame (`8F hh`) moves through the menu and `8C` (OK) goes one level deeper; nothing outside the menu changes. `81` is a different key (field `4` bit 8; not MNU).
- **Frames:** `b0 G I S L 0 0` is the menu address (`G` group 1-3; `I`/`S` item digits or letters; `L` level: 0 top list, 1 list of sub-groups, 2 an item with a value), and `c000` followed by 15 characters is the item's current value text (right-aligned). Menu group 3 items are letters `1-9, A-P` in `S` (`I` = 0), group 2 likewise, group 1 has three levels (`b0 1 I S 2 00` = menu 1-I-S). The menu re-opens at the last position it was left at, so navigate by reading the `b` address, not by counting knob steps. Top level cycles 1, 2, 3.
- **Safety:** pressing OK on a value screen (a `c` frame showing) opens editing; the walker only presses OK on list levels, then leaves with `82`. TNC mode was unchanged (`TNC 0`) and band A was identical afterwards.
- **Values read from the radio (menu number: value):** 1-1-1 HELLO !!, 1-1-2 LEVEL 8, 1-1-3 NEGATIVE, 1-1-4 OFF, 1-1-5 MODE1, 1-2-1 LEVEL 5, 1-2-2 ON, 1-2-3 MODE1, 1-4-1 ON, 1-4-2 OFF, 1-5-2 FAST, 1-5-3 500 ms, 1-6-1 A, 1-6-2 DATA (RX) BAND, 1-6-5 UTC, 1-7-1 0.60 MHz, 1-7-2 ON, 1-7-3 CALL, 1-7-4 OFF, 1-8-1 A/B, 1-8-2 MR, 1-8-3 VFO, 1-8-4 1750, 1-8-5 OFF, 1-8-6 OFF, 1-9-1 TIME, 1-9-2 MODE 2: 61ch, 1-9-3 OFF, 1-9-4 10 min, **1-9-5 9600 bps (COM speed, as the manual says)**, **1-9-6 1200 bps (DATA speed)**, 1-9-7 NO; group 2: 2-2 WHITE, 2-4 WHITE, 2-6 WHITE, 2-9 OFF; group 3 (APRS): **3-1 NOCALL**, 3-2 NOT USED, 3-3 OFF, 3-5 OFF, 3-6 Off Duty, 3-7 OFF, 3-8 3000, 3-A OFF, 3-C MANUAL, 3-D 3 min, **3-E APK101**, 3-F ALL, 3-G km, 3-H degrees C, 3-I A, **3-J 1200 bps (PACKET SPEED)**, 3-K OFF, 3-M OFF. Blank values are items shown without text (numbers or callsign fields not captured in one `c` frame) and sub-group 1-3 was missed. Full data: `captures/menu-dump.json` (local).
- Not yet done: editing a value (OK on a value, knob, OK) and checking it with COM; the TNC on/off and DIGI keys.

### Editing a menu value over the panel link works (2026-12-21)
Tested on menu 1-1-2 (display contrast, level 8), restored afterwards. Navigation by address: `82`, knob until `b0 1 .. . 000` (group 1), `8C` into the sub-group list (`b0 1 N 1 1 00`), knob to 1-1, `8C` into the items (`b0111200` + `c000 ...HELLO !!`), knob to `b0112200`. Then:
- `8C` (OK) on the value: **edit mode**: address becomes `b0112300` (level 3), frames `c000 ...LEVEL  8` and `<7` (a cursor/edit marker).
- knob `+1`/`-1`: changes the value (`LEVEL  9`, frame `<8`); the edit is not yet stored.
- `8C` again: **commit**: `b0112200` + `c000 ...LEVEL  9`; re-reading the item later shows 9 (stored).
- `82` leaves the menu (field `2` back to 0).
Text items (callsign, comments) probably edit one character at a time with the knob and OK moving the cursor (`<7`/`<8` looks like the cursor position); not yet tried. To change a setting safely read the value back after committing.

### TNC key lead (2026-12-21): `A4`
With COM `TNC` as ground truth, a scan of every candidate key after F (tap and hold) found only `A4` that changed anything: after `A4` the panel sends `f` then `2I` (field `2` = `I`), and **the COM port stops answering** (`ID`, `PS`, `TNC` all `?`), which is what the manual says happens when the TNC is on, because the COM port is then wired to the TNC. Further `A4` and `B0` presses did nothing in that state. The state is not saved: a standby cycle (stop the heartbeat, wake again) brings the radio back with `TNC 0` and COM working.
- Other `f`/`2x` codes seen earlier: `A1` -> `2C`, `A3` -> `2B`, `B0` -> `2A` (these may be other mic/PF-style keys or TNC/APRS indicator states); not identified.
- Unproven: that `A4` is the [TNC] key and which mode it selected (APRS or packet). A bare CR on COM gave no prompt at 9600 (APRS mode would not prompt). The second step of the manual's sequence ([F] held 1 s, [TNC] again, for packet mode) gave no frames in the run after the radio had been left in that state, so it needs a clean retest after a fresh wake.
- For the digipeater: the TNC and its digipeater settings are configured through menu group 3 (APRS items, now readable and editable over the panel link) or, in packet mode, TNC commands over the COM port, which is the thing the app is meant to leave free.

### Transmit indication, and what the head link does NOT carry (2026-12-21)
- **Transmit shows on the panel link**: during a COM `TX 0` into the dummy load, field `J` went `0` -> `2` and `L` `00` -> `70` (hex); `RX` returned both. So `J` is band A's state (0 idle, 1 squelch open, 2 transmitting), `K` is probably band B's, and `L`/`M` are the meters (S-meter when receiving, power when transmitting; band A / band B). Not yet checked with a real signal for the S-meter scale.
- **The head link has no PTT.** The mic connector is on the body (user confirmed) and the service manual shows the main CPU taking the mic's PTT, UP and DOWN (and MIC PWR) as direct inputs ("remote-control keys on the microphone, not the panel link"). A PTT-code hunt over the panel link was pointless and was stopped with no transmit seen. Mic [UP]/[DWN] equivalent is the knob frame.
- **1750 Hz tone burst (TM-D700E):** Mic [CALL] sends it directly; menu 1-7-3 ("1750 KEY") makes the head's [CALL] button a [1750] button instead. This radio reads 1-7-3 = `CALL` (menu 1-8-4 = `1750` is a mic PF key assignment). Whether key `85` then triggers the burst over the panel link has not been tested.
- Transmitting from the app therefore needs the body's mic input, the TNC (APRS / packet), or COM `TX`/`RX` (documented, kept for the research tools only).
- Data point: COM `DL 0` (single band) changed panel field `=` 0 -> 4, so bit 4 of `=` is not only the TX band as first decoded; the `=` decoding needs rechecking against `BC` over COM.

### Field checks from COM changes (2026-12-21)
- TX power: `PC 0,n` changes panel `B` (band A) and `C` (band B) as already mapped (0 high, 1 medium, 2 low).
- `BC 0,1` (TX band B) moves bit 1 of `=` (4 -> 7 when control A/TX B); `DL 0` (single band) set `=` bit 2 (0 -> 4), so `=` carries dual/single-band, TX band and control band, not just the two bands.
- Squelch fully open (`SQ 0,00`) makes `J` = 1; transmitting makes `J` = 2 and `L` = 70 (see above). Volume and squelch levels do not appear in any panel field: they only travel head to body (`C0`-`C3`), so the app must keep its own copy.
- AM mode shows only as `0x15` in the frequency text (`N`).
- **COM addresses band B only while B is the control band**: with control on A, `BUF 1`, `FQ`, `PC 1` and band B writes returned `?`; after `8E` they worked. Research scripts must press `8E` before band B COM work and `8D` afterwards.
- Still unexplained (no COM command changes them): `Z`, `[`, `7`, `i`, `j`, `k`, `;`, `0xCC`, `0xFF`, `X`/`Y` (probably per-band memory-channel numbers: `000`), `R`/`S` (memory names, blank in VFO), `Q`, `P`.

### Memory channels over the panel link (2026-12-21)
- **Pick screen:** F (`87`) in VFO mode sends `41` and `P<  1`; the knob frame then changes the channel (`P<  2`, `P:  3`, ...). The marker after `P` is **`<` for a channel that holds data and `:` for an empty one** (the manual's symbols did not survive OCR); the channel number is the last three characters. Walking the knob goes through 1..1000 (the D700 has 1000 channels) then L0/U0..L9/U9 (seen as `U9` when stepping backwards from 1). `83` cancels (`40`, `P0   `).
- **Store:** F, knob to the channel, then `84` (the MR key is [M.IN] after F) writes the displayed VFO data. Tested as a no-op on channel 2 (recall it, F, `84`, writes the same data back): the reply is `40` + `R` (name) + `N` (frequency) + `P`; COM `BUF` is unchanged. The channel is untouched.
- **Recall:** `84` sends `R0<name>` (8 characters, e.g. `R0GB3PA   `), `N0<freq>` and `P0<channel>`; the knob skips empty channels. In memory mode COM `BUF 0` has the same 13 fields as VFO (no channel number), `VMC 0,2`.
- **This radio's programmed channels:** 1 GB3PA 145.500, 2 (no name) 430.000, 18 (no name) 144.000, 20 (no name) 433.500 (tone mode on, index 14).
- **Clearing a channel needs [MHz] + POWER ON** (manual), which the head link cannot do, so channel clearing is not available from the app unless a key code for it is found. Names (alphanumeric entry) are not tried yet.

### The F-row keys: T.SEL, SHIFT, VISUAL, DIM (2026-12-21)
After F (`87`), the second key gives the second function row (manual: T.SEL, SHIFT, STEP, VISUAL, DIM), verified against COM `BUF`:
- **F, `88` = T.SEL (tone frequency):** frames `46`, `H?30`, `N0 88.5    ` and `P8  8` (tone index in the `P` number). The knob steps the tone (`N0 91.5`, `N0 94.8`...), `8C` commits (COM tone index changed 09 to 11 after two steps; restored). `83` should abandon (as for STEP).
- **F, `89` = SHIFT:** applies at once and cycles offset direction none, plus, minus (field `D`, COM direction 0,1,2,0).
- **F, `8A` = STEP** (already known).
- **F, `8B` = VISUAL scan:** start frames `24`, `801`, `:1E`, then a stream of `9` frames, `9<two hex digits><level>` (`91E0` ... `92F0`), one per scan position: the bar-graph of the visual scanner. A second F, `8B` stops it. Not yet decoded further (level scale and the channel-to-frequency mapping).
- **F, `8C` = DIM:** `45`, `H070`, `N0DIM   3  ` (brightness level in the text; levels 0-4 in the manual). The knob should change it, `8C` commit; knob not tried, so the brightness was left unchanged. A second press behaved as a toggle.

### Visual scan frames, and text entry (2026-12-21)
- **Visual scan** (F, `8B`): after `24`, `801`, `:1E` the body streams `9 PP L` frames, one per scan position: `PP` is the position in hex running `00` to `3C` (61 positions, `1E` = 30 is the centre, where the radio's own frequency sits), `L` is the signal level (always `0` on a quiet band; the scale is not yet seen). The stream starts at `1E`, runs up to `3C`, wraps to `00`, and repeats about every 0.1 s per position. The frequency of position `PP` is presumably the centre frequency plus `(PP - 30)` tuning steps (unverified without signals). F, `8B` again stops it (`P0`, `50`).
- **Text entry is not working yet.** On the text item 1-1-1 (power-on message, `HELLO !!`) OK (`8C`) produced no frame and no beep, and the knob, further OK and `82` produced nothing either (the radio still answered the heartbeat); the menu then closed with repeated `82`. The message was unchanged. The manual's entry screen uses the knob to choose a character, the right arrow to move on, and keys for case, delete, insert, backspace, clear and cancel, so its keys probably carry other codes in that mode. The panel link frames for the entry screen are still unknown.
- Key `A1` does not repeat reliably: once it set field `2` = `C` with an `f` frame, a later run gave no frames and no knob response until the next wake.

### The modifier keys: `97` is F (1 s), `81` is PM; the TNC and APRS screens (2026-12-21)
Panel field `4` shows a pending modifier: bit 1 after `87` (F), **bit 2 after `97`**, **bit 8 after `81`**. The next key is then read in that row, and `83` abandons it. Each modifier is a second key row:
- **`97` = F held for 1 s** (the manual's "[F] (1 s)" row; the TNC key lives here). Tested on a quiet band with `TNC 0`:
  | after `97` | result |
  |---|---|
  | `84` | **TNC** switches on: frames `21`, `31`, `V12           OPENING TNC`, `Z1` and field `2` = 1; COM then reports `TNC 1` (APRS mode) and still answers (`TNC 0` over COM switches it off again) |
  | `88` | **LIST**: field `2` = 3; the heard-station list as `o1N N:CALLSIGN  hh:mm  comment` rows (e.g. `o11 1:M1ENA-9  22:33 MOVING`, `o14 4:MB7UP  22:33 FIXED`, `o15 5:G1SPQ  22:32 GOOD/RMC`, 8-character call, time, 8-character status). Real stations from the air |
  | `89` | the packet/terminal screen: field `2` = `W`, `y1 <date time>`, `y2 cmd:`, `y3`..`y5` (the `y` lines are the terminal text) |
  | `8B` | field `2` = `O`, frame `q1` (a message-related screen; not decoded) |
  | `8C` | **POS**: field `2` = `L`, frame `p000400 * 1:  N  00ß00.00'  W 000ß00.00'  JJ00AA` (own position and locator; no GPS fix, so zeros) |
  | `83 85 86 8A 8D 8E 9D 9E` | nothing (modifier cancelled) |
  So earlier `A1`/`A3`/`A4`/`B0`/`B5` are probably repeats/screens within these APRS modes, and field `2` values are screen numbers: 1 TNC/APRS main, 3 list, W terminal, O messages, L position, C/B/I/A others.
- **`81` = PM (programmable memory)**: `81` then `88`..`8C` recalls PM1..PM5: frames `i`, `;n`, `Ì6`/`Ì7` (the PM number), `j`, `=`, and `N`/`O` show the stored frequency (PM2 was 144.000 on band A, PM3 and PM4 gave 430.000/145.500 states on A/B; PM1 `88` changed field `7` 50 -> 10 and the band flags). The PM row has not been mapped to the stored data in detail; it moved band A (and in one case B) to the stored frequency, and the run restored band A afterwards. `81` then `83`..`86`, `8D`, `8E`, `9D`, `9E` do nothing.
- **Operational lessons:** always check COM `TNC` after exploring: `TNC 1` after a test means `97`,`84` was pressed; switch off with COM `TNC 0` (COM answers in APRS mode; it stops answering only in packet mode, which is probably what `A4` did). The TNC was off (`TNC 0`) before and after this session's tests; the beacon items (3-5, 3-C) were not touched, nothing was transmitted.

### APRS list and station detail frames (2026-12-21)
- In the APRS screens the body's replies come **late** (up to a couple of seconds, and one step behind), so an earlier "nothing happens" result in those screens was latency; scripts there must wait for the frames to stop arriving rather than use a fixed 0.5-1 s.
- **LIST** (`97`, `88` with the TNC on, field `2` = 3): five rows `o1<r> <n>:<CALL>  hh:mm <status>` (r = row 1-5; n = entry number, 1 to 10 and on). The knob frame pages the list: the first step showed entries 1-5, the next 6-10 (`MB7UW`, `MB7UT`, `MB7UIK`, `G6XHJ-9`, `M3GDW-14`). The data are real stations heard on the air.
- **Station detail** (OK, `8C`, on the list; field `2` = `N`): frames `2N`, then backtick-led rows, one field each: `` `0 <n> `` entry number, `` `D0 ``, `` `1<call> `` (8 characters), `` `2<hh:mm> `` time, `` `3 `` (symbol/direction text), `` `4------ `` course/speed, `` `5----km `` distance, `` `6<n> ``, `` `7`` and `` `8 `` latitude and longitude text (`--ß--.--'`: ß is the degree sign, shown as `ß`), `` `9<comment> `` (up to 30 characters, e.g. `MB7UW/R CRAB/D`), `` `A `` and `` `B<status> `` (e.g. `ID`), `` `C `` (text). Exiting the detail screen was not tested (the test switched the TNC off over COM, which closed the screen).
- The TNC was switched back off over COM (`TNC 0`) and band A restored after each test.

### APRS message screen, leaving APRS screens (2026-12-21)
- **MSG** (`97`, `8B`, TNC on): `2O` and `q1` (field `2` = `O`); OK (`8C`) opens the message list, field `2` = `P`, frames `r11`..`r15` (five 30-character lines, empty on this radio: no messages received).
- **Leaving an APRS screen:** `83` does nothing there (field `2` stayed `P`); `97` followed by another key (here `8C`) returned to the main screen (`2` = 1, field `4` = 0), after which the knob tunes the VFO normally. Which key is the proper back/exit key is not yet known.
- Text entry (power-on message, menu 1-1-1) still produced no response to OK even with 3-second waits.

### TNC key cycle, and what the APRS-mode key scans showed (2026-12-21)
- **`97`,`84` cycles three states:** TNC off (`Z0`, field `2` = 0) -> **APRS** (`Z1`, field `3` = 1, COM still answers and reports `TNC 1`) -> **packet** (`OPENING TNC` again, field `3` = 2; **COM now talks to the TNC**: a command like `ID` comes back as a bare echo or `?`, and `TNC 0` over COM does not switch it off) -> off. To leave packet mode use the panel key again (`97`,`84`), allowing several seconds; the panel link keeps working in packet mode.
- With the TNC on, the plain and F rows behave as without it (keys act on the VFO as before); only the `97` row changes the screen. In packet mode the `97` screens report field `2` = `G` (`89`, terminal) and `H` (`8C`) instead of `W` and `L`, so the same keys open the packet-mode versions of those screens.
- **COM `TNC 1` and band control:** the COM `TNC` command changes the TNC mode only while band A is the control band; a scan that drifted control to band B left `Z` at 0 while COM said `TNC 1`.
- **Hazards found while scanning (all recovered):** `8E` (control B), `93`-`96` (scans), `86` (MHz mode), `87` then `8B` (visual scan) leave persistent state that makes later results unreliable and, with the TNC on, `97`,`84` repeated puts the radio in packet mode where COM goes quiet. Any scripted exploration should restore (control A, scans off, VFO, band A and B data, `DL 1`) between presses.
- Keys `98`-`9C`, `9F`, `A2`, `B0`, `B5`-`B8` produced nothing in any row, even with the TNC on. `99` gave `G2` (band B reverse flag: it is a key on band B's side). Remaining codes with effects: `A1`/`A3`/`A4` (field `2` = `C`/`B`/`I` plus an `f` frame) look like APRS-mode screens: possibly the PF-key style shortcuts of the head.

### Menu text entry works (2026-12-21) — supersedes the earlier "text entry is not working"
Tested on 1-1-1 (power-on message). The earlier silence was a mix of a short wait and filtering; the edit screen answers within about 2 s.
- **OK on the text item** (`8C`) opens the editor: `b0111413`, then `c010<8 spaces>\x06HELLO !!\x0f`: the value text sits between a start marker `\x06` and an end marker `\x0f`; the character at the cursor is the first one after `\x06`. (The `010` prefix instead of `000` marks edit mode.)
- **Knob** changes the character at the cursor, and moves in this order: space and punctuation, `0`-`9`, then `a`-`z` (up), with no uppercase in the sequence; accented sets exist behind `83`. The first step from an existing uppercase letter jumps to `a`.
- **Key codes inside the editor (manual names in brackets):**
  | key | effect |
  |---|---|
  | `83` | switches character set (`6` became `à`) |
  | `84` | **case** a/A (`h` became `H`) |
  | `85` | no visible effect (probably BACK, cursor left; at the first position nothing to do) |
  | `88` | **DEL**: removes the character at the cursor, text shifts left (`\x14` fills the end) |
  | `8A` | **right arrow**: cursor moves to the next position (reply `c511`) |
  | `8B` | **INS**: inserts the current character, text shifts right |
  | `8D` | **CLR**: clears the whole field to `\x14` characters |
  | `8C` | **OK**: stores the text (`b0111200` + `c000 ...HELLO !!`) |
  | `81`, `8E` | **ESC**: abandons the edit and closes the menu (the radio then returns to the normal screen); `82` also leaves without saving |
  `89` and `97`/`9D`/`9E` had no visible effect there; `A1`/`A3` still act as in the main screen.
- **Recipe:** `82`, knob to group, `8C` into it, ..., `8C` on the item, then per character: knob to the wanted letter (a frame `8F 0B` moves 11 steps), `84` for a capital, `8A` to move on; `8C` to store. A mistake is cancelled with `81`.
- Incident: the first full test stored `6ELLO !!` because I stepped the knob 40 times with no way to reach capitals; the message was restored to `HELLO !!` with the recipe above. Menu 1-1-1 is the power-on text and nothing else depends on it.

### PM row, and keys inside the APRS list (2026-12-21)
- **PM row** (`81` then `88`..`8C`, TNC off): each sets panel field `7` to `10`, `20`, `30`, `40`, `50` (PM1..PM5 slot number x10; `7` = `50` at start-up) and sends `i`, `;n`, `Ì6`/`Ì7`, `j` and `=`; in this test band A's data did not change, band B's display moved to 144.000 for `8A` and stayed 430.000 otherwise. So the keys select the PM slot and the data may be applied to the control band only when the slot differs; the stored frequencies are not yet decoded.
- **Inside the APRS LIST screen** the `97` modifier stays pending (field `4` = 2) and keys are navigation: `88` scrolls the list by one row, `83` by five rows (page); `81`, `8E`, `82` do nothing there and `8D` goes to the packet screen (`2G`). `8C` opens the station detail. The knob also scrolls. A dedicated exit key is still unknown; the screens clear when the TNC is turned off with COM `TNC 0` (APRS mode), which is what the tests used.

### Text editor details, learned while building "type text" (2026-12-21)
- **Edit frame:** `c01<n><...>` where `<n>` is the **cursor index** (0-based) and the text sits between `\x06` and `\x0f`; the `\x06` marks the start of the field, not the cursor. Blank cells are `\x14`.
- **Cursor right (`8A`)** first answers with a short junk frame such as `c516`; the proper edit frame follows later. Code reading `c` must wait for a frame that contains `\x06` (and the new cursor index) before using it.
- **Character sets** (the knob walks each in order; `83` switches set; sets cycle):
  - set 0: `0`-`9`, `a`-`z` (first `83` from here shows `à`)
  - set 1: accented letters `à`-`ÿ` (`à` is the entry point; then `á â ã ...`)
  - set 2: space, then `! " # $ % & ' ( ) * + , - . / : ; < = > ? @ [ \ ] ^ _ ` { | } ~` and DEL.
  Case (`84`) persists from the previous character, so a lowercase letter after a capital must be toggled back.
- **After a cursor move the new cell** shows the previous cell's set; stepping the knob once reveals which set it is. The page's "type text" function works by feedback (read the cell, switch set with `83` until it is the right kind, step to the character, fix the case, move on); about 7 s per character because every key is confirmed by a fresh frame.
- Verified on 1-1-1: typed `Hello !!` and then `HELLO !!` through the page; the radio stored both, final value `HELLO !!`.

### Menu group 1-3 and FM/AM (2026-12-21)
Read through the page's menu walker (the earlier dump missed sub-group 1-3): `1-3-1` `144- 145 MHz` (a band-range choice; this value reads as 144-145 MHz on this radio), `1-3-2` OFF, `1-3-3` OFF, **`1-3-4` FM (FM/AM mode; manual: switch band A to AM here)**, **`1-3-5` OFF (AIP, advanced intercept point)**, `1-3-6` WIDE (probably FM bandwidth). Tested through the page: `1-3-4`, OK, knob +1, OK gave `AM`, and the frequency text then carries `0x15` in place of the decimal point (`0145\x15500`), as already seen from the COM mode flag; the same steps set it back to `FM` (COM `BUF` again reports mode 0).

### The web page can drive everything above (2026-12-21)
`/head` runs the same sequences used in the research: menu jump, value edit, typing text (verified: `Hello !!` and `HELLO !!` into 1-1-1), tone frequency (`F`, `88`, knob, `8C`; verified against COM tone index 09 -> 11 -> 09), memory channel list and recall, squelch and volume frames (squelch verified: `/squelch/a/0` makes panel `J` = 1, `/squelch/a/16` closes it), tuning step (`/step/±1`, verified against COM step index 3 -> 2 -> 3) and go-to-frequency (learn the step with one click, then one knob frame; 146.000 wraps to 144.000 because it is the band edge).

### DCS code select (2026-12-21)
`88` (TONE) cycles band A's tone mode off -> tone (1) -> CTCSS (2) -> DCS (3) -> off. With the mode on DCS, F then `88` (T.SEL) shows the DCS code in the `N` text (`0023`) with `H?30`; the knob steps through valid codes (23 -> 25 -> 26 ...; the code list skips numbers), `8C` stores it and returns to the normal screen (`H000`). Tested and restored to tone mode 1 with the code left at 023. The CTCSS picker (earlier) uses `P8nn` for the index; the DCS picker has no index frame, so the app must read the code text.

### The A-codes with the TNC on (2026-12-21, 10 s waits)
- `A1` -> field `2` = `C`, frames `f`, `2C` and nothing else; the next knob frame leaves the screen (`21`: back to field `2` = 1). `A3` -> field `2` = `B`, same behaviour. `A4` -> field `2` = `I`, nothing else, and **neither the knob nor OK leaves it** (it needed a COM `TNC 0` or a re-wake). `B0` and `B5` do nothing (`B5` replies `P0` only).
- None of these screens sends content frames, so they are probably display states the real head draws itself (messages/beacon indicators) rather than data screens; nothing was transmitted (no `J` = 2) while testing them, with `3-1` still `NOCALL` and beacon TX `MANUAL`. Their names are still unknown.

### Meter field during transmit (2026-12-21)
Band A keyed over COM (`TX 0`) for 1.8 s into the dummy load: panel `J` = 2 for the whole key-down time and **`L` = `20` (hex) at Low power; `70` at High power (earlier test)**, back to `00` after `RX`. So `L` (band A; `M` for band B) is a power bar: roughly Low 0x20, High 0x70 (Medium untested), scaled to a maximum of about 0x70. Band B, tuned to the same frequency, heard nothing through the dummy load (`K` = 0, `M` = 00), so the **receive S-meter scale is still unknown** (it needs a real signal; both fields idle at 00 on a quiet band). Band B and A were restored afterwards (B 430.000, A 145.500 VFO, High power).

### Page checks with the TNC and visual scan (2026-12-21)
- The page's APRS list card showed the stored stations while the TNC was on; the header chip reads `live · TNC APRS` from `Z` = 1 and field `3` (1 APRS, 2 packet).
- **Leaving the LIST screen:** pressing the TNC key (`97`,`84`) while the list is up did not change `Z` for three presses (the `97` modifier stays pending in the list, so the next key is read as a list key), yet `Z` was 0 shortly after the third press; treat the exit from APRS screens as slow and unreliable until a clean exit key is found. COM `BUF` answered normally afterwards.
- The visual scan card (F, `8B`) draws the 61 bars with the centre highlighted; stop it with F, `8B` again.

### Leaving the APRS list: `87` (2026-12-21)
In the LIST screen (field `2` = 3, field `4` = 2) each key was tried in a fresh APRS session with 12 s waits:
- **`87` (F) exits to the main screen**: frames `21`, `40`, `P0`; field `2` = 1, field `4` = 0, TNC stays on, and the knob tunes the VFO again.
- `84` (the TNC key) does nothing there; `8B` nothing.
- `8A` switches the list view: frames `o2`, then `o21`..`o25` rows (the same stations as `o1`; probably a second list ordering), pressed again it goes back (`o1`, `o11`...).
- `89` scrolls the list and `88` / `83` as noted (row / page).
The earlier "pressing TNC three times turned it off" was a lagging COM-side or panel effect, not a reliable exit; to turn the TNC off use F to leave the screen first, then `97`,`84` (twice if the radio is in APRS mode: APRS -> packet -> off).

### Whole-menu read from the page (2026-12-21)
The page's "read all menu settings" button walked every group with the knob and read 75 items (1-1-1 .. 1-9-7, 2-1 .. 2-9, 3-1 .. 3-P) in about 8 minutes, then escaped the menu. Defaults seen on this radio include: 1-2-3 SPEAKER MODE1, 1-4-1 AUTO PM STORE ON, 1-5-2 FAST, 1-5-3 500 ms, 1-6-2 DATA (RX) BAND, 1-6-5 UTC, 1-7-1 0.60 MHz, 1-7-2 AUTO OFFSET ON, 1-7-3 CALL (1750 KEY), 1-7-4 TX HOLD OFF, 1-8-1..4 PF1..PF4 = A/B, MR, VFO, 1750, 1-9-1 TIME (SCAN RESUME), 1-9-2 MODE 2: 61ch (VISUAL SCAN), 1-9-4 10 min, 3-C MANUAL, 3-D 3 min, 3-F ALL, 3-G km, 3-H C, 3-J 1200 bps.
Note: **PF4 is mapped to 1750**, so the mic's PF4 key sends the burst; the head's CALL key stays CALL.
After the walk the panel stream once turned to garbage (the body kept answering the heartbeat but frames were corrupt and COM returned nothing); stopping the server, waiting about 20 s and re-waking cleanly recovered it, then the usual restore (TNC 0, DL 1, band A BASE, B 430.000) was applied.

### Live Memories tab on the designed UI (2026-12-21)
`/` (the mock-up) now has a working Memories tab: "scan radio" steps through MR with the knob and fills the table from fields `P` (channel), `R` (name), `N` (frequency, AM from the `0x15` character), `D` (shift) and `@` (tone mode); a click on a row recalls that channel. Tested on the radio: 4 channels read (001, 002, 018, 020), recall of 018 worked, band A put back to VFO 145.500. The right-hand cards are still mock-up data (dimmed). Step, offset frequency, tone frequency and lock are not on the panel stream for a recalled channel, so those columns are not shown.

### Live APRS and Visual scan tabs (2026-12-21)
`/` now drives the radio's own screens: APRS tab (TNC key cycle, LIST/MSG/POS/TERM, row and page keys, exit with F) mirrors the screen lines; Visual scan tab starts and stops the scan (F, `8B`) and draws the 61 bars with peak hold. Tested on the radio: scan start/stop (61 bars, all level 0 on this quiet band, back to the main screen), TNC on, LIST with real stations, row step, F exit, TNC key twice to off (COM `TNC` then reads off). The Satellite tab has no data on the panel link and now says so instead of showing invented passes. The header TNC chip follows field `Z`/`3`; the static DIGI chip is hidden because digipeater state is not on the link.

### DIM (2026-12-21)
F then `8C` opens the DIM screen: field `N` text becomes `DIM   3` (then `DIM   4`, ... `DIM OFF`), `H` = `070`, field `4` = 5. The knob steps the level (+1 gave 4, +1 gave OFF, -2 back to 3); `8C` again stores it and returns to the main screen (`H` = 000, field `4` = 0). Tested and left at the starting level (3). The page has a dimmer/brighter control that does this sequence.

### Control panel on the designed UI (2026-12-21)
The designed UI (`/`, also the app window) had only the header and a row of named keys, so it could not tune or set levels. It now has a panel above every tab: tune -10/-1/+1/+10 and the mouse wheel over a band's frequency, tuning step smaller/larger with a readout (measured from one knob click up and back), go-to MHz, VFO/MR/CALL/MHz, control A/B, TONE/REV/power/MUTE, TX A/B, scan, F, F (1 s), PM, MNU, OK, ESC, and squelch A/B and volume 1/2 sliders (the levels are not reported by the radio, so the sliders only set them). The body is now fluid instead of the mock-up's fixed 1280x800.

### Handheld through a dummy load (2026-12-21)
A handheld keyed with its antenna against the dummy load and coax opened band A's squelch (squelch frame level 10) in short, chattering bursts of 1 to 4 s: `J` = 1 and `L` = `70` (full scale) on each opening, `00` between; no openings in 55 s of no keying. So the signal arrives only weakly, and `L` showed no intermediate values at that level. Not yet measured: the meter and scope scale versus signal strength (needs a steadier or variable signal), and the scope's frequency spacing. Log: `captures/handheld-test-1.log` (local).

### Volume channel mapping (2026-12-22, by ear on the internal speaker)
One band's squelch open (`J` = 1 for A, `K` = 1 for B; confirmed from the panel flags), the other closed, one volume frame raised for 4 s:
- `C1` level 6 on band A: nothing heard (too quiet); `C1` level 6 on band B: nothing; `C3` level 6 on band A: nothing.
- `C1` level 12 on band A: **noise heard**. `C1` level 12 on band B: nothing. So **`C1` is band A's volume**.
- `C3` level 12 on band A: not reported. `C3` on band B is not tested directly, so **`C3` = band B is by elimination**.
Levels below about 8 are inaudible with the squelch just open on noise. Squelch mapping (`C0` = A, `C2` = B) was already confirmed by the flags. Left afterwards: volumes 0, squelches 16.

The app remembers the squelch and volume slider positions (browser storage on its fixed loopback port 8710) and re-sends them to the radio about 3 s after the window opens, since the radio never reports these levels.

The designed UI now has a Menu tab: it shows the group > sub-group > item path, the item's value, and what the radio's menu is doing (groups, sub-groups, item, editing); previous/next (knob), enter/change value/store (OK), cancel (ESC), close (MNU) and a jump-to-item list built from the known labels. Opening the radio's menu from anywhere switches to this tab. Text entry and the settings backup stay on the engineering page.

### SSTV and the BCON key (manual, 2026-12-22)
SSTV on the D700 is only a set of settings for the optional VC-H1 (specialized communications manual, chapter 6): 2-1 MY CALL (8 chars), 2-2 colour, 2-3 MESSAGE (9), 2-4 colour, 2-5 RSV (10), 2-6 colour, 2-7 SUPERIMPOSE (sends the text to the VC-H1), 2-8 TX MODE (the VC-H1's SSTV mode), 2-9 VC SHUTTER (CTCSS remote trigger). The same manual's troubleshooting table names **F (1 s), BCON** as the key that switches the APRS beacon on: the `97` row's BCON key is not yet mapped (candidate: `8A`, untested; it can transmit).


## KWControlHead cross-check (2026-12-24)

KE4PJW published reverse-engineering notes and a decoded capture of the same head-to-body link made with an inline tap on a working head (https://github.com/ke4pjw/KWControlHead, no licence file; their files are kept only in the git-ignored `captures/kwcontrolhead/` and are not redistributed here). Their claims were treated as hypotheses and tested on this radio before anything was changed.

| Claim | Test here | Result |
|---|---|---|
| `9D`/`9E` are the volume knobs held, which toggle the single-band display, not a TX key | `9D` from `=3`: `=` 3 -> 7, `J` stayed 0. Again: 7 -> 3 | confirmed |
| `8D`/`8E` select the band for control and PTT together | `=` 3 -8D-> 0 -8E-> 3 | confirmed |
| `8C` is CTRL: moves only the control band | `=` 3 -8C-> 1, then `=` 1 | confirmed |
| `=` bits: 1 = PTT on B, 2 = control on B, 4 = single-band display | COM `BC` read in six states: `=0` `BC 0,0`; `=3` `BC 1,1`; `=1` `BC 0,1` | confirmed independently |
| `99` (REV held) starts ASC | `99` alone: no change. `89` then `99`: field `F` 1 -> 2; `89` again: `F` 0 | confirmed, but only after `89` |
| `92` is MNU held | `82` then `92`: no change in field `2`, `b`, `c`, `V` or `W` | not confirmed, no visible effect |
| the head sends `B0` after each key | `B0` alone and after `83`: no change | not needed by the radio |

Corrections this makes to our earlier notes:
- `=` bit 0 (value 1) is the TX band (set = B), bit 1 (value 2) is the control band (set = B), bit 2 (value 4) is the single-band display. The older table above had bit 4 as "TX band" and treated `9D`/`9E` as band selectors. They are volume knob long-presses. `PanelState::tx_band()`, `control_band()` and the new `single_band()` follow the bits above; `=1` and `=2` are now decoded instead of returning unknown.
- The COM `BC x,y` command reports the same state (y = 1 when band B transmits, x = 1 when band B is the control band).
- Whether the radio really transmits on the band `=` bit 0 names has not been keyed on air; the `BC` command and the manual agree with it.
- Key `Key::TxBandA/B` became `Key::SingleBandA/B`; the web names are `single_a` and `single_b`. `Key::ReverseLong` (`99`) was added as `rev_long`; send `rev` first.

Claims in their notes not yet tested here: `0xA7` (F held at power-on enters a demo mode, tag `e`), `0x9C` (OK held scrolls the APRS detail view), the popup tags `V`/`W` ("OPENING TNC"), `T` (incoming APRS station), `e`, and their APRS detail (`` ` ``) and list (`o`) frames.

### APRS list and detail frames (tested 2026-12-24)

Checked against the radio (TNC on, 35 stations in the packet list), with every raw frame logged (`captures/kw-aprs-frames2-*.log`, local only).

- **List frame `o<cursor><row><text>`**: the first digit is the highlighted row (1 to 5), the second is the row on screen. Our old code called it a page digit; it was always 1 only because the cursor had never been moved.
- **Cursor moves**: tuning knob `8F 46 46` (-1) moves the cursor *down* one row (1 to 2 to 3 to 4). The radio sends a bare `o<cursor>` first (`o2`), about 200 ms later the full list again with the new cursor digit. `8F 30 31` (+1) at the top row changes nothing. The knob frame must be the two ASCII hex digits; a raw `01` or `FF` byte is not understood (my first run sent raw bytes and its cursor results were discarded).
- **OK (`8C`) on the list** opens the detail screen (field `2` = `N`) for the highlighted station. The knob inside the detail screen moves to the neighbouring station (entry 4 to entry 3) and redraws. `87` goes back to the list, `87` again to the TNC main screen.
- **Detail frames `` `<field><text> ``** (the field map from the KWControlHead notes, all checked against the radio's own screen): `0` packet number in the list, `D` always 0 here, `1` callsign, `2` time heard, `3` not understood (`1C03`, `0E`, `1/r` seen: looks like a flag digit plus APRS symbol table and code), `4` grid square, `5` distance (`----km` while the radio has no own position), `6` always 0, `7` latitude and `8` longitude (`N 50\xdf51.26'`, byte `DF` = degree sign), `9` comment, `A` not understood (`---`), `B` station type (FIXED, OBJECT, GOOD/RMC seen), `C` extra: PHG (`pw09W h0195M ant3dB omni`) for fixed stations, `cse000. s000k` (course and speed) for NMEA/moving ones, `from:<call>` for objects.
- Code: `PanelState::aprs_cursor()` and `PanelState::station_detail()` (with a test built from these frames). The APRS tab now shows the list with the cursor row highlighted and the detail as a labelled table. Its "row" buttons were the wrong way round (the old `row -` moved the cursor down) and are now "row up" and "row down".
- Not tested: `9C` (OK held) in the detail view, the `T`/`V` popups for an incoming packet (need live traffic; none arrived), and the second list view.

### KWControlHead cross-check, second round (2026-12-24)

Every remaining point where their notes differed from ours, tested on the radio (raw frames in `captures/kw-*.log`, local only).

| Point | Their claim | Result |
|---|---|---|
| Tag `Z` | `Z0` = single-band display, `Z1` = dual-band; the TNC on band A is suspended | **Both views are partly right.** `Z` is "TNC running". Single-band with band B (`=7`) and the TNC on: `Z` 1 -> 0 and the screen leaves the TNC page; turning it off again: `Z` back to 1. Single-band A (`=4`) never touched `Z`, nor did single-band with the TNC off. Just after a wake `Z` can read 0 for a few seconds while the TNC starts (`6` = `021`, `[` = `1`), then `Z1`, `6001`, `[0`. |
| Tag `4` | display mode: `41` F, `45` step select, `46` tone select, `48` PM, `49` locked, `4E` locked plus F | **Confirmed**, ours was a partial reading. Seen: F -> `1`; F then LOW (STEP) -> `5` with `N` = `12.5`; F then TONE (T.SEL) -> `6` with `N` = tone Hz; PM (`81`) -> `8`; locked -> `9`; locked then F -> `E`. A second F cancels, `83` cancels PM. |
| Transceiver lock | F then MHz | **Confirmed** on the radio (4 = `9`, then `E` after F, then F and MHz unlocked, `4` = `0`). Two F presses in a row cancel the F, so the unlock needs exactly one F then MHz. |
| `9D` and `9E` | one shows single-band for band A, the other band B | Not distinguishable on the link: both toggle bit 2 of `=` (control A: `0` -> `4` for either key; control B: `3` -> `7`). The first press after the TNC page opens can be ignored. |
| `9C` (OK held) scrolls the APRS detail | no frames at all came back, twice, in the detail view | **not reproduced** |
| `A7` | demo mode, body replies `e1` | **Confirmed**, and it is a toggle: `A7` -> `e1`, and `e` stays 1 across a re-wake and a standby; a second `A7` -> `e0`. Keys still work in demo mode. |
| `0x13` | appears in their capture without a power-down | In their log it is the first byte of a boot-time frame (`13 11 C0 0B`) and the radio keeps running. Our bare `13` + CR is still the power-off; not re-sent. |
| Popup tags `V`, `6`, `m` | `V12 OPENING TNC`, `6001`, `m00` when the TNC opens | **Confirmed** (same frames in our logs). `T` (incoming packet) could not be tested: the dummy load receives no APRS traffic. |
| Tag `[` | `0` = 1200 baud, `4` = 9600 | consistent (`[0` with menu 3-J at 1200 bps); the baud change itself was not tried, their notes say it destabilised their radio |
| Squelch range | the head's knob reports 0 to 31 | **Our slider went to 63 and that is a bug.** Band A, three runs each: `0x00` open; `0x08`, `0x10`, `0x1F`, `0x20` closed; `0x21` up to `0x3F` open again (invalid levels open it). The frame builder now clamps to 31 (`SQUELCH_MAX`) and the slider maximum is 31. |
| Volume range | VOL 0 to 63 | consistent; we keep our own cap of 24 |

Side effects seen while testing: `8A` is the LOW (power) key, it changed band A's power until I cycled it back to High.

### PM off: what changed the radio's settings (2026-12-24)

Between two wakes the radio's saved setup changed: power-on text frame `d`, DIM `;`, `j`, mute `5`, `7`, tone mode `@`, band B 433.500 instead of 430.000, the tone numbers in `BUF`. No configuration was loaded from anywhere. The cause was my own `4`-tag test: `81` (PM) followed by `87` (F). Inside the PM selector F means **PM off**.

- The radio runs either in a PM (programmable memory) or in its plain settings, and it **boots into whichever was active**, also after standby. Here PM 5 was active (`81` then `8C` recalls it).
- Boot state with PM 5: `;3`, `j1`, `d` = `HELLO !!`, `5` = `50`, `7` = `50`, `@1`, band B 430.000, BUF tone numbers `09`/`09`.
- After `81` then `87`: `;2`, `j0`, `d` = a text of the plain settings, `5` = `52` (mute on), `7` = `00`, `@0`, band B 433.500 (that frequency belongs to the plain settings; the 430.000 I had written was stored in the PM).
- Reproduced exactly with only `81` and `87`; restored with `81` and `8C`, then checked after a real standby.
- The COM command `MES` (power-on message) read `HELLO !!` the whole time, so the callsign-like `d` text is not the menu 1-1-1 value. It belongs to the plain settings.
- The radio answers PM off with a burst of binary data that our frame decoder cannot read: field values turn to garbage for a few seconds (the same happened on PM 3 and PM 4 recalls). Wait about 30 s, then re-wake.
- Warning for the app: the PM button followed by F switches PM mode off, as on the real head. It is not blocked.
- PM 1 to 5 contents seen (`81` then `88`..`8C`): PM 3 holds band B 144.000 and tone on; PM 5 is the usual setup. PM 1 and PM 2 came back identical, one of the two recalls probably did not register. Their `4` tag notes say F in the selector is "PM off if a PM is active", which matches.

### Held-key sweep, BCON, `92`, unknown tags (2026-12-25)
- **Tags `7`, `X`, `Y`, `k`** did not change through idle, power changes (High/Medium/Low), TX into the load, menu, MR/CALL/VFO, volume, squelch, mute, TONE or REV. `7` differs between PM 5 (`50`) and the plain settings (`00`), so it is a stored setting, not a live reading. None of them is a voltage; no voltage is available on the panel link or in the COM command set.
- **TONE cycles four states** (tone, CTCSS, DCS, off); BUF's tone flags show it.
- **BCON = `97` then `8A`** (manual: F (1 s) row, third key, same as the LOW position). With the TNC off and on the radio accepted the key (a `40` and `P0` refresh only) but COM `BCN` stayed 0 and nothing transmitted. Probably refused while MY CALL is `NOCALL`; not tested with a callsign set.
- **`92` (MNU held)** had no effect from the normal screen, after F, or inside the menu.
- **`98`, `9A`, `9B`, `91`** (TONE, LOW, MUTE, PM held) had no effect. The manual lists no held function for these keys. One run lost the link after `9A` (the radio went quiet and later sent a binary burst), but `9A` alone, repeated with a fresh wake, did nothing, so that was a link drop, not the key.
- Skipped on purpose: `F` then held keys (M.IN, C.IN write memories), the `0x20` power-on codes (reset combinations), and `0x13`.

### PM number, APRS detail fields, power bar, app checks (2026-12-26)
- **Tag `7` is the active PM number**: `10` = PM 1, `20` = PM 2, `30` = PM 3, `50` = PM 5, `00` = plain settings (no PM). Recalled PM 1, PM 2 and PM 5 separately with 8 s settles and read the value each time; PM 3 read `30` in the 2026-12-24 survey. Core decodes it as `PanelState::active_pm()`. The earlier "PM 1 and PM 2 identical" reading was a missed recall: they differ (PM 1 had band A power Medium and `j0`; PM 2 `j1`, power High). `;` settles several seconds after the recall, so read it late.
- **APRS detail field `3`** (4 characters, surveyed over all 35 stored stations): a leading `1` is followed by the APRS symbol table character and symbol code as sent on the air (e.g. `/` plus a code); a leading `0` is followed by one or two characters that look like the radio's own icon index (`E` digipeater, `G` weather, `F`/`FD`/`FI` igate or node, `7`/`D` mobile, `C03` NMEA). Detail field `B` (station type) values seen: FIXED, MOVING, Mic-E, COMPRESS, WEATHER, OBJECT, STATUS, GOOD/RMC, TM-D700, TH-D7.
- **APRS detail field `A`** was `---` for every station, including moving ones, as was the distance in `5`. Both are probably bearing and distance from the own position, which is unset. Not confirmed.
- **Power bar** (`L`, band A, TX into the dummy load via COM `TX 0`): High `70`, Medium `50`, Low `20` (hex). Band B was not keyed.
- **PM-off guard**: `/key/f` now answers 409 while a PM recall is pending (tag `4` = `8`); `/key/pm_off` sends the F. The page asks for a second F press within 5 s. Tested in the app page against the radio: PM then F was refused, nothing reached the radio, and VFO cancelled the pending PM.
- **App page checks against the radio**: step readout shows the step (12.5 kHz); Menu tab opens the menu (it opened on the last group, SSTV), next works, "jump to an item" reached 1-1-1 (power-on message), close menu works and left the radio unchanged. The lock button is on the engineering page and uses a browser confirm dialog; it was not clicked (lock and unlock by keys were confirmed on 2026-12-24).

### BCON confirmed (2026-12-26)
With MY CALL (menu 3-1, COM `MYC`) set to a real callsign instead of `NOCALL`, the TNC on and beacon TX mode MANUAL, **`97` then `8A` (F held, then the LOW position) transmits one APRS packet per press**: field `J` goes 0 -> 2 and the power bar `L` 00 -> `70` for about 1 s, then back. COM `BCN` stayed 0 (it is the beacon-on mode used by PTT/AUTO, not the manual send). The earlier null result was the unset callsign. One new tag, `f` (empty payload), appeared once during the first press. The app has a "BCON (sends a beacon)" button (two key presses).

### Own position: APRS detail distance and bearing (2026-12-26)
Stored a made-up position in COM `MP 1` (format `ddmmmmnnDDDMMMMee`: degrees, minutes with two decimals, 00 N/01 S, 00 E/01 W) and opened the APRS detail view: **field `5` is the distance from the own position** (`97.4km`, ` 219km`, ... six characters) and **field `A` is the bearing in degrees** (three digits, `355`), both `---`/`----km` while the position is empty. Checked by hand: a station about 52 arc-minutes north of the dummy point came out at 97 km, bearing 355. The position slot was restored afterwards (`MP 1,00000000000000001`). Core now decodes `StationDetail::bearing`.
- **Operational lesson (again):** after `97`,`84` leaves the TNC screen with `Z1`, COM `TNC 0` did *not* leave things clean: the head screen kept field `2` = 1, field `3` read 2 (packet), and COM answered with the TNC's own `cmd:`/`?EH` prompt, so my restore commands went to the TNC and were ignored. Another `97`,`84` returned it to off (`Z0`, `2` = 0) and COM answered again. Always confirm COM answers `TNC 0` as a radio command (and a command that reads a value) before relying on a COM write.
