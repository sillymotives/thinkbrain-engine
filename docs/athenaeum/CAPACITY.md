# Capacity experiment (`exp/capacity`)

Experimental only. Branch off `exp/athenaeum-stage2` (`c43354d`). Not a qualified profile, no merge,
release or format freeze.

## What changed
1. **`Limits::capacity_experimental()`** (CLI: `--admission capacity-experimental`). Raises structural
   admission (kinds 128, properties per kind 128, entities 16,384, relations 256, actions 1,024,
   triggers 512, views 64, endings 128, source 10 MiB, 700,000 JSON nodes) and the execution budgets
   (about 16x the conservative counts; depth limits unchanged; snapshot 64 MiB / 4,194,304 nodes).
   It has a **different execution-profile identity**, so a snapshot made under it is refused by the
   conservative profile and vice versa. Conservative and workshop identities are unchanged
   (`execution_profile.rs` pins this). **The numbers are generous ceilings chosen to remove the
   walls, not measured or qualified limits.**
2. **Quadratic initial-edge insertion fixed.** `RelStore::insert_strict_initial` located the existing
   target of a many-to-one or one-to-one relation with `set.iter().find(...)`, a full scan of the
   relation per inserted edge: O(edges^2) in both the compiler and `Session::new`. It now uses an
   ordered range lookup (O(log n)). Behaviour is identical (same errors, same results).
   The one-to-one reverse check (`find(|(_, t)| t == to)`) is still a scan; it is quadratic only for
   one-to-one relations and is left for a reverse set.

## Evidence
- Fix effect (Athenaeum worlds, one machine, release build): at 12,000 concepts `Session::new`
  804 ms -> 18 ms (scoped) and 830 ms -> 10 ms (direct); compile 885 ms -> 108 ms.
  Over the two sizes measured (4,000 and 12,000 concepts: 3x the size, about 3.3x the time) both now scale near-linearly. That is two data points plus the ordered set's log factor, not a proof of strict linear complexity. This was why the first capacity sweep at 12,000 ran for over ten minutes
  in the harness (which builds a session per probe).
- Capacity sweep with **no harness overrides** (`capacity_sweep_12000.tsv`): scoped, scan and cast
  worlds at 4,000 and 12,000 concepts all admit, observe, step, snapshot and restore. At 12,000:
  observe 3 to 4 microseconds, step 13 to 16 microseconds; cast snapshot 6.5 MB (under the 64 MiB
  ceiling); session heap 4 to 7 MB. `scoped` needs 24,008 observe evaluations (budget 256,000).
- Equivalence: the 28 pinned traces from the pre-overlay build, the in-repo suite (82 tests) and
  fmt/clippy `-D warnings` (default and `athenaeum-instrument`) all pass.
- Secret (`secret_last_orders`, 183,582 core bytes) validates, observes and plays under the capacity
  profile.

## Not claimed
Timings are one cloud machine. Ceilings are not derived from a device budget. Sparse snapshots, a
reverse set for one-to-one relations and shared immutable relations are still open.
