#!/usr/bin/env python3
"""Name the panel-link state fields by changing one radio setting at a time over the COM port.

Needs BOTH links at once:
  * the panel jack on the 5 V CH340 adapter (this script wakes the radio and answers its heartbeat), and
  * the COM port on a true RS-232 adapter with a straight cable (documented commands, 9600 8N1).
For each trial it sets ONE feature with the documented `BUF` command (shift, reverse, tone, CTCSS, DCS,
step, mode) or `PC` (power), waits, records which panel-link fields changed, then puts the original
value back and checks it. This names the unexplained fields (see docs/PANEL-LINK-RESEARCH.md).

Safety: nothing here transmits and nothing writes a memory. It refuses to run unless the control band is in
VFO mode (channel 000). It changes only VFO settings and restores each one. Dry run by default.

  tools/field_map.py                 # print the plan, touch nothing
  tools/field_map.py --go            # run it (dummy load recommended, volume low)
  tools/field_map.py --selftest
"""
import argparse, contextlib, datetime, io, json, os, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

# Real radio, band in VFO mode (13 fields, seen 2026-12-21): b,freq,step,shift,rev,tone,ctcss,dcs,nn,dddd,cc,offset,mode
# Documented long form (15 fields): b,ccc,freq,step,shift,rev,tone,ctcss,dcs,nn,dddd,cc,offset,mode,lockout
IDX = {"freq": 1, "step": 2, "shift": 3, "reverse": 4, "tone": 5, "ctcss": 6, "dcs": 7, "mode": 12}
TRIALS = [  # (name, field, alternative value)
    ("shift +", "shift", "1"), ("shift -", "shift", "2"), ("reverse on", "reverse", "1"),
    ("tone on", "tone", "1"), ("ctcss on", "ctcss", "1"), ("dcs on", "dcs", "1"),
    ("step 25 kHz", "step", "6"), ("mode AM", "mode", "1"),
]


def parse_buf(line):
    if not line.startswith("BUF "):
        raise ValueError(f"not a BUF reply: {line!r}")
    f = line[4:].split(",")
    if len(f) != 13:
        raise ValueError(f"unexpected BUF reply (not the 13-field VFO form): {line!r}")
    return f


def make_buf(fields):
    return "BUF " + ",".join(fields)


def variant(fields, field, value):
    g = list(fields)
    g[IDX[field]] = value
    return g


def diff(before, after):
    return {k: (before.get(k), after.get(k)) for k in sorted(set(before) | set(after))
            if before.get(k) != after.get(k) and k not in (";", "\xff")}


class Rig:
    def __init__(self, panel_port, com_port, baud):
        import panel_head as ph, panel_capture as pc, com_probe as cp
        self.cp = cp
        self.head = ph.Head(panel_port)
        self.com = cp.open_com(com_port, baud, True)

    def pump(self, seconds):
        with contextlib.redirect_stdout(io.StringIO()):
            self.head.pump(seconds)

    def wake(self):
        h = self.head
        for _ in range(3):
            with contextlib.redirect_stdout(io.StringIO()):
                h.state.clear(); h.running = False; h.pump(11.0); h.running = True
                h.tx(b"\xff\r", "wake"); h.pump(0.15); h.tx(b"\x80\x31\r", "on"); h.pump(3.0)
            if "N" in h.state:
                return
        raise SystemExit("the radio did not wake over the panel link")

    def ask(self, cmd, wait=1.5):
        """Send one command; return the reply line that starts with the command word (unsolicited
        lines such as `PS 1` are ignored). Returns '' if none arrives."""
        import select
        word = cmd.split(" ")[0]
        os.write(self.com, cmd.encode() + b"\r")
        out, end = b"", time.monotonic() + wait
        while time.monotonic() < end:
            self.pump(0.05)
            r, _, _ = select.select([self.com], [], [], 0)
            if r:
                out += os.read(self.com, 256)
                for line in out.decode("latin1").split("\r")[:-1]:  # complete lines only
                    if line.strip().startswith(word) or line.strip() in ("?", "N"):
                        return line.strip()
        return ""

    def snapshot(self):
        return dict(self.head.state)


def run(a):
    rig = Rig(a.panel, a.com, a.baud)
    rig.wake()
    print("panel link awake")
    ident = rig.ask("ID")
    print("COM: ID ->", ident)
    if not ident.startswith("ID TM-D700"):
        raise SystemExit("no ID reply from the COM port: check cable, port, baud (see tools/com_probe.py)")
    band = a.band
    f0 = parse_buf(rig.ask(f"BUF {band}"))
    results = []
    for name, field, value in TRIALS:
        if f0[IDX[field]] == value:
            print(f"skip {name}: already {value}")
            continue
        before = rig.snapshot()
        rig.ask(make_buf(variant(f0, field, value)))
        rig.pump(1.8)
        after = rig.snapshot()
        d = diff(before, after)
        rig.ask(make_buf(f0))
        rig.pump(1.5)
        back = parse_buf(rig.ask(f"BUF {band}"))
        ok = back[IDX[field]] == f0[IDX[field]]
        print(f"{name:12} panel fields changed: {d or 'none'}   restored: {'yes' if ok else 'NO - check the radio'}")
        results.append({"trial": name, "changed": {k: list(v) for k, v in d.items()}, "restored": ok})
        if not ok:
            break
    pc0 = rig.ask(f"PC {band}")
    print("power now:", pc0)
    for n in ("0", "1", "2"):
        if pc0.endswith("," + n):
            continue
        before = rig.snapshot()
        rig.ask(f"PC {band},{n}")
        rig.pump(1.8)
        d = diff(before, rig.snapshot())
        print(f"power {n}: panel fields changed: {d or 'none'}")
        results.append({"trial": f"power {n}", "changed": {k: list(v) for k, v in d.items()}})
    if pc0.startswith("PC "):
        rig.ask(pc0)  # echoing the read back as a write restores the original level
    os.makedirs("captures", exist_ok=True)
    name = datetime.datetime.now().strftime("captures/fieldmap-%Y%m%d-%H%M%S.json")
    json.dump(results, open(name, "w"), indent=1)
    print("saved", name)
    rig.head.running = False


def selftest():
    line = "BUF 0,00145500000,3,0,0,1,0,0,09,0010,09,000600000,0"
    f = parse_buf(line)
    assert f[IDX["freq"]] == "00145500000" and make_buf(f) == line and f[IDX["tone"]] == "1"
    g = variant(f, "tone", "0")
    assert make_buf(g).split(",")[IDX["tone"]] == "0" and f[IDX["tone"]] == "1"
    assert diff({"4": "0", "P": "0"}, {"4": "8", "P": "0"}) == {"4": ("0", "8")}
    try:
        parse_buf("BUF 0,000,0")
    except ValueError:
        pass
    else:
        raise SystemExit("selftest failed: short BUF accepted")
    print("selftest ok")


def main():
    import panel_capture as pc
    cp_dir = "/dev/serial/by-id"
    prolific = next((os.path.join(cp_dir, n) for n in sorted(os.listdir(cp_dir)) if "Prolific" in n or "FTDI" in n), None) if os.path.isdir(cp_dir) else None
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--panel", default=pc.BY_ID)
    ap.add_argument("--com", default=prolific)
    ap.add_argument("--baud", type=int, default=9600)
    ap.add_argument("--band", default="0", choices=["0", "1"], help="band to experiment on (0 = A, 1 = B)")
    ap.add_argument("--go", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        return selftest()
    print("plan: for band", a.band, "- one at a time, set then restore:", ", ".join(t[0] for t in TRIALS), "and power 0/1/2")
    if not a.go:
        print("dry run only. Add --go to run (needs the panel adapter, the RS-232 COM link and a VFO-mode band).")
        return
    if not a.com:
        sys.exit("no RS-232 adapter found; pass --com")
    run(a)


if __name__ == "__main__":
    main()
