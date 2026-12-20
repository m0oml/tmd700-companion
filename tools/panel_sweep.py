#!/usr/bin/env python3
"""TRANSMITTING sweep of short frames on the TM-D700 panel jack (J602). Needs --go.

Sends every frame of two shapes, with a short listen after each:
  B: 80 XX 0D   (the TM-V71 key-frame shape)      XX = 00..FF
  A: XX 0D                                        XX = 00..FF
The body is known (see docs/PANEL-LINK-RESEARCH.md) to answer ANY byte with one lone 0D after
about 40 ms (3 s hold-off). The sweep stops at the first reply that is anything else, and
prints the frames just before it, so you can see what woke it.

Safety: radio on a dummy load, adapter on 5 V, PB (contact 2) unconnected. Watch the DC supply
current and listen for relays/fans too: a wake-up may show there before any serial reply.
Resume with --shape and --start after a stop.

  tools/panel_sweep.py --go                 # both shapes, B first
  tools/panel_sweep.py --go --shape A --start 0x40
  tools/panel_sweep.py --selftest
"""
import argparse, datetime, os, pty, select, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import panel_capture as pc


def frame(shape, x):
    return bytes([0x80, x, 0x0D]) if shape == "B" else bytes([x, 0x0D])


def drain(fd, dec, seconds):
    out = b""
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        r, _, _ = select.select([fd], [], [], 0.02)
        if r:
            try:
                out += bytes(b for b, _ in dec.feed(os.read(fd, 4096)))
            except BlockingIOError:
                pass
    return out


def sweep(path, baud, shapes, start, spacing, log, stop_on_unusual=True):
    fd = pc.open_port(path, baud, os.O_RDWR)
    dec = pc.Decoder()
    recent, unusual, sent = [], [], 0
    try:
        drain(fd, dec, 0.6)  # discard open-time artefacts
        for shape in shapes:
            for x in range(start if shape == shapes[0] else 0, 256):
                fr = frame(shape, x)
                os.write(fd, fr)
                sent += 1
                rx = drain(fd, dec, spacing)
                recent = (recent + [(fr, rx)])[-4:]
                line = f"TX {fr.hex(' '):9s} RX {rx.hex(' ')}"
                log.write(line + "\n")
                if rx.strip(b"\r"):
                    unusual.append((fr, rx))
                    print(f"\n*** UNUSUAL REPLY after frame {shape}:{x:02X}")
                    for f, r in recent:
                        print(f"   TX {f.hex(' '):9s} RX {r.hex(' ')}  |{pc.asc(r)}|")
                    if stop_on_unusual:
                        log.flush()
                        return sent, unusual
                if x % 32 == 31:
                    print(f"  shape {shape}: through {x:02X} ({sent} sent)", flush=True)
    finally:
        os.close(fd)
    return sent, unusual


def selftest():
    m, s = pty.openpty()
    path = os.ttyname(s)
    def radio():
        buf = b""
        while True:
            r, _, _ = select.select([m], [], [], 5)
            if not r:
                return
            buf += os.read(m, 64)
            while b"\r" in buf:
                fr, _, buf = buf.partition(b"\r")
                os.write(m, b"01\r" if fr == b"\x80\x5a" else b"\r")
    threading.Thread(target=radio, daemon=True).start()
    import io
    log = io.StringIO()
    n, un = sweep(path, 57600, ["B", "A"], 0, 0.01, log)
    assert un and un[0][0] == b"\x80\x5a\r" and n == 0x5B, (n, un)
    print("selftest ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", default=pc.BY_ID if os.path.exists(pc.BY_ID) else "/dev/ttyUSB0")
    ap.add_argument("--baud", type=int, default=57600)
    ap.add_argument("--shape", choices=["A", "B"], help="only this shape")
    ap.add_argument("--start", type=lambda v: int(v, 0), default=0)
    ap.add_argument("--spacing", type=float, default=0.15, help="seconds listened after each frame")
    ap.add_argument("--go", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if not a.go:
        sys.exit("Refusing to transmit without --go.")
    shapes = [a.shape] if a.shape else ["B", "A"]
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/sweep-%Y%m%d-%H%M%S.log")
    with open(name, "w") as log:
        log.write(f"# sweep {datetime.datetime.now().isoformat()} baud={a.baud} shapes={shapes} start={a.start:#x}\n")
        n, un = sweep(a.port, a.baud, shapes, a.start, a.spacing, log)
    print(f"\n{n} frames sent; unusual replies: {len(un)}; log: {name}")


if __name__ == "__main__":
    main()
