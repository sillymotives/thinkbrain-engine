"""HOMECOMING-004: strict classification of Errata's accepted residual differences.

A mismatching response (Python lines `py`, Rust lines `rs`) is assigned to accepted residual
classes only if *every* difference between the two is one of the transformations below. Anything
else, including any missing, added, duplicated or altered narrative line, is "unexplained".

Accepted transformations (all are the T3 residuals: Rust has no acquisition/discovery history
and no visited-room memory, by crew decision; see docs/palimpsest/HOMECOMING-001.md section 4):

  you-see-order     a contiguous block of "You see: <item>." lines in the same positions on both
                    sides, holding exactly the same lines with the same multiplicity; every
                    <item> must be a story item name.
  inventory-order   the same for "- <item>" lines directly under "You are carrying:".
  notebook-order    the same for notebook entries "<title>: <summary>" of story deduction pairs.
  list-order        one line whose fixed frame is identical ("Carrying: ", "Visible here: ",
                    "Pending drafts: ",
                    "Multiple drafts are pending (" ... "). Specify ..."), whose members are the
                    same multiset in a different order, and whose members are all story names.
  help-exit-suffix  in a help response only: an "Exits: " line where Python's entries are Rust's
                    entries, in the same order, each optionally followed by " -> <room name>"
                    (a story room), " [blocked]", or both in that order.

Line counts must be equal and every line outside these blocks must be identical in place.
"""
from __future__ import annotations

import re

LIST_FRAMES = [
    (re.compile(r"^(Carrying: )(.+)$"), ", "),
    (re.compile(r"^(Visible here: )(.+)$"), ", "),
    (re.compile(r"^(Pending drafts: )(.+)(\.)$"), ", "),
    (re.compile(r"^(Multiple drafts are pending \()(.+)(\)\. Specify which one to .+)$"), ", "),
]


class Vocabulary:
    def __init__(self, story: dict):
        self.items = {i["name"] for i in story["items"]}
        self.rooms = {r["name"] for r in story["rooms"]}
        self.records = {r.get("name") or r["id"] for r in story.get("records", [])}
        self.insights = {f"{p['title']}: {p['summary']}" for p in story["deductions"]["pairs"]}


def _block_kind(line: str, prev_header: bool, vocab: Vocabulary) -> str | None:
    m = re.fullmatch(r"You see: (.+)\.", line)
    if m and m.group(1) in vocab.items:
        return "you-see-order"
    if prev_header and line.startswith("- ") and line[2:] in vocab.items:
        return "inventory-order"
    if line in vocab.insights:
        return "notebook-order"
    return None


def _kinds(lines: list[str], vocab: Vocabulary) -> list[str | None]:
    kinds, under_inventory = [], False
    for line in lines:
        if line == "You are carrying:":
            under_inventory = True
            kinds.append(None)
            continue
        kind = _block_kind(line, under_inventory, vocab)
        if kind != "inventory-order":
            under_inventory = False
        kinds.append(kind)
    return kinds


def _list_order(a: str, b: str, vocab: Vocabulary) -> bool:
    names = vocab.items | vocab.records
    for frame, sep in LIST_FRAMES:
        ma, mb = frame.fullmatch(a), frame.fullmatch(b)
        if not (ma and mb):
            continue
        if ma.group(1) != mb.group(1) or ma.groups()[2:] != mb.groups()[2:]:
            return False
        xa, xb = ma.group(2).split(sep), mb.group(2).split(sep)
        return xa != xb and sorted(xa) == sorted(xb) and all(x in names for x in xa)
    return False


def _exit_suffix(a: str, b: str, vocab: Vocabulary) -> bool:
    if not (a.startswith("Exits: ") and b.startswith("Exits: ")):
        return False
    pa, pb = a[len("Exits: "):].split("; "), b[len("Exits: "):].split("; ")
    if len(pa) != len(pb):
        return False
    for x, y in zip(pa, pb):
        if x == y or x == f"{y} [blocked]":
            continue
        room = x[len(y) + 4:] if x.startswith(f"{y} -> ") else None
        if room is not None and room.endswith(" [blocked]"):
            room = room[: -len(" [blocked]")]
        if room in vocab.rooms:
            continue
        return False
    return True


def classify(py: list[str], rs: list[str], vocab: Vocabulary) -> list[str]:
    """Return the sorted residual classes explaining py vs rs, or ["unexplained"]."""
    if py == rs:
        return []
    if len(py) != len(rs):
        return ["unexplained"]
    is_help = bool(py) and py[0].startswith("Help — ") and py[0] == rs[0]
    kp, kr = _kinds(py, vocab), _kinds(rs, vocab)
    classes: set[str] = set()
    i = 0
    while i < len(py):
        if kp[i] is not None and kp[i] == kr[i]:
            j = i
            while j < len(py) and kp[j] == kp[i] and kr[j] == kp[i]:
                j += 1
            if py[i:j] != rs[i:j]:
                if sorted(py[i:j]) != sorted(rs[i:j]):
                    return ["unexplained"]
                classes.add(kp[i])
            i = j
            continue
        a, b = py[i], rs[i]
        if a != b:
            if _list_order(a, b, vocab):
                classes.add("list-order")
            elif is_help and _exit_suffix(a, b, vocab):
                classes.add("help-exit-suffix")
            else:
                return ["unexplained"]
        i += 1
    return sorted(classes) or ["unexplained"]
