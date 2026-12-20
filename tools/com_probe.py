#!/usr/bin/env python3
"""First contact with the TM-D700 COM port (DB9 on the front), READ-ONLY.

Sends only these queries, nothing that changes the radio and nothing that transmits:
  ID, FQ, BUF 0, BUF 1, BC, DL, BY 0, BY 1
It cannot send anything else: the command list is fixed in this file.

Link: 9600 8N1 by default (menu 1-9-5 sets 9600/19200/38400/57600). Needs a TRUE RS-232
adapter and a STRAIGHT cable (pin 2-2, 3-3, 5-5, and 7-7, 8-8 for hardware flow control).
Never connect a 5 V TTL adapter (the CH340 used on the panel jack) to this port.

  tools/com_probe.py                    # try 9600, then 19200, 38400, 57600 until ID answers
  tools/com_probe.py --baud 9600 --no-rtscts
  tools/com_probe.py --selftest
"""
import argparse, datetime, fcntl, os, pty, select, struct, sys, termios, threading, time

READ_ONLY = ["ID", "FQ", "BUF 0", "BUF 1", "BC", "DL", "BY 0", "BY 1"]
BAUDS = {9600: termios.B9600, 19200: termios.B19200, 38400: termios.B38400, 57600: termios.B57600}
TIOCMBIS, TIOCMGET = 0x5416, 0x5415
RTS, DTR, CTS, DSR = 0x004, 0x002, 0x020, 0x100


def default_port():
    d = "/dev/serial/by-id"
    for n in sorted(os.listdir(d)) if os.path.isdir(d) else []:
        if "Prolific" in n or "FTDI" in n:
            return os.path.join(d, n)
    sys.exit("no Prolific/FTDI adapter found; pass --port. (The CH340 is the panel adapter: do not use it here.)")


def open_com(path, baud, rtscts):
    fd = os.open(path, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
    a = termios.tcgetattr(fd)
    a[0] = a[1] = a[3] = 0
    a[2] = termios.CS8 | termios.CREAD | termios.CLOCAL | (termios.CRTSCTS if rtscts else 0)
    a[4] = a[5] = BAUDS[baud]
    a[6][termios.VMIN] = a[6][termios.VTIME] = 0
    termios.tcsetattr(fd, termios.TCSANOW, a)
    if path.startswith("/dev/pts"):
        return fd
    fcntl.ioctl(fd, TIOCMBIS, struct.pack("I", RTS | DTR))
    return fd


def lines(fd, seconds):
    out, end = b"", time.monotonic() + seconds
    while time.monotonic() < end:
        r, _, _ = select.select([fd], [], [], 0.05)
        if r:
            out += os.read(fd, 256)
            if out.endswith(b"\r"):
                break
    return out


def ask(fd, cmd, wait=1.0):
    assert cmd in READ_ONLY, "refusing to send " + cmd
    termios.tcflush(fd, termios.TCIFLUSH)
    os.write(fd, cmd.encode() + b"\r")
    return lines(fd, wait)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--port")
    ap.add_argument("--baud", type=int, choices=list(BAUDS))
    ap.add_argument("--no-rtscts", action="store_true", help="do not use hardware flow control")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    port = a.port or default_port()
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/com-%Y%m%d-%H%M%S.log")
    log = open(name, "w")
    rtscts = not a.no_rtscts
    print(f"port {port}, hardware flow control {'on' if rtscts else 'off'}")
    for baud in ([a.baud] if a.baud else list(BAUDS)):
        fd = open_com(port, baud, rtscts)
        st = struct.unpack("I", fcntl.ioctl(fd, TIOCMGET, b"\0\0\0\0"))[0]
        time.sleep(0.2)
        got = ask(fd, "ID", 1.5) or ask(fd, "ID", 1.5)
        msg = f"{baud}: ID -> {got!r}   (radio->PC CTS={bool(st & CTS)} DSR={bool(st & DSR)})"
        print(msg); log.write(msg + "\n")
        if got:
            for cmd in READ_ONLY[1:]:
                r = ask(fd, cmd)
                print(f"  {cmd:6} -> {r!r}"); log.write(f"  {cmd} -> {r!r}\n")
            os.close(fd)
            break
        os.close(fd)
    else:
        print("no answer at any speed. Check: COM port (front DB9), straight cable, true RS-232 adapter, radio on.")
    print("log:", name)


def selftest():
    m, s = pty.openpty()
    stop = threading.Event()
    def radio():
        buf = b""
        while not stop.is_set():
            r, _, _ = select.select([m], [], [], 0.1)
            if r:
                buf += os.read(m, 64)
                while b"\r" in buf:
                    c, _, buf = buf.partition(b"\r")
                    os.write(m, (b"ID TM-D700\r" if c == b"ID" else c + b"\r"))
    threading.Thread(target=radio, daemon=True).start()
    fd = open_com(os.ttyname(s), 9600, False)
    assert ask(fd, "ID") == b"ID TM-D700\r"
    try:
        ask(fd, "TX 0")
    except AssertionError:
        pass
    else:
        raise SystemExit("selftest failed: sent a command that is not read-only")
    stop.set(); print("selftest ok")


if __name__ == "__main__":
    main()
