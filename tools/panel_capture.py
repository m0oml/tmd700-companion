#!/usr/bin/env python3
"""Listen-only UART capture for the TM-D700 panel jack (J602).

SAFETY: this script never transmits. The port is opened O_RDONLY, so no write is
possible. Wire only GND and the adapter RX (to body TXD, contact 4). Leave the
adapter TX and the PB (10 V) wire disconnected. The adapter must be set to 5 V logic.

Usage:
  tools/panel_capture.py --baud 57600 --seconds 60     # one rate, power-cycle the body meanwhile
  tools/panel_capture.py --scan --seconds 10 --prompt  # try each rate, ask before each
  tools/panel_capture.py --selftest                    # no hardware needed

Linux only (uses termios, no third-party packages). Logs go to captures/ (git-ignored).

The CH340 never reports framing errors, so a wrong baud rate shows up as junk bytes, not
as errors. The scan therefore scores content (printable text, CR-terminated frames, repeats).

Markers: when run in a terminal, press Enter (optionally type a label first) at the
moment you power the radio on or off; a MARK line is written to the log at that time.
"""
import argparse, collections, datetime, os, pty, select, sys, termios, threading, time, tty

BY_ID = "/dev/serial/by-id/usb-1a86_USB_Serial-if00-port0"
SCAN_RATES = [57600, 9600, 19200, 38400, 115200, 4800, 2400, 1200, 230400]
SPEEDS = {r: getattr(termios, f"B{r}") for r in SCAN_RATES}


def open_port(path, baud, flags=os.O_RDONLY):
    fd = os.open(path, flags | os.O_NOCTTY | os.O_NONBLOCK)
    tty.setraw(fd)
    a = termios.tcgetattr(fd)
    a[0] = termios.PARMRK | termios.INPCK  # report framing/parity errors in-band (FF 00 xx)
    a[2] = (a[2] & ~(termios.CSIZE | termios.PARENB | termios.CSTOPB | termios.CRTSCTS)) \
        | termios.CS8 | termios.CLOCAL | termios.CREAD
    a[4] = a[5] = SPEEDS[baud]
    a[6][termios.VMIN] = 0
    a[6][termios.VTIME] = 0
    termios.tcsetattr(fd, termios.TCSANOW, a)
    termios.tcflush(fd, termios.TCIFLUSH)
    return fd


class Decoder:
    """Turns the PARMRK byte stream back into (byte, error_flag) pairs."""

    def __init__(self):
        self.state = 0  # 0 normal, 1 saw FF, 2 saw FF 00 (next byte is the errored one)

    def feed(self, data):
        out = []
        for b in data:
            if self.state == 0:
                if b == 0xFF:
                    self.state = 1
                else:
                    out.append((b, False))
            elif self.state == 1:
                if b == 0xFF:
                    out.append((0xFF, False))
                    self.state = 0
                elif b == 0x00:
                    self.state = 2
                else:  # should not happen; treat both as data
                    out.append((0xFF, False)); out.append((b, False)); self.state = 0
            else:
                out.append((b, True))
                self.state = 0
        return out


def asc(bs):
    return "".join(chr(b) if 32 <= b < 127 else "." for b in bs)


def capture(path, baud, seconds, log, gap_ms=20.0, stop=None):
    """Listen for `seconds` (None = until Ctrl-C). Returns stats dict."""
    fd = open_port(path, baud)
    dec = Decoder()
    t0 = time.monotonic()
    frame, ftimes = [], []
    last = None
    stats = dict(baud=baud, bytes=0, errors=0, frames=0, cr_frames=0, printable=0)
    seen = collections.Counter()

    def flush():
        nonlocal frame, ftimes
        if not frame:
            return
        bs = bytes(b for b, _ in frame)
        err = sum(1 for _, e in frame if e)
        t = ftimes[0] - t0
        dt = 0 if last_frame_t[0] is None else (ftimes[0] - last_frame_t[0]) * 1000
        last_frame_t[0] = ftimes[0]
        log.write(f"{t:10.4f}s +{dt:8.1f}ms len={len(bs):3d} {'ERR=%d ' % err if err else ''}"
                  f"{bs.hex(' ')}  |{asc(bs)}|\n")
        log.flush()
        stats["frames"] += 1
        if bs.endswith(b"\r"):
            stats["cr_frames"] += 1
        seen[bs] += 1
        frame, ftimes = [], []

    last_frame_t = [None]
    watch_stdin = sys.stdin.isatty()
    try:
        while True:
            now = time.monotonic()
            if seconds is not None and now - t0 >= seconds:
                break
            if stop and stop.is_set():
                break
            r, _, _ = select.select([fd] + ([sys.stdin] if watch_stdin else []), [], [], 0.05)
            if watch_stdin and sys.stdin in r:
                label = sys.stdin.readline().strip() or "mark"
                flush()
                t = time.monotonic() - t0
                log.write(f"{t:10.4f}s  ===== MARK: {label} =====\n"); log.flush()
                print(f"  [{t:7.2f}s] marked: {label}")
                r = [x for x in r if x is not sys.stdin]
            if fd in r:
                try:
                    data = os.read(fd, 4096)
                except BlockingIOError:
                    data = b""
                now = time.monotonic()
                for b, e in dec.feed(data):
                    if frame and last is not None and (now - last) * 1000 > gap_ms:
                        flush()
                    frame.append((b, e)); ftimes.append(now); last = now
                    stats["bytes"] += 1
                    stats["errors"] += e
                    stats["printable"] += 32 <= b < 127 or b == 13
                    if b == 0x0D:
                        flush()
            if not frame:
                pass
            elif last is not None and (now - last) * 1000 > gap_ms:
                flush()
    except KeyboardInterrupt:
        pass
    finally:
        flush()
        os.close(fd)
    stats["top"] = seen.most_common(5)
    stats["elapsed"] = time.monotonic() - t0
    return stats


def score(s):
    """0-100. The CH340 does not report framing errors, so score on content instead:
    printable/CR share, share of frames that end in CR, and repeated identical frames."""
    if not s["bytes"] or not s["frames"]:
        return 0.0
    printable = s["printable"] / s["bytes"]
    cr = s["cr_frames"] / s["frames"]
    rep = sum(c for _, c in s["top"] if c > 1) / s["frames"]
    return round(100 * (0.4 * printable + 0.3 * cr + 0.3 * rep), 1)


def report(s, out):
    p = lambda *a: print(*a, file=out)
    p(f"--- {s['baud']} baud: {s['bytes']} bytes, {s['errors']} framing errors, "
      f"{s['frames']} frames ({s['cr_frames']} end in CR), "
      f"{100 * s['printable'] // max(s['bytes'], 1)}% printable, score {score(s)}")
    p("      (framing errors are always 0 with a CH340: it cannot report them)")
    for bs, c in s["top"]:
        p(f"      x{c:<4d} {bs.hex(' ')}  |{asc(bs)}|")


def selftest():
    d = Decoder()
    assert d.feed(b"AB\xff\xffC") == [(0x41, False), (0x42, False), (0xFF, False), (0x43, False)]
    assert d.feed(b"\xff\x00\x00Z") == [(0x00, True), (0x5A, False)]
    assert d.feed(b"\xff") == [] and d.feed(b"\x00") == [] and d.feed(b"\x81") == [(0x81, True)]
    m, s = pty.openpty()
    path = os.ttyname(s)
    stop = threading.Event()
    def writer():
        time.sleep(0.3)
        for _ in range(4):
            os.write(m, b"\x80A\r\xff\xff\r")  # one FF data byte, V71-style
            time.sleep(0.1)
        time.sleep(0.3); stop.set()
    threading.Thread(target=writer, daemon=True).start()
    import io
    log = io.StringIO()
    st = capture(path, 57600, 5, log, stop=stop)
    print(log.getvalue(), end="")
    report(st, sys.stdout)
    assert st["bytes"] == 24 and st["cr_frames"] == 8, st
    print("selftest ok")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", default=BY_ID if os.path.exists(BY_ID) else "/dev/ttyUSB0")
    ap.add_argument("--baud", type=int, default=57600)
    ap.add_argument("--scan", action="store_true", help="try every common rate")
    ap.add_argument("--prompt", action="store_true", help="in scan mode, wait for Enter before each rate (power-cycle the body)")
    ap.add_argument("--seconds", type=float, default=None, help="listen time per rate (default: until Ctrl-C; scan default 10)")
    ap.add_argument("--gap-ms", type=float, default=20.0, help="idle gap that ends a frame")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if not os.path.exists(a.port):
        sys.exit(f"{a.port} not found; is the CH340 plugged in?")
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/panel-%Y%m%d-%H%M%S.log")
    rates = SCAN_RATES if a.scan else [a.baud]
    secs = a.seconds if a.seconds is not None else (10 if a.scan else None)
    results = []
    with open(name, "w") as log:
        log.write(f"# panel capture {datetime.datetime.now().isoformat()} port={a.port} LISTEN-ONLY\n")
        for r in rates:
            if r not in SPEEDS:
                sys.exit(f"unsupported rate {r}")
            if a.scan and a.prompt:
                input(f"\nReady for {r} baud. Power-cycle the body, then press Enter... ")
            log.write(f"# ---- {r} baud ----\n")
            print(f"listening at {r} baud" + (f" for {secs:g}s" if secs else " (Ctrl-C to stop)") + f" -> {name}")
            st = capture(a.port, r, secs, log, a.gap_ms)
            report(st, sys.stdout)
            results.append(st)
    if a.scan:
        print("\nranking (score = printable share, CR-terminated frames, repeats):")
        for s in sorted(results, key=score, reverse=True):
            print(f"  {s['baud']:>7}  score {score(s):6.1f}  bytes {s['bytes']:5d}  framing errors {s['errors']}")
    print(f"log: {name}")


if __name__ == "__main__":
    main()
