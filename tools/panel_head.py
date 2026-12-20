#!/usr/bin/env python3
"""Head emulator for the TM-D700 panel jack (J602): wakes the body, keeps it awake, shows its state.

What it does (all learned in docs/PANEL-LINK-RESEARCH.md):
  1. wake byte FF 0D, 0.15 s pause, then 80 31 0D  -> the body sends its start-up dump
  2. answers every body ping (FF 0D) with FF 0D, so the body stays awake
  3. decodes the frames it knows (frequencies, power-on message ...) and prints changes
  4. on exit it simply stops answering, which lets the radio drop back to standby

Wiring: adapter on 5 V, GND -> contact 3, adapter RX <- contact 4 (body TXD), adapter TX -> contact 5
(body RXD), PB (contact 2) unconnected. Radio on a dummy load.

  tools/panel_head.py --seconds 30            # wake, stay awake 30 s, print state
  tools/panel_head.py --repl --dummy-load     # interactive: type hex frames to send while awake
  tools/panel_head.py --selftest

REPL commands: hex bytes (e.g. 81 0D; a missing trailing 0D is added), 'state', 'raw on|off', 'q'.
Unknown frames can do anything a head can do, including keying the transmitter: --dummy-load is
required for the REPL and is your statement that a dummy load is fitted.
"""
import argparse, datetime, os, pty, select, sys, threading, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import panel_capture as pc

PING = b"\xff\r"
FIELDS = {  # first character of a body frame -> what we think it is (from the dump; incomplete)
    "d": "power-on message", "N": "band A frequency (MHz)", "O": "band B frequency (MHz)",
    "R": "band A text (8 chars)", "S": "band B text (8 chars)",
}


class Head:
    def __init__(self, port, baud=57600, log=None, show_raw=False):
        self.fd = pc.open_port(port, baud, os.O_RDWR)
        self.dec, self.buf, self.log, self.show_raw = pc.Decoder(), b"", log, show_raw
        self.t0 = time.monotonic()
        self.state, self.pings, self.running = {}, 0, True
        self.lock = threading.Lock()

    def _log(self, text):
        line = f"{time.monotonic() - self.t0:8.3f}s {text}"
        if self.log:
            self.log.write(line + "\n"); self.log.flush()
        return line

    def tx(self, data, label=""):
        self._log(f"TX {data.hex(' ')} {label}")
        os.write(self.fd, data)

    def pump(self, seconds):
        """Read for `seconds`, answer pings, record frames; returns the frames seen."""
        seen, end = [], time.monotonic() + seconds
        while time.monotonic() < end:
            r, _, _ = select.select([self.fd], [], [], 0.01)
            if not r:
                continue
            self.buf += bytes(b for b, _ in self.dec.feed(os.read(self.fd, 4096)))
            while b"\r" in self.buf:
                f, _, self.buf = self.buf.partition(b"\r")
                seen.append(f)
                self._log(f"RX {f.hex(' '):30s} |{pc.asc(f)}|")
                if f == b"\xff" and self.running:
                    self.pings += 1
                    self.tx(PING, "ping answer")
                else:
                    self.record(f)
        return seen

    def record(self, f):
        if not f:
            return
        key = chr(f[0]) if f[0] < 128 else f"0x{f[0]:02X}"
        val = f[1:].decode("latin1")
        old = self.state.get(key)
        self.state[key] = val
        if old != val:
            note = FIELDS.get(key, "")
            if self.show_raw or key in FIELDS or old is not None:
                print(f"  [{key}] {val!r:16} {note}" + (f"   (was {old!r})" if old is not None else ""), flush=True)

    def wake(self):
        self.pump(0.6)
        time.sleep(3.2)  # let the body sleep so the first byte is a clean wake-up
        self.tx(b"\xff\r", "wake"); self.pump(0.15)
        self.tx(b"\x80\x31\r", "power-on / initialise"); return self.pump(1.5)

    def close(self):
        os.close(self.fd)


def selftest():
    m, s = pty.openpty()
    stop = threading.Event()
    def radio():
        buf = b""
        dump = [b"01", b"dHELLO !!", b"N0145.500  ", b"O0433.500  "]
        while not stop.is_set():
            r, _, _ = select.select([m], [], [], 0.1)
            if r:
                buf += os.read(m, 64)
                while b"\r" in buf:
                    f, _, buf = buf.partition(b"\r")
                    if f == b"\x80\x31":
                        os.write(m, b"".join(x + b"\r" for x in dump))
                        threading.Timer(0.2, lambda: os.write(m, b"\xff\r")).start()
    threading.Thread(target=radio, daemon=True).start()
    h = Head(os.ttyname(s), show_raw=True)
    h.pump = h.pump  # real pump
    orig_sleep = time.sleep; time.sleep = lambda x: None
    try:
        h.wake()
    finally:
        time.sleep = orig_sleep
    h.pump(0.5)
    assert h.state["N"] == "0145.500  " and h.pings == 1, (h.state, h.pings)
    stop.set(); h.close(); print("selftest ok")


def repl(h):
    print("Type hex frames to send (e.g. '81'), 'state', 'raw on|off', 'q'. Heartbeat answered between commands.")
    import threading as th
    stop = th.Event()
    def heartbeat():
        while not stop.is_set():
            with h.lock:
                h.pump(0.05)
    t = th.Thread(target=heartbeat, daemon=True); t.start()
    try:
        while True:
            try:
                line = input("head> ").strip().lower()
            except EOFError:
                break
            if line in ("q", "quit", "exit"):
                break
            if line == "state":
                for k, v in sorted(h.state.items()):
                    print(f"  {k}: {v!r}  {FIELDS.get(k, '')}")
            elif line.startswith("raw"):
                h.show_raw = line.endswith("on"); print("raw", "on" if h.show_raw else "off")
            elif line:
                try:
                    data = bytes.fromhex(line)
                except ValueError:
                    print("  not hex"); continue
                if not data.endswith(b"\r"):
                    data += b"\r"
                with h.lock:
                    h.tx(data, "repl")
    finally:
        stop.set(); t.join(1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port", default=pc.BY_ID if os.path.exists(pc.BY_ID) else "/dev/ttyUSB0")
    ap.add_argument("--seconds", type=float, default=30)
    ap.add_argument("--repl", action="store_true")
    ap.add_argument("--dummy-load", action="store_true", help="required for --repl: a dummy load is fitted")
    ap.add_argument("--raw", action="store_true", help="print every frame that changes, not just known ones")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    if a.repl and not a.dummy_load:
        sys.exit("--repl can key the transmitter. Fit a dummy load and pass --dummy-load.")
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/head-%Y%m%d-%H%M%S.log")
    with open(name, "w") as log:
        h = Head(a.port, log=log, show_raw=a.raw)
        try:
            print("waking the body...", flush=True)
            h.wake()
            print(f"awake: {len(h.state)} state fields. Answering pings.", flush=True)
            if a.repl:
                repl(h)
            else:
                h.pump(a.seconds)
        except KeyboardInterrupt:
            pass
        finally:
            print(f"\nstopping heartbeat. pings answered: {h.pings}. log: {name}")
            h.running = False; h.close()


if __name__ == "__main__":
    main()
