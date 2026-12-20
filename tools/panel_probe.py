#!/usr/bin/env python3
"""TRANSMITTING probe for the TM-D700 panel jack (J602). Run only when you mean to.

Unlike panel_capture.py this WRITES to the radio. It sends a few short, fixed frames and
listens for any reply. Frames are guesses taken from the TM-V71 head protocol
(github.com/stianeklund/tmv71), NOT known to be valid for the D700.

Before running:
  * adapter on 5 V logic; GND -> contact 3 (red), adapter RX <- contact 4 (green, body TXD),
    adapter TX -> contact 5 (yellow, body RXD). PB (contact 2, black, 10 V) stays unconnected.
  * radio on a dummy load or with the antenna disconnected; DC applied (CPU is in standby).
  * you must pass --go, or nothing is sent.

Examples:
  tools/panel_probe.py --go --baud 57600                 # keep-alive FF 0D only
  tools/panel_probe.py --go --baud 57600 --wake          # also the V71 power-on key frame 80 41 0D
  tools/panel_probe.py --go --scan                       # keep-alive at every common baud rate
  tools/panel_probe.py --go --baud 57600 --frame "80 30 0D"   # a frame you choose (hex)
  tools/panel_probe.py --selftest                        # no hardware
"""
import argparse, datetime, os, pty, select, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import panel_capture as pc

KEEPALIVE = bytes.fromhex("FF 0D")
WAKE = bytes.fromhex("80 41 0D")  # V71 "ON" key frame; unverified on the D700


def listen(fd, dec, seconds, t0, log, label):
    got = []
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            try:
                data = os.read(fd, 4096)
            except BlockingIOError:
                continue
            now = time.monotonic() - t0
            bs = bytes(b for b, _ in dec.feed(data))
            if bs:
                got.append(bs)
                line = f"{now:9.3f}s  RX {label}: {bs.hex(' ')}  |{pc.asc(bs)}|"
                print(line); log.write(line + "\n"); log.flush()
    return got


def probe(path, baud, frames, repeat, wait, log, quiet_first=1.0):
    fd = pc.open_port(path, baud, os.O_RDWR)
    dec = pc.Decoder()
    t0 = time.monotonic()
    log.write(f"# ---- {baud} baud ----\n")
    replies = 0
    try:
        replies += len(listen(fd, dec, quiet_first, t0, log, "idle"))
        for fr in frames:
            for _ in range(repeat):
                line = f"{time.monotonic() - t0:9.3f}s  TX {fr.hex(' ')}"
                print(line); log.write(line + "\n"); log.flush()
                os.write(fd, fr)
                replies += len(listen(fd, dec, wait, t0, log, "reply"))
    finally:
        os.close(fd)
    return replies


def selftest():
    m, s = pty.openpty()
    path = os.ttyname(s)
    seen = []
    def radio():
        buf = b""
        while len(seen) < 3:
            r, _, _ = select.select([m], [], [], 3)
            if not r:
                return
            buf += os.read(m, 64)
            while b"\r" in buf:
                fr, _, buf = buf.partition(b"\r")
                seen.append(fr + b"\r")
                os.write(m, b"OK\r")
    threading.Thread(target=radio, daemon=True).start()
    import io
    log = io.StringIO()
    n = probe(path, 57600, [KEEPALIVE, WAKE], 1, 0.3, log, quiet_first=0.1)
    print(log.getvalue(), end="")
    assert seen[:2] == [b"\xff\r", b"\x80A\r"], seen
    assert n >= 2, n
    print("selftest ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", default=pc.BY_ID if os.path.exists(pc.BY_ID) else "/dev/ttyUSB0")
    ap.add_argument("--baud", type=int, default=57600)
    ap.add_argument("--scan", action="store_true")
    ap.add_argument("--wake", action="store_true", help="also send 80 41 0D (V71 power-on key frame)")
    ap.add_argument("--frame", action="append", default=[], help='extra hex frame, e.g. "80 30 0D" (repeatable)')
    ap.add_argument("--repeat", type=int, default=3, help="times to send each frame")
    ap.add_argument("--wait", type=float, default=1.0, help="seconds to listen after each send")
    ap.add_argument("--go", action="store_true", help="required: confirms you want to transmit")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if not a.go:
        sys.exit("Refusing to transmit without --go. Read the notes at the top of this file first.")
    if not os.path.exists(a.port):
        sys.exit(f"{a.port} not found")
    frames = [KEEPALIVE] + ([WAKE] if a.wake else []) + [bytes.fromhex(f) for f in a.frame]
    rates = pc.SCAN_RATES if a.scan else [a.baud]
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/probe-%Y%m%d-%H%M%S.log")
    total = {}
    with open(name, "w") as log:
        log.write(f"# panel probe {datetime.datetime.now().isoformat()} port={a.port} TRANSMITS\n")
        for r in rates:
            print(f"\n== {r} baud ==")
            total[r] = probe(a.port, r, frames, a.repeat, a.wait, log)
    print("\nreplies received per baud rate:", {r: n for r, n in total.items()})
    print(f"log: {name}")


if __name__ == "__main__":
    main()
