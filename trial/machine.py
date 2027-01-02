#!/usr/bin/env python3
"""The screen, the pointer and the keys of the trial's machine, over QEMU's own door (QMP)."""

import json
import socket
import sys
import time

WIDTH, HEIGHT = 1280, 800


class Machine:
    def __init__(self, door):
        self.line = socket.socket(socket.AF_UNIX)
        self.line.connect(door)
        self.read = self.line.makefile()
        json.loads(self.read.readline())
        self.do("qmp_capabilities")

    def do(self, command, **arguments):
        self.line.sendall(json.dumps({"execute": command, "arguments": arguments}).encode() + b"\n")
        while True:
            answer = json.loads(self.read.readline())
            if "error" in answer:
                raise SystemExit(f"{command}: {answer['error']}")
            if "return" in answer:
                return answer["return"]

    def shot(self, name):
        self.do("screendump", filename=name, format="png")

    def move(self, x, y):
        axes = [("x", x * 32767 // WIDTH), ("y", y * 32767 // HEIGHT)]
        self.do("input-send-event", events=[{"type": "abs", "data": {"axis": a, "value": v}} for a, v in axes])

    def click(self, x, y):
        self.move(x, y)
        time.sleep(0.3)
        for down in (True, False):
            self.do("input-send-event", events=[{"type": "btn", "data": {"down": down, "button": "left"}}])
            time.sleep(0.1)

    def keys(self, *names):
        self.do("send-key", keys=[{"type": "qcode", "data": name} for name in names])
        time.sleep(0.15)


machine = Machine(sys.argv[1])
word, rest = sys.argv[2], sys.argv[3:]
if word == "shot":
    machine.shot(rest[0])
elif word == "click":
    machine.click(int(rest[0]), int(rest[1]))
elif word == "keys":
    machine.keys(*rest)
elif word == "type":
    for letter in rest[0]:
        machine.keys(letter)
