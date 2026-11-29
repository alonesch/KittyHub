"""Teste de bancada Windows para brilho e remapeamento do F75 pelo dongle."""

import argparse
import ctypes
import json
import os
from pathlib import Path
from ctypes import wintypes
import sys
import time

BASELINE = tuple(map(bytes.fromhex, """
13 44 01 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 58
13 04 0a 00 0e 00 03 03 01 00 00 04 04 07 00 01 20 01 00 67
13 04 0a 01 0e 01 00 00 00 01 00 02 01 00 ff 0a 00 01 00 3f
13 04 0a 02 0e 01 00 03 01 00 00 00 00 00 00 00 00 00 00 36
13 04 0a 03 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 32
13 04 0a 04 0e ff ff 09 40 09 47 09 47 09 47 09 47 09 47 0a
13 04 0a 05 0e 09 47 09 47 09 47 09 47 09 47 09 47 09 47 64
13 04 0a 06 0e 09 47 09 47 09 47 09 37 09 37 09 37 09 37 25
13 04 0a 07 0e 07 47 07 47 07 44 07 44 07 44 07 44 07 44 49
13 04 0a 08 0e 07 44 07 44 04 09 04 04 04 04 04 04 04 04 fa
13 04 0a 09 02 5a a5 00 00 00 00 00 00 00 00 00 00 00 00 2b
13 09 25 00 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4f
13 09 25 01 0e 00 00 00 00 00 00 00 ff 00 00 00 ff 00 00 4e
13 09 25 02 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 47
13 09 25 03 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 4c
13 09 25 04 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 4b
13 09 25 05 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 4a
13 09 25 06 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 4f
13 09 25 07 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 4e
13 09 25 08 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 4d
13 09 25 09 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 52
13 09 25 0a 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 51
13 09 25 0b 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 50
13 09 25 0c 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 55
13 09 25 0d 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 54
13 09 25 0e 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 53
13 09 25 0f 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 58
13 09 25 10 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 57
13 09 25 11 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 56
13 09 25 12 0e ff 00 00 00 ff 00 00 00 ff ff ff 00 ff 00 5b
13 09 25 13 0e ff 00 ff ff ff ff ff ff 00 00 00 ff 00 00 5a
13 09 25 14 0e 00 ff ff ff 00 ff 00 ff 00 ff ff ff ff ff 59
13 09 25 15 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 64
13 09 25 16 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 65
13 09 25 17 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 66
13 09 25 18 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 67
13 09 25 19 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 68
13 09 25 1a 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 69
13 09 25 1b 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6a
13 09 25 1c 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6b
13 09 25 1d 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6c
13 09 25 1e 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6d
13 09 25 1f 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6e
13 09 25 20 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6f
13 09 25 21 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 70
13 09 25 22 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 71
13 09 25 23 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 72
13 09 25 24 08 00 00 5a a5 00 00 00 00 00 00 00 00 00 00 6c
""".strip().splitlines()))


# Default layer captured from the official AULA app.
DEFAULT_KEYMAP = tuple(map(bytes.fromhex, """
13 01 25 00 0e 00 00 00 29 00 00 00 35 00 00 00 2b 00 00 d0
13 01 25 01 0e 00 39 00 02 00 00 00 01 00 00 00 00 00 00 84
13 01 25 02 0e 00 00 00 1e 00 00 00 14 00 00 00 04 00 00 7f
13 01 25 03 0e 00 1d 00 08 00 00 00 00 00 3a 00 00 00 1f c8
13 01 25 04 0e 00 00 00 1a 00 00 00 16 00 00 00 1b 00 04 9a
13 01 25 05 0e 00 00 00 00 00 3b 00 00 00 20 00 00 00 08 af
13 01 25 06 0e 00 00 00 07 00 00 00 06 00 00 00 00 00 00 5a
13 01 25 07 0e 00 3c 00 00 00 21 00 00 00 15 00 00 00 09 c9
13 01 25 08 0e 00 00 00 19 00 00 00 00 00 00 00 3d 00 00 a5
13 01 25 09 0e 00 22 00 00 00 17 00 00 00 0a 00 00 00 05 98
13 01 25 0a 0e 00 00 00 2c 00 00 00 3e 00 00 00 23 00 00 de
13 01 25 0b 0e 00 1c 00 00 00 0b 00 00 00 11 00 00 00 00 8a
13 01 25 0c 0e 00 00 00 3f 00 00 00 24 00 00 00 18 00 00 ce
13 01 25 0d 0e 00 0d 00 00 00 10 00 00 00 00 00 00 00 40 b1
13 01 25 0e 0e 00 00 00 25 00 00 00 0c 00 00 00 0e 00 00 94
13 01 25 0f 0e 00 36 0d 00 00 00 00 00 00 41 00 00 00 26 00
13 01 25 10 0e 00 00 00 12 00 00 00 0f 00 00 00 37 00 10 bf
13 01 25 11 0e 00 00 00 00 00 42 00 00 00 27 00 00 00 13 d4
13 01 25 12 0e 00 00 00 33 00 00 00 38 00 00 00 00 00 00 c4
13 01 25 13 0e 00 43 00 00 00 2d 00 00 00 2f 00 00 00 34 2d
13 01 25 14 0e 00 20 00 00 00 00 00 00 00 00 00 44 00 00 bf
13 01 25 15 0e 00 2e 00 00 00 30 00 00 00 00 00 00 00 00 ba
13 01 25 16 0e 00 00 00 50 00 00 00 45 00 00 00 2a 00 00 1c
13 01 25 17 0e 00 31 00 00 00 28 00 00 00 52 00 00 00 51 5a
13 01 25 18 0e 07 00 00 1d 00 00 00 4c 00 00 00 4b 00 00 1a
13 01 25 19 0e 00 4e 00 00 00 4d 00 00 00 4f 00 00 00 00 4a
13 01 25 1a 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 61
13 01 25 1b 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 62
13 01 25 1c 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 63
13 01 25 1d 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 64
13 01 25 1e 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 65
13 01 25 1f 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 66
13 01 25 20 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 67
13 01 25 21 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 68
13 01 25 22 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 69
13 01 25 23 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6a
13 01 25 24 08 00 00 00 00 00 00 5a a5 00 00 00 00 00 00 64
""".strip().splitlines()))


FN1_KEYMAP = tuple(map(bytes.fromhex, """
13 01 25 00 1e 07 00 00 04 07 00 00 08 08 02 00 00 00 00 7b
13 01 25 01 1e 00 00 08 00 00 01 00 00 00 00 00 00 00 00 61
13 01 25 02 1e 07 00 00 05 07 00 00 19 00 00 00 00 00 00 85
13 01 25 03 1e 00 00 07 00 00 01 02 00 02 23 07 00 00 06 96
13 01 25 04 1e 07 00 00 18 00 00 00 00 00 00 00 00 00 00 7a
13 01 25 05 1e 00 00 02 00 01 8a 07 00 00 07 07 00 00 1a 18
13 01 25 06 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 04 61
13 01 25 07 1e 00 2b 00 00 00 00 00 00 00 00 00 00 00 00 89
13 01 25 08 1e 00 00 00 00 00 00 00 00 00 08 00 08 00 00 6f
13 01 25 09 1e 00 00 00 00 00 00 07 00 00 0a 07 00 00 11 89
13 01 25 0a 1e 00 00 00 00 08 03 02 00 00 00 00 00 00 00 6e
13 01 25 0b 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 62
13 01 25 0c 1e 08 03 01 00 00 00 00 00 00 00 00 46 00 00 b5
13 01 25 0d 1e 00 00 00 00 00 00 00 00 00 00 02 00 00 b6 1c
13 01 25 0e 1e 00 00 00 00 00 00 00 47 00 00 00 00 00 00 ac
13 01 25 0f 1e 00 00 00 00 00 00 02 00 00 cd 00 00 00 00 35
13 01 25 10 1e 00 00 00 48 00 00 00 00 00 00 00 00 00 00 af
13 01 25 11 1e 00 00 02 00 00 b5 00 00 00 00 00 00 00 00 1f
13 01 25 12 1e 00 00 00 00 00 00 00 00 00 00 00 00 02 00 6b
13 01 25 13 1e 00 e2 00 00 00 00 00 00 00 00 00 00 00 00 4c
13 01 25 14 1e 00 00 00 00 00 00 00 00 02 00 00 ea 00 00 57
13 01 25 15 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 6c
13 01 25 16 1e 08 04 02 00 02 00 00 e9 00 00 00 00 08 00 6e
13 01 25 17 1e 00 00 00 00 00 00 08 03 01 00 08 03 02 00 87
13 01 25 18 1e 00 00 00 00 00 00 00 49 00 00 00 00 00 00 b8
13 01 25 19 1e 00 00 00 00 00 4a 08 04 01 00 00 00 00 00 c7
13 01 25 1a 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 71
13 01 25 1b 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 72
13 01 25 1c 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 73
13 01 25 1d 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 74
13 01 25 1e 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 75
13 01 25 1f 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 76
13 01 25 20 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 77
13 01 25 21 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 78
13 01 25 22 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 79
13 01 25 23 1e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 7a
13 01 25 24 18 00 00 00 00 00 00 5a a5 00 00 00 00 00 00 74
""".strip().splitlines()))

CUSTOM_LIGHTS = tuple(map(bytes.fromhex, """
13 02 1c 00 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 3f
13 02 1c 01 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 40
13 02 1c 02 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 41
13 02 1c 03 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 42
13 02 1c 04 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 43
13 02 1c 05 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 44
13 02 1c 06 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 45
13 02 1c 07 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 46
13 02 1c 08 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 47
13 02 1c 09 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 48
13 02 1c 0a 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 49
13 02 1c 0b 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4a
13 02 1c 0c 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4b
13 02 1c 0d 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4c
13 02 1c 0e 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4d
13 02 1c 0f 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4e
13 02 1c 10 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 4f
13 02 1c 11 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 50
13 02 1c 12 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 51
13 02 1c 13 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 52
13 02 1c 14 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 53
13 02 1c 15 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 54
13 02 1c 16 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 55
13 02 1c 17 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 56
13 02 1c 18 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 57
13 02 1c 19 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 58
13 02 1c 1a 0e 00 00 00 00 00 00 00 00 00 00 00 00 00 00 59
13 02 1c 1b 06 00 00 00 00 00 00 00 00 00 00 00 00 00 00 52
""".strip().splitlines()))

EFFECTS = {"fixed": 0x01, "neon": 0x0B, "custom": 0x15}
KEY_LAYERS = {"f9": 0x00, "fn1_f9": 0x10, "fn2_f9": 0x20, "tap_f9": 0x30}
KEY_ACTIONS = {
    "F8": bytes.fromhex("00 00 00 41"),
    "F9": bytes.fromhex("00 00 00 42"),
    "PLAY": bytes.fromhex("02 00 00 CD"),
    "CLICK": bytes.fromhex("01 01 01 00"),
    "DESKTOP": bytes.fromhex("00 08 07 00"),
    "COPY": bytes.fromhex("00 01 00 06"),
}


FIELDS = {
    "brightness": (3, 9),
    "sleep": (0, 1, 4, 5),
    "debounce": (1, 2),
    "tap": (0, 125, 126, 127),
    "effect": tuple(EFFECTS),
    "neon_speed": (1, 4),
    "f10_red": (0, 255),
    **dict.fromkeys(KEY_LAYERS, ("original", *KEY_ACTIONS)),
}
DEFAULT_STATE = {
    "brightness": 3, "sleep": 5, "debounce": 2, "tap": 0,
    "effect": "fixed", "neon_speed": 4, "color": "FF0000",
    "f9": "F9", "fn1_f9": "original", "fn2_f9": "original", "tap_f9": "original",
    "f9_rgb": "000000", "f10_red": 0,
}


def parse_color(value):
    value = value.removeprefix("#").upper()
    if len(value) != 6 or any(char not in "0123456789ABCDEF" for char in value):
        raise ValueError("Use seis dígitos RGB em hexadecimal, como FF0000.")
    return value


def settings_reports(state, *, include_palette):
    custom = state["effect"] == "custom"
    reports = list(BASELINE[:11] if custom or not include_palette else BASELINE)
    if custom and include_palette:
        reports.extend(CUSTOM_LIGHTS)
    updates = [
        (1, {8: state["debounce"] - 1, 14: int(custom), 15: EFFECTS[state["effect"]]}),
        (2, {13: state["tap"], 15: state["sleep"] * 2}),
        (5, {7: state["brightness"]}),
        (6, {14: (BASELINE[6][14] & 0x0F) | (state["neon_speed"] << 4)}),
    ]
    if include_palette and custom:
        for index, channel in zip((0x04, 0x0D, 0x16), bytes.fromhex(state["f9_rgb"])):
            values = {9: channel}
            if index == 0x04:
                values[15] = state["f10_red"]
            updates.append((11 + index, values))
    elif include_palette:
        updates.append((12, dict(enumerate(bytes.fromhex(state["color"]), start=12))))
    for index, fields in updates:
        report = bytearray(reports[index])
        for position, value in fields.items():
            report[position] = value
        report[19] = sum(report[:19]) & 0xFF
        reports[index] = bytes(report)
    return reports


def load_state(path):
    try:
        state = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError as error:
        raise OSError("Sem configuração de referência. Rode --init-state para aplicar a base do teste.") from error
    legacy = ("brightness", "sleep", "debounce", "tap", "f9")
    if not isinstance(state, dict) or any(name not in state for name in legacy):
        raise OSError("Configuração local inválida. Rode --init-state para reaplicar a base.")
    state = {**DEFAULT_STATE, **state}
    state["color"] = parse_color(state["color"])
    state["f9_rgb"] = parse_color(state["f9_rgb"])
    if any(state.get(name) not in values for name, values in FIELDS.items()):
        raise OSError("Configuração local inválida. Rode --init-state para reaplicar a base.")
    return state


def save_state(path, state):
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def keymap_for(key, layer="f9"):
    marker = KEY_LAYERS[layer]
    if marker in (0x00, 0x10):
        reports = list(DEFAULT_KEYMAP if marker == 0 else FN1_KEYMAP)
    else:
        reports = []
        for template in DEFAULT_KEYMAP:
            report = bytearray(template)
            report[4] |= marker
            if template[3] != 0x24:
                report[5:19] = bytes(14)
            report[19] = sum(report[:19]) & 0xFF
            reports.append(bytes(report))

    if key != "original":
        report = bytearray(reports[0x11])
        report[7:11] = KEY_ACTIONS[key]
        report[19] = sum(report[:19]) & 0xFF
        reports[0x11] = bytes(report)
    return reports


def probe_report(command):
    payload = bytes((0x13, int(command, 16), 0x01)) + bytes(16)
    return payload + bytes((sum(payload) & 0xFF,))


class WakeTimeout(OSError):
    pass


def wait_for_wake(reader, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        report = bytes(reader.read(256, 250))[:20]
        if (len(report) == 20
                and report[:7] == bytes.fromhex("13 0A 01 00 04 02 01")
                and sum(report[:19]) & 0xFF == report[19]):
            return
    raise WakeTimeout("O F75 não sinalizou despertar em 30 segundos. Nenhum ajuste foi enviado.")


def report_delay(report, index):
    # RGB/global writes have an opening report. The keymap starts at chunk zero.
    if index == 1 or report[:2] == b"\x13\x44" or report[:4] == b"\x13\x01\x25\x00":
        return 0.150
    return 0.025


def apply(reports, *, wait_wake=False):
    import hid

    paths = [
        item["path"] for item in hid.enumerate(0x3554, 0xFA09)
        if item["interface_number"] == 1 or b"&mi_01" in item["path"].lower()
    ]
    if not paths:
        raise OSError("Nenhuma coleção MI_01 do dongle 3554:FA09 encontrada.")

    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    hid_dll = ctypes.WinDLL("hid", use_last_error=True)
    kernel.CreateFileW.argtypes = [
        wintypes.LPCWSTR, wintypes.DWORD, wintypes.DWORD, ctypes.c_void_p,
        wintypes.DWORD, wintypes.DWORD, wintypes.HANDLE,
    ]
    kernel.CreateFileW.restype = wintypes.HANDLE
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    kernel.CloseHandle.restype = wintypes.BOOL
    hid_dll.HidD_SetOutputReport.argtypes = [wintypes.HANDLE, ctypes.c_void_p, wintypes.ULONG]
    hid_dll.HidD_SetOutputReport.restype = ctypes.c_ubyte

    hid_dll.HidD_GetPreparsedData.argtypes = [wintypes.HANDLE, ctypes.POINTER(ctypes.c_void_p)]
    hid_dll.HidD_GetPreparsedData.restype = ctypes.c_ubyte
    hid_dll.HidD_FreePreparsedData.argtypes = [ctypes.c_void_p]
    hid_dll.HidD_FreePreparsedData.restype = ctypes.c_ubyte
    hid_dll.HidP_GetCaps.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
    hid_dll.HidP_GetCaps.restype = ctypes.c_int32
    hid_dll.HidP_InitializeReportForID.argtypes = [
        ctypes.c_int, ctypes.c_ubyte, ctypes.c_void_p, ctypes.c_void_p, wintypes.ULONG,
    ]
    hid_dll.HidP_InitializeReportForID.restype = ctypes.c_int32

    invalid_handle = ctypes.c_void_p(-1).value
    success = 0x00110000
    matches = []
    for path in paths:
        handle = kernel.CreateFileW(path.decode(), 0, 3, None, 3, 0, None)
        if handle == invalid_handle:
            continue
        try:
            preparsed = ctypes.c_void_p()
            if not hid_dll.HidD_GetPreparsedData(handle, ctypes.byref(preparsed)):
                continue
            try:
                # HIDP_CAPS has 32 USHORT fields including its reserved array.
                caps = (ctypes.c_uint16 * 32)()
                if hid_dll.HidP_GetCaps(preparsed, caps) != success:
                    continue
                output_length = caps[3]
                if output_length < len(BASELINE[0]):
                    continue
                buffer = ctypes.create_string_buffer(output_length)
                # This initializes a local buffer without sending a report.
                if hid_dll.HidP_InitializeReportForID(1, 0x13, preparsed, buffer, output_length) == success:
                    matches.append((path, output_length))
            finally:
                hid_dll.HidD_FreePreparsedData(preparsed)
        finally:
            kernel.CloseHandle(handle)

    if len(matches) != 1:
        raise OSError(f"Encontrei {len(matches)} coleções MI_01 com relatório de saída 0x13.")
    path, output_length = matches[0]
    print(f"Coleção de configuração: {path.decode()}")
    access = 0xC0000000 if reports else 0
    handle = kernel.CreateFileW(path.decode(), access, 3, None, 3, 0, None)
    if handle == invalid_handle:
        raise ctypes.WinError(ctypes.get_last_error())
    try:
        if wait_wake:
            reader = hid.device()
            try:
                reader.open_path(path)
                message = ("Configuração pendente. Pressione Shift no F75 para aplicar." if reports
                           else "Escutando. Pressione Shift no F75 para testar o despertar.")
                print(message, flush=True)
                wait_for_wake(reader)
                print("F75 acordou. Enviando a configuração." if reports else "Despertar confirmado, sem gravação.", flush=True)
            finally:
                reader.close()
        for index, report in enumerate(reports, start=1):
            buffer = ctypes.create_string_buffer(report, output_length)
            if not hid_dll.HidD_SetOutputReport(handle, buffer, output_length):
                error = ctypes.WinError(ctypes.get_last_error())
                raise OSError(f"Relatório {index}/{len(reports)} falhou: {error}") from error
            time.sleep(report_delay(report, index))
    finally:
        kernel.CloseHandle(handle)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name, choices in FIELDS.items():
        parser.add_argument(f"--set-{name.replace('_', '-')}", choices=choices, type=type(choices[0]))
    parser.add_argument("--set-color", type=parse_color, metavar="RRGGBB")
    parser.add_argument("--set-f9-rgb", type=parse_color, metavar="RRGGBB")
    parser.add_argument("--sleep-minutes", dest="set_sleep", type=int, choices=FIELDS["sleep"],
                        help="Alias de --set-sleep.")
    parser.add_argument("--init-state", action="store_true",
                        help="Aplicar a base vermelha capturada e a camada Default, e iniciar o estado local.")
    parser.add_argument("--wait-wake", action="store_true",
                        help="Aguardar até 30 segundos pelo despertar antes da gravação.")
    diagnostics = parser.add_mutually_exclusive_group()
    diagnostics.add_argument("--watch-wake", action="store_true")
    diagnostics.add_argument("--probe-wake", choices=("07", "05"))
    args = parser.parse_args()
    changes = {name: getattr(args, f"set_{name}") for name in FIELDS
               if getattr(args, f"set_{name}") is not None}
    for name in ("color", "f9_rgb"):
        value = getattr(args, f"set_{name}")
        if value is not None:
            changes[name] = value
    writing = bool(changes) or args.init_state
    if args.watch_wake or args.probe_wake:
        if writing or args.wait_wake:
            parser.error("Use os diagnósticos separadamente dos comandos de gravação.")
    elif not writing:
        parser.error("Informe ao menos um --set-* ou --init-state.")
    if sys.platform != "win32":
        parser.error("Execute este teste na VM Windows.")

    try:
        if args.watch_wake:
            apply((), wait_wake=True)
            return
        if args.probe_wake:
            apply((probe_report(args.probe_wake),))
            print(f"Consulta 13 {args.probe_wake} enviada ao dongle.")
            return

        path = Path(os.environ["LOCALAPPDATA"]) / "KittyHub" / "f75-settings.json"
        original = DEFAULT_STATE if args.init_state else load_state(path)
        state = {**original, **changes}
        if "color" in changes and state["effect"] != "fixed":
            raise OSError("A cor fixa requer o efeito fixed.")
        if changes.keys() & {"f9_rgb", "f10_red"} and state["effect"] != "custom":
            raise OSError("RGB por tecla requer o efeito custom.")
        include_palette = args.init_state or bool(changes.keys() & {
            "brightness", "color", "effect", "f9_rgb", "f10_red",
        })
        reports = []
        if include_palette or any(name not in KEY_LAYERS for name in changes):
            reports.extend(settings_reports(state, include_palette=include_palette))
        for layer in KEY_LAYERS:
            if layer in changes or (args.init_state and layer == "f9"):
                reports.extend(keymap_for(state[layer], layer))

        try:
            apply(reports, wait_wake=args.wait_wake)
            save_state(path, state)
        except WakeTimeout:
            raise
        except OSError:
            # A failed batch can leave the last saved settings stale.
            path.unlink(missing_ok=True)
            raise
        print(f"{len(reports)} relatórios enviados. Configuração salva em {path}")
        print(f"Brilho {state['brightness']} | Sleep {state['sleep']} min | "
              f"Debounce {state['debounce']} | Tap {state['tap']} | F9 envia {state['f9']}")
        print(f"Efeito {state['effect']} | Cor #{state['color']} | Velocidade Neon {state['neon_speed']}")
    except (ImportError, OSError, ValueError) as error:
        parser.exit(1, f"Falha: {error}\n")


if __name__ == "__main__":
    main()
