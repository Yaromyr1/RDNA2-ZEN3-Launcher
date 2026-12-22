from __future__ import annotations

import math
import os
from pathlib import Path
import re
import tempfile


STICK_SETTINGS = {
    "left_deadzone": ("Left stick dead zone (%)", "0", -95, 95, "-LeftStickDeadzone"),
    "right_deadzone": ("Right stick dead zone (%)", "0", -95, 95, "-RightStickDeadzone"),
    "left_sensitivity": ("Left stick sensitivity (×)", "1", 0.1, 4, "-LeftStickSensitivity"),
    "right_sensitivity": ("Right stick sensitivity (×)", "1", 0.1, 4, "-RightStickSensitivity"),
}
INPUT_MODES = {"Use runtime setting": "", "Automatic": "auto", "Keyboard and mouse": "mnk", "Controller": "pad"}
MOUSE_VKS = {1: "Mouse 1 (left)", 2: "Mouse 2 (right)", 4: "Mouse 3 (middle)", 5: "Mouse 4", 6: "Mouse 5"}
KEY_NAMES = {
    **MOUSE_VKS, 8: "Backspace", 9: "Tab", 13: "Enter", 16: "Shift", 17: "Ctrl", 18: "Alt",
    19: "Pause", 20: "Caps Lock", 27: "Escape", 32: "Space", 33: "Page Up", 34: "Page Down",
    35: "End", 36: "Home", 37: "Left", 38: "Up", 39: "Right", 40: "Down", 44: "Print Screen",
    45: "Insert", 46: "Delete", 91: "Left Windows", 92: "Right Windows", 93: "Menu",
    160: "Left Shift", 161: "Right Shift", 162: "Left Ctrl", 163: "Right Ctrl", 164: "Left Alt", 165: "Right Alt",
    186: ";", 187: "=", 188: ",", 189: "-", 190: ".", 191: "/", 192: "`", 219: "[", 220: "\\", 221: "]", 222: "'",
    **{i: chr(i) for i in (*range(48, 58), *range(65, 91))},
    **{96 + i: f"Numpad {i}" for i in range(10)},
    **{111 + i: f"F{i}" for i in range(1, 25)},
}

# These aliases and defaults mirror the runtime's controls.ini parser.
GAME_BINDS = {
    "move_up": ("Move forward", "W", "moveup"), "move_down": ("Move backward", "S", "movedown"),
    "move_left": ("Move left", "A", "moveleft"), "move_right": ("Move right", "D", "moveright"),
    "sprint": ("Sprint", "SHIFT", "a"), "confirm": ("Confirm", "ENTER"),
    "jump": ("Jump", "SPACE", "x"), "reload": ("Reload", "R", "b"),
    "cancel": ("Cancel", "BACKSPACE"), "enter_vehicle": ("Enter vehicle", "F", "y"),
    "interact": ("Interact", "E"), "weapon_wheel": ("Weapon wheel", "TAB", "lb"),
    "cover": ("Cover", "Q", "rb"), "crouch": ("Crouch", "CTRL", "ls"),
    "look_behind": ("Look behind", "C", "rs"), "view": ("View", "V", "back", "select"),
    "menu": ("Menu", "ESC", "start"), "pause": ("Pause", "P"), "map": ("Map", "M"),
    "aim_key": ("Aim shortcut", "Z", "lt"), "shoot_key": ("Shoot shortcut", "X", "rt"),
    "dpad_up": ("D-pad up", "UP", "dpadup"), "dpad_down": ("D-pad down", "DOWN", "dpaddown"),
    "dpad_left": ("D-pad left", "LEFT", "dpadleft"), "dpad_right": ("D-pad right", "RIGHT", "dpadright"),
    "walk": ("Walk", "none"), "melee": ("Melee", "none"), "focus": ("Focus", "CAPSLOCK"),
    "handbrake": ("Handbrake", "SPACE"), "horn": ("Horn", "none"),
    "radio_wheel": ("Radio wheel", "none"), "headlights": ("Headlights", "none"),
    "right_stick_mouse": ("Right stick mouse", "ALT", "rightstickmouse"),
    "left_stick_drag": ("Left stick drag", "none"), "right_stick_drag": ("Right stick drag", "none"),
    **{f"flight_{key}": (label, "none", "flight" + key.replace("_", "")) for key, label in (
        ("throttle_up", "Flight throttle up"), ("throttle_down", "Flight throttle down"), ("yaw_left", "Flight yaw left"),
        ("yaw_right", "Flight yaw right"), ("pitch_up", "Flight pitch up"), ("pitch_down", "Flight pitch down"),
        ("roll_left", "Flight roll left"), ("roll_right", "Flight roll right"), ("fire", "Flight fire"), ("gear", "Flight gear"),
    )},
}
CONTROL_FIELDS = {"sensitivity": ("Mouse sensitivity", "1", "mouse_sensitivity"), **GAME_BINDS}


def valid_vk(vk: int) -> bool:
    return 1 <= vk <= 254 and vk != 3


def runtime_vk(value: str) -> int:
    value = value.strip().upper()
    if re.fullmatch(r"F(?:[1-9]|1[0-9]|2[0-4])", value):
        return 111 + int(value[1:])
    if re.fullmatch(r"0X[0-9A-F]{2}", value) and valid_vk(vk := int(value, 16)):
        return vk
    raise ValueError("Choose a keyboard key or mouse button.")


def key_label(value: str) -> str:
    try:
        return KEY_NAMES.get(runtime_vk(value), value)
    except ValueError:
        return "Unbound" if value.casefold() in {"none", "unbound"} else value


def number(value: object, label: str, low: float, high: float) -> str:
    try:
        result = float(str(value))
    except ValueError:
        result = math.nan
    if not math.isfinite(result) or not low <= result <= high:
        raise ValueError(f"{label} must be between {low:g} and {high:g}.")
    return format(result, ".8g")


def controls_values(text: str) -> dict[str, str]:
    entries = {}
    for line in text.lstrip("\ufeff").splitlines():
        key, sep, value = re.split(r"[;#]", line, maxsplit=1)[0].partition("=")
        if sep:
            entries[key.strip().lower()] = value.strip()
    values = {}
    for key, (_, default, *aliases) in CONTROL_FIELDS.items():
        names = [key, *aliases] if key == "sensitivity" else [*aliases, key]
        values[key] = next((entries[name] for name in names if name in entries), default)
    return values


def save_controls(path: Path, changed: dict[str, str]) -> None:
    if not changed:
        return
    text = path.read_text(encoding="utf-8-sig") if path.is_file() else ""
    aliases = {alias: key for key in changed for alias in (key, *CONTROL_FIELDS[key][2:])}
    updates = dict(changed)
    if "sensitivity" in updates:
        updates["sensitivity"] = number(updates["sensitivity"], "Mouse sensitivity", 0.01, 100)
    remaining = dict(updates)
    lines = []
    for line in text.splitlines():
        prefix = re.split(r"[;#]", line, maxsplit=1)[0]
        name, sep, _ = prefix.partition("=")
        key = aliases.get(name.strip().lower()) if sep else None
        if key is None:
            lines.append(line)
        elif key in remaining:
            lines.append(f"{key} = {remaining.pop(key)}{line[len(prefix.rstrip()):]}")
    lines.extend(f"{key} = {value}" for key, value in remaining.items())
    temporary = None
    try:
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as file:
            temporary = Path(file.name)
            file.write("\n".join(lines) + "\n")
        os.replace(temporary, path)
    finally:
        if temporary is not None:
            temporary.unlink(missing_ok=True)
