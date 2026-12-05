# Grand Consolidation: content staging

Owner-authorized staging, not a merge or release. Parent: corrected Last Orders dance pilot PR #24 at 2e570e64e08f0c9b610a6b0d33f99b171694443a0939a33b610cec3c0008121b.

- Carry only the two text-capacity changes from #26 (0411b2d9dd49d90e8c291d43dddb4cf2c7324a65ca43722518b8d917515f17d0); verified their parent blobs are unchanged by the #24 correction.
- Carry the three LO-003 inventory files from #28 (a5911bdb2b5963f98e816e83e2b49c66611d874c8e761722a0107551f94fc6d1) verbatim.
- Do not absorb #27's redundant phase-counter probe. Retain it as experimental evidence; exp-1 fixtures in #29 are the candidate replacement, subject to integration and parity.
- Core remains untouched. This branch does not yet incorporate relation integrity #15 or the Ballast/Athenaeum/shared-rule engine stack. It is a content staging input, not a qualified unified baseline.
- Reconcile text limits with the eventual resource policy; preserve exact visibility, ambiguity, rollback and source semantics. No production game changes, release, merge, or format freeze. Run exact-head CI and report actual results.
