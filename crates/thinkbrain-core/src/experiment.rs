//! Athenaeum stage 2: read-only analysis hooks (feature `athenaeum-instrument`, off by default).
//! Nothing here is used by the engine; it exists to measure the sparse representation.

use crate::session::Session;
use std::collections::BTreeSet;

impl Session {
    /// EXPERIMENT ONLY. Charge the observe predicate budget by work done through the index rather
    /// than as if every candidate had been scanned. This changes which observations succeed.
    pub fn experimental_set_work_based_observe_charge(&mut self, on: bool) {
        self.index.work_based_charge = on;
    }

    /// `(kind, property)` pairs any action rule or trigger can ever write: the compiler's own
    /// write-set, so there is exactly one derivation of it.
    pub fn experimental_writable_slots(&self) -> BTreeSet<(String, String)> {
        self.world
            .writable
            .by_kind
            .iter()
            .flat_map(|(k, props)| props.iter().map(move |p| (k.clone(), p.clone())))
            .collect()
    }

    /// Writable property names (kind-blind view of the same analysis, kept for comparison).
    pub fn experimental_writable_prop_names(&self) -> BTreeSet<String> {
        self.experimental_writable_slots()
            .into_iter()
            .map(|(_, p)| p)
            .collect()
    }

    /// Number of (entity, property) slots that could ever deviate from the initial world.
    pub fn experimental_possible_deviations(&self) -> usize {
        let w = self.experimental_writable_slots();
        self.world
            .data
            .entities
            .values()
            .map(|e| {
                self.world.data.kinds[&e.kind]
                    .default_values
                    .keys()
                    .filter(|p| w.contains(&(e.kind.clone(), (*p).clone())))
                    .count()
            })
            .sum()
    }

    /// Number of (entity, property) slots in the dense form.
    pub fn experimental_dense_slots(&self) -> usize {
        self.world
            .data
            .entities
            .values()
            .map(|e| self.world.data.kinds[&e.kind].default_values.len())
            .sum()
    }

    /// Number of slots that currently deviate from the initial world (the sparse state's size).
    pub fn experimental_current_deviations(&self) -> usize {
        self.state.props.values().map(|m| m.len()).sum()
    }

    /// Bytes of the real sparse snapshot the session would export now.
    pub fn experimental_sparse_snapshot_bytes(&self) -> usize {
        self.export_snapshot_json().map_or(0, |s| s.len())
    }
}
