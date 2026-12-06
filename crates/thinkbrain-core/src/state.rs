//! Deterministic mutable session state, relation store, events, observations, and budgets.

use crate::model::{Cardinality, CompiledWorld, MediaChannel, RelDef, Value};
use crate::rng::DecimalU64;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Typed event accepted by ThinkBrain Core.
/// Room is reserved for future explicit host events; Stage 2 implements `PlayerAction`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    PlayerAction {
        action_id: String,
        #[serde(default)]
        bindings: BTreeMap<String, String>,
    },
}

/// Player-facing refusal returned when an action cannot commit.
///
/// Never contains internal entity IDs, kind/property names, or rolled-back provisional state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub code: String,
    pub message: String,
}

/// Separate author/debug diagnostic emitted alongside a step outcome.
///
/// Explicitly distinct from player-facing `StepOutcome` so player UIs cannot accidentally
/// expose hidden entity existence, kind mismatches, or rolled-back RNG/provisional failure reasons.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepDiagnostic {
    pub code: String,
    pub detail: String,
}

/// Full report returned by `Session::step_with_diagnostics` for creator tooling and tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepReport {
    pub outcome: StepOutcome,
    pub diagnostic: Option<StepDiagnostic>,
}

/// Declarative, host-agnostic presentation cue emitted on successful transaction commit.
///
/// Contains only a validated logical `asset_id`, a closed `MediaChannel`, mandatory
/// accessible `alt_text`, and its 0-based `order` relative to all emitted outputs
/// (`narrative` lines and `media_cues`) in the same transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaCue {
    pub order: usize,
    pub asset_id: String,
    pub channel: MediaChannel,
    pub alt_text: String,
}

/// One ordered committed output emitted during a single atomic transaction.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum StepOutput {
    Narrative { text: String },
    MediaCue(MediaCue),
}

/// Player-facing outcome of a single `Session::step` call.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum StepOutcome {
    Committed {
        step: DecimalU64,
        ended: Option<String>,
        narrative: Vec<String>,
        #[serde(default)]
        media_cues: Vec<MediaCue>,
    },
    Refused(Refusal),
    BudgetExceeded {
        message: String,
    },
}

impl StepOutcome {
    /// Reconstruct the exact deterministic interleaved output stream (`Narrative` and `MediaCue`)
    /// for a committed transaction. Returns an empty `Vec` for `Refused` or `BudgetExceeded`.
    pub fn ordered_outputs(&self) -> Vec<StepOutput> {
        let Self::Committed {
            narrative,
            media_cues,
            ..
        } = self
        else {
            return Vec::new();
        };
        let total = narrative.len() + media_cues.len();
        let mut out = Vec::with_capacity(total);
        let mut n_idx = 0;
        let mut c_idx = 0;
        for pos in 0..total {
            if c_idx < media_cues.len() && media_cues[c_idx].order == pos {
                out.push(StepOutput::MediaCue(media_cues[c_idx].clone()));
                c_idx += 1;
            } else if n_idx < narrative.len() {
                out.push(StepOutput::Narrative {
                    text: narrative[n_idx].clone(),
                });
                n_idx += 1;
            } else if c_idx < media_cues.len() {
                out.push(StepOutput::MediaCue(media_cues[c_idx].clone()));
                c_idx += 1;
            }
        }
        out
    }
}

/// Errors that can occur during pure observation (e.g., budget exceeded or runtime target mismatch).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObserveError {
    BudgetExceeded(String),
    AbsentRelationTarget {
        rel: String,
        entity: String,
    },
    IncompatiblePropertyReference {
        entity: String,
        kind: String,
        prop: String,
    },
}

impl fmt::Display for ObserveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BudgetExceeded(msg) => write!(f, "observation budget exceeded: {msg}"),
            Self::AbsentRelationTarget { rel, entity } => {
                write!(f, "absent relation target for {rel:?} from {entity:?}")
            }
            Self::IncompatiblePropertyReference { entity, kind, prop } => {
                write!(
                    f,
                    "entity {entity:?} of kind {kind:?} has no property {prop:?}"
                )
            }
        }
    }
}

impl std::error::Error for ObserveError {}

/// One rendered section inside an observed View.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ObservedSection {
    Text {
        title: Option<String>,
        text: String,
    },
    EntityList {
        title: String,
        items: Vec<ObservedEntityItem>,
    },
    PropertyList {
        title: String,
        entries: Vec<ObservedPropertyEntry>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedEntityItem {
    pub entity_id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedPropertyEntry {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedView {
    pub id: String,
    pub title: String,
    pub sections: Vec<ObservedSection>,
}

/// Discovery-filtered affordance carrying stable action ID and entity IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObservedAffordance {
    pub action_id: String,
    pub bindings: BTreeMap<String, String>,
    pub category: String,
    pub label: String,
}

/// Pure, discovery-filtered player observation at committed step T.
/// Never contains RNG state, hidden entities, or raw internal tables.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Observation {
    pub world_id: String,
    pub step: DecimalU64,
    pub ended: Option<String>,
    pub views: Vec<ObservedView>,
    pub affordances: Vec<ObservedAffordance>,
}

/// Separate author/debug inspection snapshot (explicitly distinct from `Observation`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DebugInspection {
    pub world_id: String,
    pub world_digest: String,
    pub step: DecimalU64,
    pub rng_seed: DecimalU64,
    pub rng_state: DecimalU64,
    pub ended: Option<String>,
    pub props: BTreeMap<String, BTreeMap<String, Value>>,
    pub mutable_rels: BTreeMap<String, Vec<(String, String)>>,
    pub immutable_rels: BTreeMap<String, Vec<(String, String)>>,
}

/// Deterministic relation storage enforcing cardinality and optional symmetry.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct RelStore {
    /// `rel_name -> set of (from, to)` (for symmetric `many_to_many`, stored as `(min, max)`).
    pub(crate) edges: BTreeMap<String, BTreeSet<(String, String)>>,
}

/// Scratch index for [`RelStore::insert_strict_initial`]: relation name to (target to source),
/// used only by one_to_one relations.
#[derive(Default)]
pub(crate) struct StrictTargets(BTreeMap<String, BTreeMap<String, String>>);

impl RelStore {
    pub(crate) fn canonical_pair(def: &RelDef, from: &str, to: &str) -> (String, String) {
        if def.symmetric && from > to {
            (to.to_owned(), from.to_owned())
        } else {
            (from.to_owned(), to.to_owned())
        }
    }

    pub(crate) fn has(&self, def: &RelDef, from: &str, to: &str) -> bool {
        let key = Self::canonical_pair(def, from, to);
        self.edges
            .get(&def.name)
            .is_some_and(|set| set.contains(&key))
    }

    pub(crate) fn has_any_from(&self, def: &RelDef, from: &str) -> bool {
        let Some(set) = self.edges.get(&def.name) else {
            return false;
        };
        if def.symmetric {
            set.iter().any(|(a, b)| a == from || b == from)
        } else {
            // Edges are ordered by (from, to): the first edge at or after (from, "") answers it.
            set.range((from.to_owned(), String::new())..)
                .next()
                .is_some_and(|(f, _)| f == from)
        }
    }

    pub(crate) fn has_any_to(&self, def: &RelDef, to: &str) -> bool {
        let Some(set) = self.edges.get(&def.name) else {
            return false;
        };
        if def.symmetric {
            set.iter().any(|(a, b)| a == to || b == to)
        } else {
            set.iter().any(|(_, t)| t == to)
        }
    }

    pub(crate) fn single_target(&self, def: &RelDef, from: &str) -> Option<&str> {
        let set = self.edges.get(&def.name)?;
        // First edge in (from, to) order with this `from` is exactly what a full scan's `find` returns.
        set.range((from.to_owned(), String::new())..)
            .next()
            .filter(|(f, _)| f == from)
            .map(|(_, t)| t.as_str())
    }

    pub(crate) fn set_edge(&mut self, def: &RelDef, from: &str, to: &str) -> Result<(), String> {
        let set = self.edges.entry(def.name.clone()).or_default();
        match def.cardinality {
            Cardinality::ManyToOne => {
                // Authoritative replacement: remove any previous outgoing edge for `from`.
                set.retain(|(f, _)| f != from);
                set.insert((from.to_owned(), to.to_owned()));
                Ok(())
            }
            Cardinality::OneToOne => {
                // Reject if another `from` already occupies `to`.
                if let Some((other_from, _)) = set.iter().find(|(f, t)| t == to && f != from) {
                    return Err(format!(
                        "one_to_one relation {:?} target {to:?} already bound by {other_from:?}",
                        def.name
                    ));
                }
                set.retain(|(f, _)| f != from);
                set.insert((from.to_owned(), to.to_owned()));
                Ok(())
            }
            Cardinality::ManyToMany => {
                set.insert(Self::canonical_pair(def, from, to));
                Ok(())
            }
        }
    }

    /// Strict bulk load of one edge into a store that was populated only through this method.
    /// `targets` is the scratch index for one_to_one relations (target to source), so every check
    /// is a logarithmic lookup and loading E edges is O(E log E), not O(E^2). The messages and
    /// the order of the two one_to_one checks (source first, then target) are unchanged.
    pub(crate) fn insert_strict_initial(
        &mut self,
        def: &RelDef,
        from: &str,
        to: &str,
        targets: &mut StrictTargets,
    ) -> Result<(), String> {
        let set = self.edges.entry(def.name.clone()).or_default();
        let pair = Self::canonical_pair(def, from, to);
        let existing_to_for = |set: &BTreeSet<(String, String)>| -> Option<String> {
            // The first edge in (from, to) order with this `from`, as a full scan's `find` returns.
            set.range((from.to_owned(), String::new())..)
                .next()
                .filter(|(f, _)| f == from)
                .map(|(_, t)| t.clone())
        };
        match def.cardinality {
            Cardinality::ManyToOne => {
                if let Some(existing_to) = existing_to_for(set)
                    && existing_to != to
                {
                    return Err(format!(
                        "many_to_one relation {:?} has multiple targets for {from:?} ({existing_to:?} and {to:?})",
                        def.name
                    ));
                }
                set.insert(pair);
                Ok(())
            }
            Cardinality::OneToOne => {
                if let Some(existing_to) = existing_to_for(set)
                    && existing_to != to
                {
                    return Err(format!(
                        "one_to_one relation {:?} has multiple targets for {from:?}",
                        def.name
                    ));
                }
                let by_target = targets.0.entry(def.name.clone()).or_default();
                if let Some(existing_from) = by_target.get(to)
                    && existing_from != from
                {
                    return Err(format!(
                        "one_to_one relation {:?} has multiple sources for target {to:?}",
                        def.name
                    ));
                }
                by_target.insert(to.to_owned(), from.to_owned());
                set.insert(pair);
                Ok(())
            }
            Cardinality::ManyToMany => {
                set.insert(pair);
                Ok(())
            }
        }
    }

    pub(crate) fn clear_edge(&mut self, def: &RelDef, from: &str, to: Option<&str>) {
        if let Some(set) = self.edges.get_mut(&def.name) {
            match to {
                Some(t) => {
                    let pair = Self::canonical_pair(def, from, t);
                    set.remove(&pair);
                }
                None => {
                    if def.symmetric {
                        set.retain(|(a, b)| a != from && b != from);
                    } else {
                        set.retain(|(f, _)| f != from);
                    }
                }
            }
        }
    }

    pub(crate) fn total_edges(&self) -> usize {
        self.edges.values().map(BTreeSet::len).sum()
    }

    /// Borrowed, sorted edge lists for serialization: no per-edge `String` clones.
    pub(crate) fn export_sorted_ref(&self) -> BTreeMap<&str, Vec<(&str, &str)>> {
        self.edges
            .iter()
            .map(|(k, set)| {
                (
                    k.as_str(),
                    set.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect(),
                )
            })
            .collect()
    }

    pub(crate) fn export_sorted(&self) -> BTreeMap<String, Vec<(String, String)>> {
        self.edges
            .iter()
            .map(|(k, set)| (k.clone(), set.iter().cloned().collect()))
            .collect()
    }
}

/// Complete mutable world state for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorldState {
    pub(crate) step: u64,
    pub(crate) rng_seed: u64,
    pub(crate) rng_state: u64,
    pub(crate) ended: Option<String>,
    /// SPARSE: only properties whose current value differs from the world's initial value.
    /// Effective value = this map, else `CompiledWorld` initial props (immutable world data).
    pub(crate) props: BTreeMap<String, BTreeMap<String, Value>>,
    pub(crate) mutable_rels: RelStore,
}

/// One transaction's provisional writes, layered over the committed `WorldState`.
/// Cost to open is O(1); cost to commit or discard is proportional to what the step touched.
#[derive(Debug)]
pub(crate) struct Tx {
    pub(crate) step: u64,
    pub(crate) rng_state: u64,
    pub(crate) ended: Option<String>,
    props: BTreeMap<String, BTreeMap<String, Value>>,
    /// Copy-on-write: only relations this transaction touched (full edge set of that relation).
    pub(crate) rels: RelStore,
}

impl Tx {
    pub(crate) fn new(base: &WorldState) -> Self {
        Self {
            step: base.step,
            rng_state: base.rng_state,
            ended: base.ended.clone(),
            props: BTreeMap::new(),
            rels: RelStore::default(),
        }
    }

    /// Read-only view of a value this transaction has written (the write path stays private).
    pub(crate) fn written_prop(&self, entity: &str, prop: &str) -> Option<&Value> {
        self.props.get(entity).and_then(|m| m.get(prop))
    }

    /// Every runtime property write goes through here. Under sparse persistence the slot must be in
    /// the compiler-derived write-set, otherwise the write is refused and the step aborts
    /// atomically. Release-build check; no external metadata is trusted.
    pub(crate) fn write_prop(
        &mut self,
        world: &CompiledWorld,
        entity: &str,
        prop: &str,
        value: Value,
    ) -> Result<(), String> {
        if let Some(ws) = &world.writable {
            let kind = world
                .data
                .entities
                .get(entity)
                .map(|e| e.kind.as_str())
                .ok_or_else(|| format!("write to unknown entity {entity:?}"))?;
            if !ws.allows(kind, prop) {
                return Err(format!(
                    "write to {entity}.{prop} (kind {kind:?}) is outside the compiler-derived write-set"
                ));
            }
        }
        self.props
            .entry(entity.to_owned())
            .or_default()
            .insert(prop.to_owned(), value);
        Ok(())
    }

    fn touch_rel(&mut self, base: &RelStore, def: &RelDef) {
        if !self.rels.edges.contains_key(&def.name) {
            let set = base.edges.get(&def.name).cloned().unwrap_or_default();
            self.rels.edges.insert(def.name.clone(), set);
        }
    }

    pub(crate) fn set_edge(
        &mut self,
        base: &RelStore,
        def: &RelDef,
        from: &str,
        to: &str,
    ) -> Result<(), String> {
        self.touch_rel(base, def);
        self.rels.set_edge(def, from, to)
    }

    pub(crate) fn clear_edge(
        &mut self,
        base: &RelStore,
        def: &RelDef,
        from: &str,
        to: Option<&str>,
    ) {
        self.touch_rel(base, def);
        self.rels.clear_edge(def, from, to);
    }

    pub(crate) fn total_edges(&self, base: &RelStore) -> usize {
        let untouched: usize = base
            .edges
            .iter()
            .filter(|(k, _)| !self.rels.edges.contains_key(*k))
            .map(|(_, v)| v.len())
            .sum();
        untouched + self.rels.total_edges()
    }
}

impl WorldState {
    pub(crate) fn from_compiled(world: &CompiledWorld, seed: u64) -> Self {
        let props = BTreeMap::new();
        let mut mutable_rels = RelStore::default();
        for rel in world.data.relations.values() {
            if rel.mutable {
                mutable_rels.edges.entry(rel.name.clone()).or_default();
            }
        }
        let mut targets = StrictTargets::default();
        for edge in &world.data.initial_mutable_edges {
            if let Some(def) = world.data.relations.get(&edge.rel) {
                let _ = mutable_rels.insert_strict_initial(def, &edge.from, &edge.to, &mut targets);
            }
        }
        Self {
            step: 0,
            rng_seed: seed,
            rng_state: seed,
            ended: None,
            props,
            mutable_rels,
        }
    }

    /// Effective value of a property: session deviation, else the world's immutable initial value.
    pub(crate) fn prop<'a>(
        &'a self,
        world: &'a CompiledWorld,
        entity: &str,
        prop: &str,
    ) -> Option<&'a Value> {
        self.props
            .get(entity)
            .and_then(|m| m.get(prop))
            .or_else(|| {
                world
                    .data
                    .entities
                    .get(entity)
                    .and_then(|e| e.initial_props.get(prop))
            })
    }

    /// Full (dense) property view: every entity, every property, in canonical order.
    pub(crate) fn effective_props(
        &self,
        world: &CompiledWorld,
    ) -> BTreeMap<String, BTreeMap<String, Value>> {
        world
            .data
            .entities
            .iter()
            .map(|(eid, edef)| {
                let m = edef
                    .initial_props
                    .iter()
                    .map(|(p, base)| {
                        let v = self.props.get(eid).and_then(|m| m.get(p)).unwrap_or(base);
                        (p.clone(), v.clone())
                    })
                    .collect();
                (eid.clone(), m)
            })
            .collect()
    }

    /// Canonical sparse form of a dense property map: drop every value equal to the initial one.
    pub(crate) fn sparse_from_full(
        world: &CompiledWorld,
        full: BTreeMap<String, BTreeMap<String, Value>>,
    ) -> BTreeMap<String, BTreeMap<String, Value>> {
        let mut out = BTreeMap::new();
        for (eid, m) in full {
            let Some(edef) = world.data.entities.get(&eid) else {
                continue;
            };
            let kept: BTreeMap<String, Value> = m
                .into_iter()
                .filter(|(p, v)| edef.initial_props.get(p) != Some(v))
                .collect();
            if !kept.is_empty() {
                out.insert(eid, kept);
            }
        }
        out
    }

    /// Commit a transaction. Keeps the sparse form canonical (a write equal to the initial
    /// value removes the deviation), so equal effective states always have equal storage.
    pub(crate) fn commit(&mut self, world: &CompiledWorld, tx: Tx) {
        self.step = tx.step;
        self.rng_state = tx.rng_state;
        self.ended = tx.ended;
        for (eid, writes) in tx.props {
            let base = world.data.entities.get(&eid).map(|e| &e.initial_props);
            for (p, v) in writes {
                if base.and_then(|b| b.get(&p)) == Some(&v) {
                    if let Some(m) = self.props.get_mut(&eid) {
                        m.remove(&p);
                        if m.is_empty() {
                            self.props.remove(&eid);
                        }
                    }
                } else {
                    self.props.entry(eid.clone()).or_default().insert(p, v);
                }
            }
        }
        for (name, set) in tx.rels.edges {
            self.mutable_rels.edges.insert(name, set);
        }
    }
}

/// Shared execution budget enforced across eligibility, rules, triggers, and endings.
#[derive(Debug, Clone)]
pub(crate) struct StepBudget {
    pub(crate) predicate_evals: usize,
    pub(crate) max_predicate_evals: usize,
    pub(crate) max_predicate_depth: usize,
    pub(crate) effect_steps: usize,
    pub(crate) max_effect_steps: usize,
    pub(crate) rng_samples: usize,
    pub(crate) max_rng_samples: usize,
    pub(crate) media_cues: usize,
    pub(crate) max_media_cues: usize,
    pub(crate) narrative_bytes: usize,
    pub(crate) max_narrative_bytes: usize,
}

impl StepBudget {
    pub(crate) fn from_world(world: &CompiledWorld) -> Self {
        let l = &world.limits;
        Self {
            predicate_evals: 0,
            max_predicate_evals: l.max_predicate_evals_step,
            max_predicate_depth: l.max_predicate_depth,
            effect_steps: 0,
            max_effect_steps: l.max_effect_steps,
            rng_samples: 0,
            max_rng_samples: l.max_rng_samples_step,
            media_cues: 0,
            max_media_cues: l.max_media_cues_step,
            narrative_bytes: 0,
            max_narrative_bytes: l.max_narrative_bytes,
        }
    }

    pub(crate) fn tick_pred(&mut self) -> Result<(), String> {
        self.predicate_evals += 1;
        if self.predicate_evals > self.max_predicate_evals {
            return Err(format!(
                "predicate evaluation budget ({}) exceeded",
                self.max_predicate_evals
            ));
        }
        Ok(())
    }

    pub(crate) fn tick_effect(&mut self) -> Result<(), String> {
        self.effect_steps += 1;
        if self.effect_steps > self.max_effect_steps {
            return Err(format!(
                "effect step budget ({}) exceeded",
                self.max_effect_steps
            ));
        }
        Ok(())
    }

    pub(crate) fn tick_rng_sample(&mut self) -> Result<(), String> {
        self.rng_samples += 1;
        if self.rng_samples > self.max_rng_samples {
            return Err(format!(
                "RNG sample budget ({}) exceeded",
                self.max_rng_samples
            ));
        }
        Ok(())
    }

    pub(crate) fn tick_media_cue(&mut self) -> Result<(), String> {
        self.media_cues += 1;
        if self.media_cues > self.max_media_cues {
            return Err(format!(
                "media cue budget ({}) exceeded",
                self.max_media_cues
            ));
        }
        Ok(())
    }

    pub(crate) fn charge_bytes(&mut self, bytes: usize) -> Result<(), String> {
        self.narrative_bytes = self.narrative_bytes.saturating_add(bytes);
        if self.narrative_bytes > self.max_narrative_bytes {
            return Err(format!(
                "narrative byte budget ({}) exceeded",
                self.max_narrative_bytes
            ));
        }
        Ok(())
    }
}

/// Execution budget enforced across View projection and affordance enumeration.
#[derive(Debug, Clone)]
pub(crate) struct ObserveBudget {
    pub(crate) predicate_evals: usize,
    pub(crate) max_predicate_evals: usize,
    pub(crate) max_predicate_depth: usize,
    pub(crate) output_bytes: usize,
    pub(crate) max_output_bytes: usize,
    pub(crate) max_candidates_per_action: usize,
    pub(crate) max_affordances_total: usize,
}

impl ObserveBudget {
    pub(crate) fn from_world(world: &CompiledWorld) -> Self {
        let l = &world.limits;
        Self {
            predicate_evals: 0,
            max_predicate_evals: l.max_predicate_evals_observe,
            max_predicate_depth: l.max_predicate_depth,
            output_bytes: 0,
            max_output_bytes: l.max_observe_bytes,
            max_candidates_per_action: l.max_candidates_per_action,
            max_affordances_total: l.max_affordances_total,
        }
    }

    pub(crate) fn tick_pred(&mut self) -> Result<(), ObserveError> {
        self.predicate_evals += 1;
        if self.predicate_evals > self.max_predicate_evals {
            return Err(ObserveError::BudgetExceeded(format!(
                "observation predicate budget ({}) exceeded",
                self.max_predicate_evals
            )));
        }
        Ok(())
    }

    /// Charge `n` predicate evaluations at once. Identical to `n` calls of `tick_pred`: the same
    /// error (same message) is returned if and only if the running total would pass the limit.
    pub(crate) fn tick_pred_n(&mut self, n: usize) -> Result<(), ObserveError> {
        self.predicate_evals = self.predicate_evals.saturating_add(n);
        if self.predicate_evals > self.max_predicate_evals {
            return Err(ObserveError::BudgetExceeded(format!(
                "observation predicate budget ({}) exceeded",
                self.max_predicate_evals
            )));
        }
        Ok(())
    }

    pub(crate) fn charge_bytes(&mut self, bytes: usize) -> Result<(), ObserveError> {
        self.output_bytes = self.output_bytes.saturating_add(bytes);
        if self.output_bytes > self.max_output_bytes {
            return Err(ObserveError::BudgetExceeded(format!(
                "observation byte budget ({}) exceeded",
                self.max_output_bytes
            )));
        }
        Ok(())
    }
}
