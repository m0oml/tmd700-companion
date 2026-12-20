#!/usr/bin/env python3
"""Interactive listen test for the TM-D700 panel link. TRANSMITS only when you press Enter.

Run it in your own terminal. Each option prints a header saying exactly what will be sent,
counts down, sends, then waits so you can listen for the speaker pop / relay / fan. It then
asks what you heard and logs your answer next to what the radio sent back.

Every option is: a throw-away wake frame (FF 0D), 0.15 s pause, then the command under test.
Radio on a dummy load, adapter on 5 V, PB unconnected.

  tools/panel_listen_test.py
"""
import datetime, os, select, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import panel_capture as pc

H = bytes.fromhex
WAKE = H("FF 0D")
def tx(b, listen=0.15): return ("tx", b, listen)
SETTLE = ("settle",)
# V71 head boot replies (stianeklund/tmv71): power-on key, knob/encoder positions
V71_BOOT = [H("80 41 0D"), H("BF FF FF FF 0D"), H("C2 30 38 0D"), H("C3 30 34 0D"), H("C0 30 30 0D"), H("C1 30 30 0D")]
OPTIONS = {
    "1": ("WAKE BYTE ONLY", "FF 0D", [tx(WAKE, 0.0)]),
    "2": ("COMMAND 80 31 0D  (the known power-on / initialise)", "FF 0D, then 80 31 0D", [tx(WAKE), tx(H("80 31 0D"), 0.0)]),
    "3": ("COMMAND 80 30 0D  (suspected power OFF)", "FF 0D, then 80 30 0D", [tx(WAKE), tx(H("80 30 0D"), 0.0)]),
    "4": ("PAIR 80 30 0D then 80 31 0D  (the first one that worked)", "80 30 0D, then 80 31 0D", [tx(H("80 30 0D")), tx(H("80 31 0D"), 0.0)]),
    "5": ("WAKE + ANSWER THE DUMP WITH V71-STYLE HEAD BOOT FRAMES (does it stay on?)",
          "FF 0D, 80 31 0D, wait for the dump, then 80 41 0D, BF FF FF FF 0D, C2 30 38 0D, C3 30 34 0D, C0 30 30 0D, C1 30 30 0D",
          [tx(WAKE), tx(H("80 31 0D"), 0.0), SETTLE] + [tx(f, 0.05) for f in V71_BOOT]),
    "6": ("WAKE + KEEP-ALIVES: send FF 0D once a second for 8 s after the dump (does it stay on?)",
          "FF 0D, 80 31 0D, wait for the dump, then FF 0D every 1 s",
          [tx(WAKE), tx(H("80 31 0D"), 0.0), SETTLE] + [tx(WAKE, 1.0) for _ in range(8)]),
}
LISTEN_S = 8


def rx(fd, dec, seconds):
    out, end = b"", time.monotonic() + seconds
    while time.monotonic() < end:
        r, _, _ = select.select([fd], [], [], 0.02)
        if r:
            out += bytes(b for b, _ in dec.feed(os.read(fd, 4096)))
    return out


def main():
    port = pc.BY_ID if os.path.exists(pc.BY_ID) else "/dev/ttyUSB0"
    fd = pc.open_port(port, 57600, os.O_RDWR)
    dec = pc.Decoder()
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/listen-%Y%m%d-%H%M%S.log")
    log = open(name, "w")
    rx(fd, dec, 0.6)
    print(__doc__.split("Run it")[0].strip(), "\n")
    try:
        while True:
            print("\nOptions:")
            for k, (title, _, _) in OPTIONS.items():
                print(f"  {k}) {title}")
            c = input("Pick an option (or q to quit): ").strip().lower()
            if c in ("q", ""):
                break
            if c not in OPTIONS:
                continue
            title, desc, frames = OPTIONS[c]
            print("\n" + "=" * 64 + f"\n  OPTION {c}: {title}\n  will send: {desc}\n" + "=" * 64)
            input("Quiet the room, then press Enter to start the countdown... ")
            for n in (3, 2, 1):
                print(f"  {n}...", flush=True); time.sleep(1)
            time.sleep(3.2)  # let the body go back to sleep so the first byte is a true wake-up
            print("  >>> SENDING NOW", flush=True)
            got = b""
            for st in frames:
                if st[0] == "tx":
                    os.write(fd, st[1])
                    got += rx(fd, dec, st[2])
                else:  # settle: read until the body has been quiet for 0.3 s (max 3 s)
                    t_end = time.monotonic() + 3.0
                    while time.monotonic() < t_end:
                        d = rx(fd, dec, 0.3)
                        got += d
                        if not d:
                            break
            got += rx(fd, dec, LISTEN_S)
            frames_rx = [x for x in got.split(b"\r") if x]
            dump = "  (full HELLO start-up dump)" if b"HELLO" in got else ""
            print(f"  radio replied: {len(got)} bytes, {len(frames_rx)} frames{dump}")
            if len(got) <= 6:
                print(f"  reply bytes: {got.hex(' ')}")
            heard = input("  What did you hear / see? (n = nothing, or type it): ").strip() or "n"
            log.write(f"option {c} [{title}] sent [{desc}] reply_bytes={len(got)} frames={len(frames_rx)}"
                      f"{' HELLO' if b'HELLO' in got else ''} reply_hex={got[:12].hex(' ')} heard={heard!r}\n")
            log.flush()
    finally:
        os.close(fd)
        log.close()
        print("log:", name)


if __name__ == "__main__":
    main()
