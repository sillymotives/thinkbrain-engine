//! Athenaeum stage 2: read-only analysis hooks (feature `athenaeum-instrument`, off by default).
//! Nothing here is used by the engine; it exists to measure what a sparse or derived-immutability
//! representation would save, without changing any format.

use crate::model::Effect;
use crate::session::Session;
use std::collections::BTreeSet;

fn collect(effects: &[Effect], out: &mut BTreeSet<String>) {
    for e in effects {
        match e {
            Effect::SetProp { prop, .. }
            | Effect::AdjustInt { prop, .. }
            | Effect::AdjustIntByProp { prop, .. }
            | Effect::RollInt { prop, .. } => {
                out.insert(prop.clone());
            }
            Effect::CopyProp { to_prop, .. } => {
                out.insert(to_prop.clone());
            }
            Effect::ChooseWeighted { options } => {
                for o in options {
                    collect(&o.effects, out);
                }
            }
            _ => {}
        }
    }
}

impl Session {
    /// EXPERIMENT ONLY. Charge the observe predicate budget by work done through the index rather
    /// than as if every candidate had been scanned. This changes which observations succeed.
    pub fn experimental_set_work_based_observe_charge(&mut self, on: bool) {
        self.index.work_based_charge = on;
    }

    /// Property names any action rule or trigger can ever write (conservative: by name, not by kind).
    pub fn experimental_writable_prop_names(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for a in &self.world.data.actions {
            for r in &a.rules {
                collect(&r.effects, &mut out);
            }
        }
        for t in &self.world.data.triggers {
            collect(&t.effects, &mut out);
        }
        out
    }

    /// Number of (entity, property) slots that could ever deviate from the initial world.
    pub fn experimental_possible_deviations(&self) -> usize {
        let w = self.experimental_writable_prop_names();
        self.world
            .data
            .entities
            .values()
            .map(|e| e.initial_props.keys().filter(|p| w.contains(*p)).count())
            .sum()
    }

    /// Number of (entity, property) slots in the dense form.
    pub fn experimental_dense_slots(&self) -> usize {
        self.world
            .data
            .entities
            .values()
            .map(|e| e.initial_props.len())
            .sum()
    }

    /// Number of slots that currently deviate from the initial world (the sparse state's size).
    pub fn experimental_current_deviations(&self) -> usize {
        self.state.props.values().map(|m| m.len()).sum()
    }

    /// Bytes a sparse snapshot (deviating props + mutable relations + counters) would take as
    /// compact JSON. An estimate of size only: no sparse restore path exists.
    pub fn experimental_sparse_snapshot_bytes(&self) -> usize {
        let props: usize = self
            .state
            .props
            .iter()
            .map(|(e, m)| {
                e.len()
                    + 6
                    + m.iter()
                        .map(|(p, v)| p.len() + v.display_text().len() + 8)
                        .sum::<usize>()
            })
            .sum();
        let rels: usize = self
            .state
            .mutable_rels
            .edges
            .iter()
            .map(|(r, s)| r.len() + 6 + s.iter().map(|(a, b)| a.len() + b.len() + 8).sum::<usize>())
            .sum();
        // world_id/digest/profile id/step/rng/ended envelope, same as the dense form.
        400 + props + rels
    }
}
