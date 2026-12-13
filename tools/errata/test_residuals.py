"""HOMECOMING-004: regression tests for residuals.py.

    python3 -I tools/errata/test_residuals.py -v                (from the repository root;
    needs the oracle story: ORACLE=<think-brain-engine checkout>, default ../think-brain-engine)

Each accepted class is shown on a real response shape, then deliberately altered in every way
that would conceal a real defect; each alteration must be 'unexplained'.
"""
from __future__ import annotations

import json
import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
from residuals import Vocabulary, classify  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
ORACLE = Path(os.environ.get("ORACLE", ROOT.parent / "think-brain-engine"))
VOCAB = Vocabulary(json.load(open(ORACLE / "examples/errata_clerk_v2/story.json")))
U = ["unexplained"]

ARRIVAL_PY = ["You step east.", "Ink & Bindery Workshop", "A cramped workshop.",
              "You see: Tarnished Cabinet Key.", "You see: Folio #409."]
ARRIVAL_RS = ARRIVAL_PY[:3] + ["You see: Folio #409.", "You see: Tarnished Cabinet Key."]
INV_PY = ["You are carrying:", "- Notary's Brass Seal", "- Folio #409", "- Pocket Errata Notebook"]
INV_RS = ["You are carrying:", "- Folio #409", "- Pocket Errata Notebook", "- Notary's Brass Seal"]
NOTE_A = ("1899 Bricked East Annex: Amending REC-104 to OPEN unseals the Unlisted Corridor "
          "east of the Sub-Archive.")
NOTE_B = ("Sluice Overflow Relief: Opening REC-102 keeps the Sluice Cellar dry when REC-101 "
          "is SOUND.")
NOTE_PY = ["Errata Notebook", "Insights:", NOTE_A, NOTE_B]
NOTE_RS = ["Errata Notebook", "Insights:", NOTE_B, NOTE_A]
PEND_PY = ["Multiple drafts are pending (REC-105, REC-102, REC-101). Specify which one to discard, or 'discard all'."]
PEND_RS = ["Multiple drafts are pending (REC-101, REC-102, REC-105). Specify which one to discard, or 'discard all'."]
HELP_PY = ["Help — Oakhaven Town Square",
           "Exits: south -> Reception Rotunda; west; east [blocked]; north -> Millrace Bridge [blocked]",
           "Visible here: Tarnished Cabinet Key, Folio #409",
           "Carrying: Notary's Brass Seal, Folio #409"]
HELP_RS = ["Help — Oakhaven Town Square", "Exits: south; west; east; north",
           "Visible here: Folio #409, Tarnished Cabinet Key",
           "Carrying: Folio #409, Notary's Brass Seal"]


class AcceptedShapes(unittest.TestCase):
    def test_each_class_on_its_real_shape(self):
        self.assertEqual(classify(ARRIVAL_PY, ARRIVAL_RS, VOCAB), ["you-see-order"])
        self.assertEqual(classify(INV_PY, INV_RS, VOCAB), ["inventory-order"])
        self.assertEqual(classify(NOTE_PY, NOTE_RS, VOCAB), ["notebook-order"])
        self.assertEqual(classify(PEND_PY, PEND_RS, VOCAB), ["list-order"])
        self.assertEqual(classify(HELP_PY, HELP_RS, VOCAB), ["help-exit-suffix", "list-order"])
        self.assertEqual(classify(ARRIVAL_PY, ARRIVAL_PY, VOCAB), [])


class AlteredOutputIsUnexplained(unittest.TestCase):
    def check(self, py, rs):
        self.assertEqual(classify(py, rs, VOCAB), U, (py, rs))

    def test_arrival_membership(self):
        self.check(ARRIVAL_PY, ARRIVAL_RS[:-1])                                   # missing object
        self.check(ARRIVAL_PY, ARRIVAL_RS + ["You see: Folio #409."])             # extra line
        self.check(ARRIVAL_PY, ARRIVAL_RS[:3] + ["You see: Folio #409."] * 2)     # multiplicity
        self.check(ARRIVAL_PY, ARRIVAL_RS[:3] + ["You see: Folio #409.", "You see: Brass Owl."])
        self.check(ARRIVAL_PY, ARRIVAL_RS[:3] + ["You see: Folio #409.", "You see: Notary's Brass Seal."])

    def test_order_only_keeps_content_and_structure(self):
        self.check(ARRIVAL_PY, [ARRIVAL_PY[1], ARRIVAL_PY[0]] + ARRIVAL_PY[2:])   # narrative reorder
        self.check(ARRIVAL_PY, ARRIVAL_PY[:2] + ["A dusty workshop."] + ARRIVAL_PY[3:])
        self.check(INV_PY, INV_RS[1:] + ["You are carrying:"])                    # header moved
        self.check(INV_PY, INV_RS[:3] + ["- Pocket Errata Notebook"])             # duplicate
        self.check(INV_PY, ["You are carrying:", "Folio #409", "- Pocket Errata Notebook",
                            "- Notary's Brass Seal"])                             # bullet lost
        self.check(NOTE_PY, ["Errata Notebook", "Insights:", NOTE_B, NOTE_A + " Also."])
        self.check(NOTE_PY, ["Errata Notebook", NOTE_B, "Insights:", NOTE_A])     # entry outside block
        self.check(PEND_PY, [PEND_RS[0].replace("REC-105", "REC-104")])           # member changed
        self.check(PEND_PY, [PEND_RS[0].replace("REC-101, ", "")])                # member dropped
        self.check(PEND_PY, [PEND_RS[0].replace("discard, or", "stamp, or")])     # frame changed
        self.check(["Pending drafts: REC-105, REC-104."], ["Pending drafts: REC-104, REC-104."])

    def test_help_limited_to_exit_suffixes(self):
        self.check(HELP_PY, HELP_RS[:3])                                          # line missing
        self.check(HELP_PY, HELP_RS + ["Hint: try the cellar."])                  # extra line
        self.check(HELP_PY, [HELP_RS[0], "Exits: south; west; north; east"] + HELP_RS[2:])
        self.check(HELP_PY, [HELP_RS[0], "Exits: south; west; east"] + HELP_RS[2:])
        py = [HELP_PY[0], "Exits: south -> Narnia; west"] + HELP_PY[2:]          # not a room
        self.check(py, [HELP_RS[0], "Exits: south; west"] + HELP_RS[2:])
        py = [HELP_PY[0], "Exits: south [locked]; west"] + HELP_PY[2:]            # not a documented suffix
        self.check(py, [HELP_RS[0], "Exits: south; west"] + HELP_RS[2:])
        self.check(["Help — Hall", "Use 'drop'."], ["Help — Hall", "Use 'take'."])
        # Exit suffixes are accepted only in a help response.
        self.check(["Exits: south -> Reception Rotunda"], ["Exits: south"])

    def test_wholly_different_or_shorter_output(self):
        self.check(["Nothing interesting happens."], ["There is no folio here."])
        self.check(["A", "B"], ["A"])
        self.check(["A"], [])


class SystematicMutations(unittest.TestCase):
    """Every single-line deletion, duplication and one-character change of Rust's side of an
    accepted pair is unexplained, unless the change merely restores Python's own line."""

    PAIRS = [(ARRIVAL_PY, ARRIVAL_RS), (INV_PY, INV_RS), (NOTE_PY, NOTE_RS),
             (PEND_PY, PEND_RS), (HELP_PY, HELP_RS)]

    def mutations(self, rs):
        for i in range(len(rs)):
            yield f"delete {i}", rs[:i] + rs[i + 1:]
            yield f"duplicate {i}", rs[:i + 1] + rs[i:]
            for pos in {0, len(rs[i]) // 2, len(rs[i]) - 1}:
                ch = "X" if rs[i][pos:pos + 1] != "X" else "Y"
                yield f"alter {i}@{pos}", rs[:i] + [rs[i][:pos] + ch + rs[i][pos + 1:]] + rs[i + 1:]
            yield f"append to {i}", rs[:i] + [rs[i] + " Extra."] + rs[i + 1:]

    def test_mutations(self):
        count = 0
        for py, rs in self.PAIRS:
            for name, mutated in self.mutations(rs):
                if mutated == py:
                    continue
                count += 1
                self.assertEqual(classify(py, mutated, VOCAB), U, (name, mutated))
        self.assertGreater(count, 100)


if __name__ == "__main__":
    unittest.main()
