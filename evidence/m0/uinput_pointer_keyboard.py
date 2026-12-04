#!/usr/bin/env python3
"""Small dependency-free Linux uinput driver for real Rune window input checks.

Requires write access to /dev/uinput. Commands: move DX DY, click [left|right],
drag DX DY [steps], scroll DX DY, key KEY_NAME, text TEXT. Coordinates are relative
to the current desktop pointer position. Run only in a disposable test session.
"""
import fcntl
import struct
import sys
import time

DEV = "/dev/uinput"
EV_SYN, EV_KEY, EV_REL = 0, 1, 2
SYN_REPORT, REL_X, REL_Y, REL_WHEEL, REL_HWHEEL = 0, 0, 1, 8, 6
REL_HWHEEL_HI_RES, REL_WHEEL_HI_RES = 12, 11
BTN_LEFT, BTN_RIGHT = 272, 273
UI_SET_EVBIT, UI_SET_KEYBIT, UI_SET_RELBIT = 0x40045564, 0x40045565, 0x40045566
UI_DEV_SETUP, UI_DEV_CREATE, UI_DEV_DESTROY = 0x405C5503, 0x5501, 0x5502

KEYS = {"ENTER": 28, "SPACE": 57, "TAB": 15, "BACKSPACE": 14, "LEFTCTRL": 29,
        "RIGHTCTRL": 97, "LEFTSHIFT": 42, "RIGHTSHIFT": 54, "LEFTALT": 56,
        "ESC": 1, "UP": 103, "DOWN": 108, "LEFT": 105, "RIGHT": 106}
KEYS.update(dict(zip("ABCDEFGHIJKLMNOPQRSTUVWXYZ", [30, 48, 46, 32, 18, 33, 34, 35, 23, 36, 37, 38, 50, 49, 24, 25, 16, 19, 31, 20, 22, 47, 17, 45, 21, 44])))
KEYS.update({str(i): (11 if i == 0 else i + 1) for i in range(10)})

def event(fd, typ, code, value):
    os_event = struct.pack("@llHHi", 0, 0, typ, code, value)
    import os
    fd.write(os_event)

def sync(fd): event(fd, EV_SYN, SYN_REPORT, 0)

fd = open(DEV, "wb", buffering=0)
for value in (EV_KEY, EV_REL): fcntl.ioctl(fd, UI_SET_EVBIT, value)
for value in (BTN_LEFT, BTN_RIGHT, *KEYS.values()): fcntl.ioctl(fd, UI_SET_KEYBIT, value)
for value in (REL_X, REL_Y, REL_WHEEL, REL_HWHEEL, REL_WHEEL_HI_RES, REL_HWHEEL_HI_RES): fcntl.ioctl(fd, UI_SET_RELBIT, value)
name = b"Vyom checkpoint input".ljust(80, b"\0")
fcntl.ioctl(fd, UI_DEV_SETUP, struct.pack("@HHHH80sI", 0x03, 0x1234, 0x5678, 1, name, 0))
fcntl.ioctl(fd, UI_DEV_CREATE)
time.sleep(0.4)

try:
    args = sys.argv[1:]
    command = args.pop(0)
    if command == "move":
        event(fd, EV_REL, REL_X, int(args[0])); event(fd, EV_REL, REL_Y, int(args[1])); sync(fd)
    elif command == "click":
        code = BTN_RIGHT if args and args[0] == "right" else BTN_LEFT
        event(fd, EV_KEY, code, 1); sync(fd); time.sleep(.08); event(fd, EV_KEY, code, 0); sync(fd)
    elif command == "drag":
        dx, dy, steps = int(args[0]), int(args[1]), int(args[2]) if len(args) > 2 else 10
        event(fd, EV_KEY, BTN_LEFT, 1); sync(fd)
        for _ in range(steps):
            event(fd, EV_REL, REL_X, round(dx / steps)); event(fd, EV_REL, REL_Y, round(dy / steps)); sync(fd); time.sleep(.03)
        event(fd, EV_KEY, BTN_LEFT, 0); sync(fd)
    elif command == "scroll":
        event(fd, EV_REL, REL_HWHEEL, int(args[0])); event(fd, EV_REL, REL_WHEEL, int(args[1])); sync(fd)
    elif command == "scroll-hi-res":
        if int(args[0]): event(fd, EV_REL, REL_HWHEEL_HI_RES, int(args[0]))
        if int(args[1]): event(fd, EV_REL, REL_WHEEL_HI_RES, int(args[1]))
        sync(fd)
    elif command == "chord":
        codes = [KEYS[name.upper()] for name in args]
        for code in codes: event(fd, EV_KEY, code, 1)
        sync(fd); time.sleep(.04)
        for code in reversed(codes): event(fd, EV_KEY, code, 0)
        sync(fd)
    elif command in ("key", "text"):
        value = args[0] if command == "key" else " ".join(args)
        if command == "key":
            code = KEYS[value.upper()]
            event(fd, EV_KEY, code, 1); sync(fd); time.sleep(.04); event(fd, EV_KEY, code, 0); sync(fd)
        else:
            for char in value:
                code = KEYS.get(char.upper())
                if code is None: raise ValueError(f"unsupported fixture key {char!r}")
                shift = char.isupper()
                if shift: event(fd, EV_KEY, KEYS["LEFTSHIFT"], 1)
                event(fd, EV_KEY, code, 1); sync(fd); event(fd, EV_KEY, code, 0)
                if shift: event(fd, EV_KEY, KEYS["LEFTSHIFT"], 0)
                sync(fd); time.sleep(.015)
finally:
    fcntl.ioctl(fd, UI_DEV_DESTROY)
    fd.close()
