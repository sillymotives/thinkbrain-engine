# Errata as an authoring example

*The Errata Clerk* is a complete adventure written in ThinkBrain's authoring data. This page shows a newcomer how it is put together and how to change it. Every shell block on this page is executed by `tools/errata/verify_author_example.sh`, against the combined HOMECOMING-001 candidate. If a command here stops working, that script fails. For a world of your own, start from [WORKSHOP-AUTHORING-GUIDE](../WORKSHOP-AUTHORING-GUIDE.md); this page shows a finished game.

Run everything from the repository root after `cargo build --release -p thinkbrain-cli`, with the CLI on your path:

```sh
export PATH="$PWD/target/release:$PATH"
rm -rf /tmp/errata-example && mkdir /tmp/errata-example
thinkbrain validate fixtures/errata/world.json
```

The scratch folder starts empty because `checkpoint` never overwrites an existing save.

## The three files

| File | What it is | Who edits it |
| --- | --- | --- |
| `fixtures/errata/author.json` | The world, as an author document: raw Core declarations plus record, deduction and journal presets | You |
| `fixtures/errata/world.json` | The Core world the author document lowers to. It is committed so tests and hosts load it directly; a test fails if it drifts | Nobody: regenerate it |
| `fixtures/errata/grammar.json` | The text sidecar (`thinkbrain-text-exp-1`): words, patterns, read-only views, diagnostics and presentation | You |

The world decides what can happen. The sidecar only decides which words reach which action, and what to print when no action applies; it can never change state.

## Build, check and play

Lower the author document and confirm the committed world is current:

```sh
thinkbrain compile fixtures/errata/author.json --emit-core > /tmp/errata-example/world.json
cmp /tmp/errata-example/world.json fixtures/errata/world.json
thinkbrain validate fixtures/errata/world.json
```

`validate` uses the default conservative admission (S): 256 KiB of source and 20,000 nodes. Errata is an S-tier adventure.

Play a few turns from a script (or leave out the input to play interactively):

```sh
printf 'take folio\nuse folio on desk\ninventory\nq\n' \
  | thinkbrain play-text fixtures/errata/world.json --aliases fixtures/errata/grammar.json --seed 101 \
  > /tmp/errata-example/play.txt
grep -F 'Nothing happens when you use the Folio #409 on desk.' /tmp/errata-example/play.txt
grep -Fx -- '- Folio #409' /tmp/errata-example/play.txt
```

## Creator tools

These explain a world and its sidecar without playing them. Their detail is for authors; `play-text` only says a sidecar could not be prepared and points here.

```sh
thinkbrain compile fixtures/errata/author.json --list-actions > /tmp/errata-example/actions.txt
grep -F 'desk_discard_all  [owner=desk (record_desk)]' /tmp/errata-example/actions.txt
thinkbrain compile fixtures/errata/author.json --report > /tmp/errata-example/report.txt
grep -F 'desk (record_desk)' /tmp/errata-example/report.txt
thinkbrain check-text fixtures/errata/author.json --aliases fixtures/errata/grammar.json > /tmp/errata-example/check.txt
grep -F 'VALID TEXT SIDECAR errata_clerk' /tmp/errata-example/check.txt
grep -E 'compiled_diagnostics: +[0-9]+ / 512' /tmp/errata-example/check.txt
```

`--list-actions` names every action with its parameters and the preset that generated it. `--report` attributes the lowered world's bytes to each preset and view, against the admission tier. `check-text` reports each text budget's use and limit, or, for a broken sidecar, the exact JSON path at fault, such as `$.diagnostics[0].templates[1]: all templates in a diagnostic must use the same slots`.

## Save and resume

Checkpoints are canonical save files. Events are the same JSON objects `thinkbrain run` takes:

```sh
printf '[{"kind":"player_action","action_id":"take","bindings":{"item":"folio_409"}}]' \
  > /tmp/errata-example/first.json
thinkbrain checkpoint fixtures/errata/world.json --seed 101 \
  --events /tmp/errata-example/first.json --out /tmp/errata-example/save.json
printf '[{"kind":"player_action","action_id":"drop","bindings":{"item":"folio_409"}}]' \
  > /tmp/errata-example/next.json
thinkbrain checkpoint fixtures/errata/world.json --load /tmp/errata-example/save.json \
  --events /tmp/errata-example/next.json --out /tmp/errata-example/save2.json
```

## A change of your own: a scoped diagnostic

Diagnostics answer commands no action takes. This one replies only when the folio is *carried*: the slot is scoped to the `Carrying` list of the `inventory` view, and `{tool}` prints the words the player typed. Diagnostics are tried in order, so put a new one first:

```sh
python3 - <<'EOF'
import json
g = json.load(open("fixtures/errata/grammar.json"))
g["diagnostics"].insert(0, {
    "templates": ["polish {tool}"],
    "slots": {"tool": {"allow": ["folio_409"],
                       "scope": {"view": "inventory", "section": "Carrying"}}},
    "lines": ["You buff the {tool} until it gleams."]})
json.dump(g, open("/tmp/errata-example/grammar.json", "w"), ensure_ascii=False, indent=1)
EOF
printf 'polish folio\ntake folio\npolish sealed folio\nq\n' \
  | thinkbrain play-text fixtures/errata/world.json --aliases /tmp/errata-example/grammar.json --seed 101 \
  > /tmp/errata-example/polish.txt
grep -F 'Nothing interesting happens.' /tmp/errata-example/polish.txt
grep -F 'You buff the sealed folio until it gleams.' /tmp/errata-example/polish.txt
```

Before `take folio` the folio lies in the room but isn't carried, so the new diagnostic is skipped and the generic reply prints. Afterwards it fires, echoing "sealed folio" as typed. The same scope tells "you need to take it first" apart from "you are holding it" in Errata's own `use` rules.

What the sidecar can use, and its limits, are in [`docs/TEXT-ADAPTER-EXP1.md`](../TEXT-ADAPTER-EXP1.md). Three rules worth knowing before you start:
- An entity slot matches only entities the player can currently see: those in an advertised action or listed in some view's entity list. Errata adds a `surroundings` view so scenery can be named.
- All templates in one diagnostic must use the same slots.
- Literal-first diagnostics are tried before capture-first ones (`{*verb} @maren`), and both only after every action, read and selector.
- `"requires_advertised": true` on a pattern binds only an action the Observation currently advertises. Errata's `drop {item}` uses it, so dropping something you don't carry reaches the diagnostic "You are not carrying folio." instead of an event. For Errata, a test proves at every walkthrough checkpoint that this and the inventory-scoped `use` pattern only ever unbind events Core would refuse. In another world, an action with `discover_when: false` is never advertised, so `requires_advertised` would unbind it even when Core would accept it.

## Checking against the original (maintainers)

Errata is a conversion, so it is also checked command by command against the frozen Python oracle (`sillymotives/think-brain-engine@2a358130`). With that checkout at `$ORACLE`:

```sh oracle
python3 tools/errata/t5.py "$ORACLE" target/release/thinkbrain fixtures/errata/world.json fixtures/errata/grammar.json /tmp/errata-example/t5.json
python3 tools/errata/branchcov.py "$ORACLE" target/release/thinkbrain fixtures/errata/world.json fixtures/errata/grammar.json fixtures/errata/oracle.json /tmp/errata-example/bc.json
python3 tools/errata/explore.py "$ORACLE" target/release/thinkbrain fixtures/errata/world.json fixtures/errata/grammar.json /tmp/errata-example/ex.json 400
python3 -I tools/errata/union_coverage.py "$ORACLE" /tmp/errata-example/bc.json /tmp/errata-example/ex.json /tmp/errata-example/t5.json /tmp/errata-example/union.json
```

`union_coverage.py` fails unless every story branch is matched exactly or proven unreachable in Python; 400 exploration sessions are needed to reach them all.

How the committed fixtures were produced is provenance, not a workflow: `author_t3.py` and `sidecar_t3.py` (T3), then `t4.py` (T4), then `homecoming.py` (HOMECOMING-001), each derived from the Python story. From now on, edit `author.json` and `grammar.json` directly.
