//! Deterministic, bounded, transactional ThinkBrain R1a runtime engine.

use crate::model::{
    BoundPolicy, Condition, Effect, ExitState, FlagValue, Limits, MAX_COMMAND_LENGTH, StoryV2,
};
use crate::rng::DecimalU64;
use crate::state::{
    Action, EngineError, GameState, ObservationError, ObservationSnapshot, ObservationView,
    ObservedExit, ObservedSection, TurnResult,
};

struct Budget {
    eval_steps: usize,
    effect_steps: usize,
    max_eval: usize,
    max_effect: usize,
}

impl Budget {
    fn new(limits: &Limits) -> Self {
        Self {
            eval_steps: 0,
            effect_steps: 0,
            max_eval: limits.max_eval_steps_per_turn,
            max_effect: limits.max_effect_steps_per_turn,
        }
    }

    fn tick_eval(&mut self) -> Result<(), EngineError> {
        self.eval_steps += 1;
        if self.eval_steps > self.max_eval {
            return Err(EngineError::EvaluationBudgetExceeded);
        }
        Ok(())
    }

    fn tick_effect(&mut self) -> Result<(), EngineError> {
        self.effect_steps += 1;
        if self.effect_steps > self.max_effect {
            return Err(EngineError::EffectBudgetExceeded);
        }
        Ok(())
    }
}

enum EffectFailure {
    Rejected(String),
    Fatal(EngineError),
}

impl From<EngineError> for EffectFailure {
    fn from(e: EngineError) -> Self {
        Self::Fatal(e)
    }
}

/// Normalise noun phrases by trimming, lowercasing, collapsing spaces, and dropping leading articles.
pub fn normalise_noun(raw: &str) -> String {
    let joined: String = raw
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    for article in ["the ", "a ", "an "] {
        if let Some(rest) = joined.strip_prefix(article) {
            return rest.trim().to_owned();
        }
    }
    joined
}

fn normalise_direction(token: &str) -> Option<&'static str> {
    match token.trim().to_lowercase().as_str() {
        "n" | "north" => Some("north"),
        "s" | "south" => Some("south"),
        "e" | "east" => Some("east"),
        "w" | "west" => Some("west"),
        "u" | "up" => Some("up"),
        "d" | "down" => Some("down"),
        "in" | "inside" => Some("in"),
        "out" | "outside" => Some("out"),
        _ => None,
    }
}

/// Parse raw player text into a typed [`Action`], converging with structured UI actions.
pub fn parse_command(raw: &str) -> Option<Action> {
    let clean: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        return None;
    }
    let lower = clean.to_lowercase();
    let mut parts = lower.splitn(2, ' ');
    let first = parts.next().unwrap_or("");
    let rest = parts.next().map(str::trim).filter(|s| !s.is_empty());

    if rest.is_none()
        && let Some(dir) = normalise_direction(first)
    {
        return Some(Action::Move {
            direction: dir.to_owned(),
        });
    }

    match first {
        "look" | "l" => match rest {
            None => Some(Action::Look),
            Some(tgt) => {
                let cleaned = tgt.strip_prefix("at ").unwrap_or(tgt).trim();
                Some(Action::Inspect {
                    target: cleaned.to_owned(),
                })
            }
        },
        "inspect" | "examine" | "x" => Some(Action::Inspect {
            target: rest.unwrap_or("").to_owned(),
        }),
        "inventory" | "inv" | "i" if rest.is_none() => Some(Action::Inventory),
        "help" | "?" if rest.is_none() => Some(Action::Help),
        "go" | "move" | "walk" => {
            let dir = rest
                .map(|r| normalise_direction(r).unwrap_or(r).to_owned())
                .unwrap_or_default();
            Some(Action::Move { direction: dir })
        }
        "take" | "get" => Some(Action::Take {
            target: rest.unwrap_or("").to_owned(),
        }),
        "pick" if rest.is_some_and(|r| r.starts_with("up ")) => Some(Action::Take {
            target: rest
                .unwrap_or("")
                .trim_start_matches("up ")
                .trim()
                .to_owned(),
        }),
        "drop" => Some(Action::Drop {
            target: rest.unwrap_or("").to_owned(),
        }),
        _ => Some(Action::CustomVerb {
            raw: lower.clone(),
            verb: first.to_owned(),
            target: rest.map(str::to_owned),
        }),
    }
}

/// Core deterministic R1a runtime engine.
pub struct Engine {
    story: StoryV2,
    state: GameState,
    limits: Limits,
}

impl Engine {
    pub fn new(story: StoryV2, seed: u64) -> Self {
        let state = GameState::from_story(&story, seed);
        Self {
            story,
            state,
            limits: Limits::default(),
        }
    }

    pub fn with_limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    pub fn story(&self) -> &StoryV2 {
        &self.story
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// Start the adventure (emits opening lines once on turn 0 + initial room description).
    pub fn start(&mut self) -> TurnResult {
        if self.state.ended {
            return self.ended_result();
        }
        let mut lines = Vec::new();
        let room_lines = self.describe_room(&self.state.current_room);
        lines.extend(room_lines);
        if self.state.turn == 0
            && self.state.current_room == self.story.start_room
            && !self.state.opening_shown
        {
            self.state.opening_shown = true;
            lines.extend(self.story.opening_lines.clone());
        }
        self.turn_result(lines)
    }

    /// Execute a raw textual command by parsing it into an [`Action`] and calling [`Self::execute`].
    pub fn command(&mut self, text: &str) -> Result<TurnResult, EngineError> {
        if self.state.ended {
            return Ok(self.ended_result());
        }
        if text.chars().count() > MAX_COMMAND_LENGTH {
            return Ok(self.turn_result(vec!["That command is too long.".to_owned()]));
        }
        let Some(action) = parse_command(text) else {
            return Ok(self.turn_result(vec!["You hesitate.".to_owned()]));
        };
        self.execute(action)
    }

    /// Execute any typed [`Action`] inside a full-turn atomic transaction.
    pub fn execute(&mut self, action: Action) -> Result<TurnResult, EngineError> {
        if self.state.ended {
            return Ok(self.ended_result());
        }

        let pre_turn = self.state.clone();
        self.state.turn += 1;
        let mut budget = Budget::new(&self.limits);

        match self.dispatch_action(action, &mut budget) {
            Ok(lines) => Ok(self.turn_result(lines)),
            Err(EffectFailure::Rejected(msg)) => {
                // Normal gameplay rejection rolls back state mutations while advancing turn
                let new_turn = self.state.turn;
                self.state = pre_turn;
                self.state.turn = new_turn;
                Ok(self.turn_result(vec![msg]))
            }
            Err(EffectFailure::Fatal(err)) => {
                // Safety/budget error rolls back the entire turn including turn & RNG
                self.state = pre_turn;
                Err(err)
            }
        }
    }

    /// Pure, compile-time read-only discovery-filtered observation snapshot (zero turns).
    pub fn observe(&self) -> ObservationSnapshot {
        let room_id = &self.state.current_room;
        let room = &self.story.rooms[room_id];
        let mut budget = Budget::new(&self.limits);
        let exits = self.project_exits(room_id, &mut budget);

        let visible_items: Vec<String> = self
            .state
            .room_items
            .get(room_id)
            .map(|ids| {
                ids.iter()
                    .map(|id| self.story.items[id].name.clone())
                    .collect()
            })
            .unwrap_or_default();
        let inventory: Vec<String> = self
            .state
            .inventory
            .iter()
            .map(|id| self.story.items[id].name.clone())
            .collect();

        let mut actions = vec![Action::Look, Action::Inventory, Action::Help];
        for ex in &exits {
            if ex.traversable {
                actions.push(Action::Move {
                    direction: ex.id.clone(),
                });
            }
        }
        if let Some(ids) = self.state.room_items.get(room_id) {
            for iid in ids {
                if self.story.items[iid].takeable {
                    actions.push(Action::Take {
                        target: self.story.items[iid].name.clone(),
                    });
                }
            }
        }

        let mut commands = vec![
            "look (l)".to_owned(),
            "inspect <target> / look at <target>".to_owned(),
            "take <item> / drop <item>".to_owned(),
            "inventory (i)".to_owned(),
            "go <exit>".to_owned(),
            "help".to_owned(),
        ];
        for v in self.story.verbs.values() {
            if let Some(ref syn) = v.help_syntax {
                commands.push(syn.clone());
            }
        }

        ObservationSnapshot {
            room_id: room_id.clone(),
            room_name: room.name.clone(),
            turn: self.state.turn,
            ended: self.state.ended,
            ending_id: self.state.ending_id.clone(),
            rng_seed: DecimalU64(self.state.rng_seed),
            rng_state: DecimalU64(self.state.rng_state),
            description_lines: vec![room.name.clone(), room.description.clone()],
            exits,
            visible_items,
            inventory,
            available_views: self.list_views(),
            available_commands: commands,
            available_actions: actions,
        }
    }

    /// Return currently available read-only observation view IDs.
    pub fn list_views(&self) -> Vec<String> {
        vec![
            "status".to_owned(),
            "help".to_owned(),
            "inventory".to_owned(),
        ]
    }

    /// Render a bounded, immutable read-only view without advancing turns or mutating state.
    pub fn render_view(&self, view_id: &str) -> Result<ObservationView, ObservationError> {
        let max_lines = self.limits.max_view_lines;
        let snap = self.observe();
        match view_id {
            "status" => {
                let exits_str = if snap.exits.is_empty() {
                    "none".to_owned()
                } else {
                    snap.exits
                        .iter()
                        .map(|e| e.label.as_str())
                        .collect::<Vec<_>>()
                        .join("; ")
                };
                let mut lines = vec![
                    format!("{} (Turn {})", snap.room_name, snap.turn),
                    format!("Exits: {exits_str}"),
                ];
                for (rid, spec) in &self.story.resources {
                    let val = self
                        .state
                        .resources
                        .get(rid)
                        .copied()
                        .unwrap_or(spec.initial);
                    let unit = spec
                        .unit
                        .as_deref()
                        .map(|u| format!(" {u}"))
                        .unwrap_or_default();
                    lines.push(format!(
                        "{}: {val}/{}{unit}",
                        spec.display_name, spec.max_value
                    ));
                }
                if snap.ended {
                    lines.push(format!(
                        "Status: Ended ({})",
                        snap.ending_id.as_deref().unwrap_or("complete")
                    ));
                }
                lines.truncate(max_lines);
                Ok(ObservationView {
                    view_id: "status".to_owned(),
                    title: snap.room_name,
                    kind: "status".to_owned(),
                    lines,
                    sections: vec![
                        ObservedSection {
                            title: "Exits".to_owned(),
                            entries: if snap.exits.is_empty() {
                                vec!["(no visible exits)".to_owned()]
                            } else {
                                snap.exits.iter().map(|e| e.label.clone()).collect()
                            },
                        },
                        ObservedSection {
                            title: "Visible Here".to_owned(),
                            entries: if snap.visible_items.is_empty() {
                                vec!["(nothing)".to_owned()]
                            } else {
                                snap.visible_items
                            },
                        },
                    ],
                })
            }
            "inventory" => {
                let lines = if snap.inventory.is_empty() {
                    vec!["You are carrying nothing.".to_owned()]
                } else {
                    snap.inventory.iter().take(max_lines).cloned().collect()
                };
                Ok(ObservationView {
                    view_id: "inventory".to_owned(),
                    title: "Inventory".to_owned(),
                    kind: "inventory".to_owned(),
                    lines,
                    sections: vec![ObservedSection {
                        title: "Carrying".to_owned(),
                        entries: if snap.inventory.is_empty() {
                            vec!["(empty)".to_owned()]
                        } else {
                            snap.inventory.into_iter().take(max_lines).collect()
                        },
                    }],
                })
            }
            "help" => {
                let mut lines = vec![format!("Help — {}", snap.room_name)];
                let exits_str = if snap.exits.is_empty() {
                    "none".to_owned()
                } else {
                    snap.exits
                        .iter()
                        .map(|e| e.label.as_str())
                        .collect::<Vec<_>>()
                        .join("; ")
                };
                lines.push(format!("Exits: {exits_str}"));
                lines.push(format!("Commands: {}", snap.available_commands.join(" | ")));
                lines.truncate(max_lines);
                Ok(ObservationView {
                    view_id: "help".to_owned(),
                    title: format!("Help — {}", snap.room_name),
                    kind: "panel".to_owned(),
                    lines,
                    sections: vec![ObservedSection {
                        title: "Commands".to_owned(),
                        entries: snap
                            .available_commands
                            .into_iter()
                            .take(max_lines)
                            .collect(),
                    }],
                })
            }
            other => Err(ObservationError::UnknownView(other.to_owned())),
        }
    }

    fn turn_result(&self, lines: Vec<String>) -> TurnResult {
        TurnResult {
            lines,
            ended: self.state.ended,
            ending_id: self.state.ending_id.clone(),
            turn: self.state.turn,
            rng_state: DecimalU64(self.state.rng_state),
        }
    }

    fn ended_result(&self) -> TurnResult {
        let lines = if !self.story.ended_lines.is_empty() {
            self.story.ended_lines.clone()
        } else {
            vec!["The adventure has ended.".to_owned()]
        };
        self.turn_result(lines)
    }

    fn describe_room(&self, room_id: &str) -> Vec<String> {
        let room = &self.story.rooms[room_id];
        let mut lines = vec![room.name.clone(), room.description.clone()];
        if let Some(ids) = self.state.room_items.get(room_id) {
            for iid in ids {
                lines.push(format!("You see: {}.", self.story.items[iid].name));
            }
        }
        lines
    }

    fn project_exits(&self, room_id: &str, budget: &mut Budget) -> Vec<ObservedExit> {
        let room = &self.story.rooms[room_id];
        let mut out = Vec::new();
        for (eid, ex) in &room.exits {
            let st = self.state.exit_state(room_id, eid);
            if st == ExitState::Hidden {
                continue;
            }
            let visited = self.state.visited_rooms.contains(&ex.to);
            let dest_name = if visited {
                Some(self.story.rooms[&ex.to].name.clone())
            } else {
                None
            };
            let (eff_state, traversable, blocked_reason) = match st {
                ExitState::Locked => (
                    "locked",
                    false,
                    Some(
                        ex.blocked_text
                            .clone()
                            .unwrap_or_else(|| "That way is locked.".to_owned()),
                    ),
                ),
                ExitState::Disabled => (
                    "disabled",
                    false,
                    Some(
                        ex.blocked_text
                            .clone()
                            .unwrap_or_else(|| "That way is currently unavailable.".to_owned()),
                    ),
                ),
                ExitState::Open => {
                    if let Some(ref cond) = ex.when {
                        let ok = self.eval_condition(cond, None, budget).unwrap_or(false);
                        if !ok {
                            (
                                "blocked",
                                false,
                                Some(ex.blocked_text.clone().unwrap_or_else(|| {
                                    "You cannot go that way right now.".to_owned()
                                })),
                            )
                        } else {
                            ("open", true, None)
                        }
                    } else {
                        ("open", true, None)
                    }
                }
                ExitState::Hidden => continue,
            };
            let mut label = match &dest_name {
                Some(name) => format!("{eid} -> {name}"),
                None => eid.clone(),
            };
            match eff_state {
                "locked" => label.push_str(" [locked]"),
                "disabled" => label.push_str(" [closed]"),
                "blocked" => label.push_str(" [blocked]"),
                _ => {}
            }
            out.push(ObservedExit {
                id: eid.clone(),
                label,
                destination_id: if visited { Some(ex.to.clone()) } else { None },
                destination_name: dest_name,
                state: eff_state.to_owned(),
                traversable,
                blocked_reason,
            });
        }
        out
    }

    fn dispatch_action(
        &mut self,
        action: Action,
        budget: &mut Budget,
    ) -> Result<Vec<String>, EffectFailure> {
        match action {
            Action::Look => Ok(self.describe_room(&self.state.current_room)),
            Action::Inventory => {
                if self.state.inventory.is_empty() {
                    Ok(vec!["You are carrying nothing.".to_owned()])
                } else {
                    let names: Vec<&str> = self
                        .state
                        .inventory
                        .iter()
                        .map(|id| self.story.items[id].name.as_str())
                        .collect();
                    Ok(vec![format!("You are carrying: {}.", names.join(", "))])
                }
            }
            Action::Help => Ok(self
                .render_view("help")
                .map(|v| v.lines)
                .unwrap_or_default()),
            Action::Move { direction } => self.handle_move(&direction, budget),
            Action::Inspect { target } => Ok(self.handle_inspect(&target)),
            Action::Take { target } => Ok(self.handle_take(&target)),
            Action::Drop { target } => Ok(self.handle_drop(&target)),
            Action::CustomVerb { raw, verb, target } => {
                self.handle_custom_verb(&raw, &verb, target.as_deref(), budget)
            }
        }
    }

    fn handle_move(
        &mut self,
        dir: &str,
        budget: &mut Budget,
    ) -> Result<Vec<String>, EffectFailure> {
        let room_id = self.state.current_room.clone();
        let Some(ex) = self.story.rooms[&room_id].exits.get(dir).cloned() else {
            return Ok(vec!["You cannot go that way.".to_owned()]);
        };
        let st = self.state.exit_state(&room_id, dir);
        match st {
            ExitState::Hidden => return Ok(vec!["You cannot go that way.".to_owned()]),
            ExitState::Locked => {
                return Ok(vec![
                    ex.blocked_text
                        .unwrap_or_else(|| "That way is locked.".to_owned()),
                ]);
            }
            ExitState::Disabled => {
                return Ok(vec![ex.blocked_text.unwrap_or_else(|| {
                    "That way is currently unavailable.".to_owned()
                })]);
            }
            ExitState::Open => {}
        }
        if let Some(ref cond) = ex.when
            && !self.eval_condition(cond, None, budget)?
        {
            return Ok(vec![ex.blocked_text.unwrap_or_else(|| {
                "You cannot go that way right now.".to_owned()
            })]);
        }
        self.state.current_room = ex.to.clone();
        self.state.visited_rooms.insert(ex.to.clone());
        Ok(self.describe_room(&ex.to))
    }

    fn match_items(&self, query: &str, candidate_ids: &[String]) -> Vec<String> {
        let norm = normalise_noun(query);
        candidate_ids
            .iter()
            .filter(|iid| {
                let spec = &self.story.items[*iid];
                normalise_noun(&spec.name) == norm
                    || normalise_noun(&spec.id) == norm
                    || spec.aliases.iter().any(|a| normalise_noun(a) == norm)
            })
            .cloned()
            .collect()
    }

    fn handle_inspect(&self, target: &str) -> Vec<String> {
        if target.trim().is_empty() {
            return vec!["Inspect what?".to_owned()];
        }
        let room_id = &self.state.current_room;
        let mut pool = self
            .state
            .room_items
            .get(room_id)
            .cloned()
            .unwrap_or_default();
        pool.extend(self.state.inventory.clone());
        let matches = self.match_items(target, &pool);
        if matches.len() == 1 {
            return vec![self.story.items[&matches[0]].description.clone()];
        }
        if matches.len() > 1 {
            let opts: Vec<&str> = matches
                .iter()
                .map(|id| self.story.items[id].name.as_str())
                .collect();
            return vec![format!(
                "Which {} do you mean: {}?",
                normalise_noun(target),
                opts.join(" or ")
            )];
        }
        let norm = normalise_noun(target);
        let room = &self.story.rooms[room_id];
        if let Some(desc) = room.targets.get(&norm) {
            return vec![desc.clone()];
        }
        if let Some(canon) = room.target_aliases.get(&norm)
            && let Some(desc) = room.targets.get(canon)
        {
            return vec![desc.clone()];
        }
        vec![format!(
            "You see nothing special about {}.",
            normalise_noun(target)
        )]
    }

    fn handle_take(&mut self, target: &str) -> Vec<String> {
        if target.trim().is_empty() {
            return vec!["Take what?".to_owned()];
        }
        let room_id = self.state.current_room.clone();
        let room_list = self
            .state
            .room_items
            .get(&room_id)
            .cloned()
            .unwrap_or_default();
        let matches = self.match_items(target, &room_list);
        if matches.is_empty() {
            if !self.match_items(target, &self.state.inventory).is_empty() {
                return vec!["You are already carrying that.".to_owned()];
            }
            return vec![format!("There is no {} here.", normalise_noun(target))];
        }
        if matches.len() > 1 {
            let opts: Vec<&str> = matches
                .iter()
                .map(|id| self.story.items[id].name.as_str())
                .collect();
            return vec![format!(
                "Which {} do you mean: {}?",
                normalise_noun(target),
                opts.join(" or ")
            )];
        }
        let iid = &matches[0];
        if !self.story.items[iid].takeable {
            return vec![format!(
                "You cannot take the {}.",
                self.story.items[iid].name
            )];
        }
        if let Some(list) = self.state.room_items.get_mut(&room_id) {
            list.retain(|x| x != iid);
        }
        self.state.inventory.push(iid.clone());
        vec![format!("You take the {}.", self.story.items[iid].name)]
    }

    fn handle_drop(&mut self, target: &str) -> Vec<String> {
        if target.trim().is_empty() {
            return vec!["Drop what?".to_owned()];
        }
        let matches = self.match_items(target, &self.state.inventory);
        if matches.is_empty() {
            return vec![format!("You are not carrying {}.", normalise_noun(target))];
        }
        if matches.len() > 1 {
            let opts: Vec<&str> = matches
                .iter()
                .map(|id| self.story.items[id].name.as_str())
                .collect();
            return vec![format!(
                "Which {} do you mean: {}?",
                normalise_noun(target),
                opts.join(" or ")
            )];
        }
        let iid = &matches[0];
        self.state.inventory.retain(|x| x != iid);
        self.state
            .room_items
            .entry(self.state.current_room.clone())
            .or_default()
            .push(iid.clone());
        vec![format!("You drop the {}.", self.story.items[iid].name)]
    }

    fn handle_custom_verb(
        &mut self,
        raw: &str,
        _verb: &str,
        _target: Option<&str>,
        budget: &mut Budget,
    ) -> Result<Vec<String>, EffectFailure> {
        // Match longest verb alias first for deterministic multiword dispatch
        let mut candidates: Vec<(&str, &str)> = Vec::new();
        for (vid, spec) in &self.story.verbs {
            for al in &spec.aliases {
                candidates.push((al.as_str(), vid.as_str()));
            }
        }
        candidates.sort_by(|a, b| {
            b.0.split_whitespace()
                .count()
                .cmp(&a.0.split_whitespace().count())
                .then_with(|| b.0.len().cmp(&a.0.len()))
                .then_with(|| a.0.cmp(b.0))
        });

        let mut matched: Option<(&str, Option<String>)> = None;
        for (alias, vid) in candidates {
            if raw == alias {
                matched = Some((vid, None));
                break;
            }
            if let Some(rem) = raw.strip_prefix(alias).and_then(|r| r.strip_prefix(' ')) {
                matched = Some((vid, Some(rem.trim().to_owned())));
                break;
            }
        }

        let Some((vid, arg)) = matched else {
            return Ok(vec!["You don't know how to do that.".to_owned()]);
        };
        let spec = self.story.verbs[vid].clone();
        let wanted_arity: u8 = if arg.is_some() { 1 } else { 0 };
        let Some(pat) = spec.patterns.iter().find(|p| p.arity == wanted_arity) else {
            return Ok(if !spec.default_lines.is_empty() {
                spec.default_lines
            } else {
                vec!["That doesn't seem to work like that.".to_owned()]
            });
        };

        let resolved_direct: Option<(String, String)> = if let Some(ref raw_arg) = arg {
            let norm = normalise_noun(raw_arg);
            if let Some(canon_topic) = pat
                .direct_topics
                .get(raw_arg)
                .or_else(|| pat.direct_topics.get(&norm))
            {
                Some(("topic".to_owned(), canon_topic.clone()))
            } else {
                let mut pool = self.state.inventory.clone();
                if let Some(ri) = self.state.room_items.get(&self.state.current_room) {
                    pool.extend(ri.clone());
                }
                let im = self.match_items(raw_arg, &pool);
                if im.len() == 1 {
                    Some(("item".to_owned(), im[0].clone()))
                } else {
                    None
                }
            }
        } else {
            None
        };

        for rule in &spec.rules {
            let cond_ok = match &rule.when {
                None => true,
                Some(c) => self.eval_condition(c, resolved_direct.as_ref(), budget)?,
            };
            if cond_ok {
                let mut out_lines = rule.lines.clone();
                let eff_lines = self.apply_effects(&rule.effects, budget)?;
                out_lines.extend(eff_lines);
                return Ok(out_lines);
            }
        }

        Ok(if !spec.default_lines.is_empty() {
            spec.default_lines
        } else {
            vec!["Nothing happens.".to_owned()]
        })
    }

    fn eval_condition(
        &self,
        cond: &Condition,
        direct: Option<&(String, String)>,
        budget: &mut Budget,
    ) -> Result<bool, EngineError> {
        budget.tick_eval()?;
        Ok(match cond {
            Condition::All(children) => {
                for ch in children {
                    if !self.eval_condition(ch, direct, budget)? {
                        return Ok(false);
                    }
                }
                true
            }
            Condition::Any(children) => {
                for ch in children {
                    if self.eval_condition(ch, direct, budget)? {
                        return Ok(true);
                    }
                }
                false
            }
            Condition::Not(inner) => !self.eval_condition(inner, direct, budget)?,
            Condition::InRoom(r) => self.state.current_room == *r,
            Condition::VisitedRoom(r) => self.state.visited_rooms.contains(r),
            Condition::HasItem(i) => self.state.inventory.contains(i),
            Condition::ItemInRoom { item, room } => {
                let target = if room == "$current" {
                    &self.state.current_room
                } else {
                    room
                };
                self.state
                    .room_items
                    .get(target)
                    .is_some_and(|list| list.contains(item))
            }
            Condition::ItemAbsent(i) => {
                !self.state.inventory.contains(i)
                    && !self.state.room_items.values().any(|l| l.contains(i))
            }
            Condition::FlagIs { flag, value } => self.state.flags.get(flag) == Some(value),
            Condition::FlagCmp { flag, cmp, value } => match self.state.flags.get(flag) {
                Some(FlagValue::Int(actual)) => cmp.eval(*actual, *value),
                _ => false,
            },
            Condition::TurnCmp { cmp, value } => cmp.eval(self.state.turn as i64, *value),
            Condition::ResourceCmp {
                resource,
                cmp,
                value,
            } => {
                let actual = self
                    .state
                    .resources
                    .get(resource)
                    .copied()
                    .unwrap_or_else(|| self.story.resources[resource].initial);
                cmp.eval(actual, *value)
            }
            Condition::ExitStateIs { room, exit, state } => {
                self.state.exit_state(room, exit) == *state
            }
            Condition::DirectIs { kind, id } => {
                direct.is_some_and(|(dk, di)| dk == kind && di == id)
            }
        })
    }

    fn apply_effects(
        &mut self,
        effects: &[Effect],
        budget: &mut Budget,
    ) -> Result<Vec<String>, EffectFailure> {
        let mut lines = Vec::new();
        for eff in effects {
            budget.tick_effect()?;
            match eff {
                Effect::SetFlag { flag, value } => {
                    self.state.flags.insert(flag.clone(), value.clone());
                }
                Effect::IncFlag { flag, delta } => {
                    let cur = match self.state.flags.get(flag) {
                        Some(FlagValue::Int(v)) => *v,
                        _ => 0,
                    };
                    self.state
                        .flags
                        .insert(flag.clone(), FlagValue::Int(cur.saturating_add(*delta)));
                }
                Effect::GiveItem(iid) => {
                    for list in self.state.room_items.values_mut() {
                        list.retain(|x| x != iid);
                    }
                    if !self.state.inventory.contains(iid) {
                        self.state.inventory.push(iid.clone());
                    }
                }
                Effect::RemoveItem(iid) => {
                    self.state.inventory.retain(|x| x != iid);
                    for list in self.state.room_items.values_mut() {
                        list.retain(|x| x != iid);
                    }
                }
                Effect::PlaceItem { item, room } => {
                    self.state.inventory.retain(|x| x != item);
                    for list in self.state.room_items.values_mut() {
                        list.retain(|x| x != item);
                    }
                    let target = if room == "$current" {
                        self.state.current_room.clone()
                    } else {
                        room.clone()
                    };
                    self.state
                        .room_items
                        .entry(target)
                        .or_default()
                        .push(item.clone());
                }
                Effect::MovePlayer { room, describe } => {
                    self.state.current_room = room.clone();
                    self.state.visited_rooms.insert(room.clone());
                    if *describe {
                        lines.extend(self.describe_room(room));
                    }
                }
                Effect::Say(say_lines) => lines.extend(say_lines.clone()),
                Effect::EndGame { ending_id } => {
                    self.state.ended = true;
                    self.state.ending_id = ending_id.clone();
                    if let Some(eid) = ending_id
                        && let Some(ending) = self.story.endings.get(eid)
                    {
                        lines.extend(ending.lines.clone());
                    }
                    break;
                }
                Effect::SetExitState { room, exit, state } => {
                    self.state
                        .exit_states
                        .entry(room.clone())
                        .or_default()
                        .insert(exit.clone(), *state);
                }
                Effect::ModifyResource {
                    resource,
                    delta,
                    overflow,
                    underflow,
                } => {
                    let spec = &self.story.resources[resource];
                    let cur = self
                        .state
                        .resources
                        .get(resource)
                        .copied()
                        .unwrap_or(spec.initial);
                    let nxt = cur.saturating_add(*delta);
                    let ov = overflow.unwrap_or(spec.overflow_policy);
                    let un = underflow.unwrap_or(spec.underflow_policy);
                    let final_val = if nxt > spec.max_value {
                        if ov == BoundPolicy::Reject {
                            return Err(EffectFailure::Rejected(format!(
                                "{} cannot exceed {}.",
                                spec.display_name, spec.max_value
                            )));
                        }
                        spec.max_value
                    } else if nxt < spec.min_value {
                        if un == BoundPolicy::Reject {
                            return Err(EffectFailure::Rejected(format!(
                                "Not enough {}.",
                                spec.display_name
                            )));
                        }
                        spec.min_value
                    } else {
                        nxt
                    };
                    self.state.resources.insert(resource.clone(), final_val);
                }
                Effect::SetResource { resource, value } => {
                    let spec = &self.story.resources[resource];
                    if *value < spec.min_value || *value > spec.max_value {
                        return Err(EffectFailure::Rejected(format!(
                            "{} value {value} is outside [{}, {}].",
                            spec.display_name, spec.min_value, spec.max_value
                        )));
                    }
                    self.state.resources.insert(resource.clone(), *value);
                }
                Effect::Transaction {
                    requires,
                    effects: inner,
                    success_lines,
                    failure_lines,
                } => {
                    let snap = self.state.clone();
                    let mut req_ok = true;
                    for cond in requires {
                        if !self.eval_condition(cond, None, budget)? {
                            req_ok = false;
                            break;
                        }
                    }
                    if !req_ok {
                        if !failure_lines.is_empty() {
                            lines.extend(failure_lines.clone());
                        } else {
                            lines.push("Action requirements not met.".to_owned());
                        }
                        continue;
                    }
                    match self.apply_effects(inner, budget) {
                        Ok(inner_lines) => {
                            lines.extend(inner_lines);
                            lines.extend(success_lines.clone());
                        }
                        Err(EffectFailure::Rejected(reason)) => {
                            self.state = snap;
                            if !failure_lines.is_empty() {
                                lines.extend(failure_lines.clone());
                            } else {
                                lines.push(reason);
                            }
                        }
                        Err(EffectFailure::Fatal(err)) => {
                            self.state = snap;
                            return Err(EffectFailure::Fatal(err));
                        }
                    }
                }
            }
        }
        Ok(lines)
    }
}
