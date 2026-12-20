# TM-D700 A/E front-panel connectors: COM, DATA and panel jack

Sources: Kenwood TM-D700 Specialized Communications manual (B62-1273-20, the "connecting with a personal computer" page) and the service manual B51-8504-00. The panel-jack contact order was **measured** on a real radio; the rest is from the manuals and has not been tested here.

## COM port (PC control, and the internal TNC's terminal)
DB-9 **male** on the front of the main unit. True RS-232 levels through an ADM3202 driver. Use a **straight** cable (pin 1 to 1 ... 9 to 9), not a null-modem.

| Pin | Name (as seen from the computer) | Radio side function |
|---|---|---|
| 1 | DCD | not used |
| 2 | RXD | radio **TX** data (to the computer) |
| 3 | TXD | radio **RX** data (from the computer) |
| 4 | DTR | Data Terminal Ready |
| 5 | GND | signal ground |
| 6 | DSR | Data Set Ready |
| 7 | RTS | RX enable |
| 8 | CTS | TX enable |
| 9 | RI | not used |

- Default 9600 8N1; menu 1-9-5 selects 9600 / 19200 / 38400 / 57600. The manual says to leave 9600 when using the TNC.
- Carries the documented PC command set (`ID`, `FQ`, `BUF`, ... see COMMAND-REFERENCE.md) and, when the TNC is on, the TNC's terminal. The two share the port, which is why the panel-jack route is being explored.
- Hardware flow control (RTS/CTS) is documented for the TNC terminal and the main CPU has `CTS2`/`RTS2` pins for this UART. Whether the command interface needs them is not known; wire all lines straight through to be safe.
- Never connect a 5 V TTL USB adapter (such as the CH340 used on the panel jack) here.

## DATA port (external TNC audio interface)
6-pin mini-DIN on the front. Mates with the optional PG-5A cable.

| Pin | Name | Function |
|---|---|---|
| 1 | PKD | packet data input, TX audio from the TNC |
| 2 | DE | ground for PKD |
| 3 | PKS | packet standby: the TNC can inhibit the mic input while sending packets |
| 4 | PR9 | detected 9600 bps data out (500 mV p-p, 10 kohm); also the common pin for 1200 and 9600 bps |
| 5 | PR1 | detected 1200 bps data out (500 mV p-p, 10 kohm) |
| 6 | SQC | squelch control output: +5 V open, 0 V closed |

- Speed is chosen in menu 1-9-6 (default 1200).
- If the external TNC has one common data input pin, connect it to **PR9**. **Never short PR9 to PR1.** Do not apply DC to PR1.
- An external TNC or sound-card modem on this port would leave the COM port free for control (untested idea).

## PANEL jack (J602 on the body): the head link
6-position modular jack, only the middle four contacts wired. Latch tab down, left to right:

| Contact | Signal | Notes |
|---|---|---|
| 1 | NC | |
| 2 | PB | about 10 V panel power: **leave unconnected and insulated** when using a logic adapter |
| 3 | GND | measured (the only contact with continuity to DC ground) |
| 4 | body TXD | 5 V logic, 57600 8N1 |
| 5 | body RXD | 5 V logic |
| 6 | NC | |

Protocol notes are in PANEL-LINK-RESEARCH.md. The mic jack (J800) is also modular but is a different connector.
