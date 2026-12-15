//! Terminal presentation over the public, player-facing core API.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use thinkbrain_core::{Event, Observation, ObservedSection, Session, StepOutcome, StepOutput};

// Authored text is data, not a terminal control stream. Preserve ordinary
// multiline prose and tabs, but neutralize escape sequences and other controls.
pub(crate) fn plain(text: &str) -> String {
    text.chars()
        .map(|ch| {
            if ch.is_control() && ch != '\n' && ch != '\t' {
                '\u{fffd}'
            } else {
                ch
            }
        })
        .collect()
}

pub(crate) fn observation(out: &mut impl Write, obs: &Observation) -> io::Result<()> {
    writeln!(out, "\n{} | Step {}", plain(&obs.world_id), obs.step.0)?;
    for view in &obs.views {
        writeln!(out, "\n== {} ==", plain(&view.title))?;
        for section in &view.sections {
            match section {
                ObservedSection::Text { title, text } => {
                    if let Some(title) = title {
                        writeln!(out, "{}", plain(title))?;
                    }
                    writeln!(out, "{}", plain(text))?;
                }
                ObservedSection::EntityList { title, items } => {
                    writeln!(out, "{}:", plain(title))?;
                    if items.is_empty() {
                        writeln!(out, "  (none)")?;
                    }
                    for item in items {
                        writeln!(out, "  - {}", plain(&item.label))?;
                    }
                }
                ObservedSection::PropertyList { title, entries } => {
                    writeln!(out, "{}:", plain(title))?;
                    if entries.is_empty() {
                        writeln!(out, "  (none)")?;
                    }
                    for entry in entries {
                        writeln!(out, "  {}: {}", plain(&entry.label), plain(&entry.value))?;
                    }
                }
            }
        }
    }
    if obs.ended.is_some() {
        writeln!(out, "\nThe adventure has ended.")?;
    } else {
        writeln!(out, "\nActions ({}):", obs.affordances.len())?;
        if obs.affordances.is_empty() {
            writeln!(out, "  (none advertised)")?;
        }
        for (index, affordance) in obs.affordances.iter().enumerate() {
            writeln!(out, "  {}. {}", index + 1, plain(&affordance.label))?;
        }
    }
    Ok(())
}

pub(crate) fn outcome(out: &mut impl Write, result: &StepOutcome) -> io::Result<()> {
    outcome_with_refusal_prefix(out, result, "Not completed: ")
}

pub(crate) fn outcome_with_refusal_prefix(
    out: &mut impl Write,
    result: &StepOutcome,
    refusal_prefix: &str,
) -> io::Result<()> {
    match result {
        StepOutcome::Committed { step, .. } => {
            writeln!(out, "\nCommitted step {}.", step.0)?;
            for output in result.ordered_outputs() {
                match output {
                    StepOutput::Narrative { text } => writeln!(out, "{}", plain(&text))?,
                    StepOutput::MediaCue(cue) => {
                        writeln!(out, "[{}] {}", cue.channel.as_str(), plain(&cue.alt_text))?;
                    }
                }
            }
        }
        StepOutcome::Refused(refusal) => {
            writeln!(
                out,
                "\n{}{}",
                plain(refusal_prefix),
                plain(&refusal.message)
            )?;
        }
        StepOutcome::BudgetExceeded { message } => {
            writeln!(out, "\nLimit: {}", plain(message))?;
        }
    }
    Ok(())
}

pub(crate) fn transcript(
    out: &mut impl Write,
    session: &mut Session,
    mut obs: Observation,
    events: Vec<Event>,
) -> io::Result<ExitCode> {
    observation(out, &obs)?;
    for (index, event) in events.into_iter().enumerate() {
        let Event::PlayerAction {
            action_id,
            bindings,
        } = &event;
        let label = obs
            .affordances
            .iter()
            .find(|a| &a.action_id == action_id && &a.bindings == bindings)
            .map_or(action_id.as_str(), |a| a.label.as_str());
        writeln!(out, "\nAttempt {}: {}", index + 1, plain(label))?;
        let was_ended = obs.ended.is_some();
        outcome(out, &session.step(event))?;
        obs = match session.observe() {
            Ok(obs) => obs,
            Err(_) => {
                writeln!(out, "Observation could not be displayed.")?;
                return Ok(ExitCode::FAILURE);
            }
        };
        if !was_ended {
            observation(out, &obs)?;
        }
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn play(
    input: &mut impl BufRead,
    out: &mut impl Write,
    session: &mut Session,
) -> io::Result<ExitCode> {
    loop {
        let obs = match session.observe() {
            Ok(obs) => obs,
            Err(_) => {
                writeln!(out, "Observation could not be displayed.")?;
                return Ok(ExitCode::FAILURE);
            }
        };
        observation(out, &obs)?;
        if obs.ended.is_some() {
            return Ok(ExitCode::SUCCESS);
        }
        if obs.affordances.is_empty() {
            writeln!(
                out,
                "No advertised actions. Use run --events to test explicit attempts."
            )?;
            return Ok(ExitCode::SUCCESS);
        }
        let selected = loop {
            write!(out, "Choose 1-{} or q: ", obs.affordances.len())?;
            out.flush()?;
            let mut line = String::new();
            if input.read_line(&mut line)? == 0 {
                writeln!(out, "\nEnd of input.")?;
                return Ok(ExitCode::SUCCESS);
            }
            let choice = line.trim();
            if choice.eq_ignore_ascii_case("q") || choice.eq_ignore_ascii_case("quit") {
                writeln!(out, "Leaving the adventure.")?;
                return Ok(ExitCode::SUCCESS);
            }
            if let Ok(number) = choice.parse::<usize>()
                && let Some(index) = number.checked_sub(1)
                && let Some(affordance) = obs.affordances.get(index)
            {
                break affordance;
            }
            writeln!(out, "Invalid choice. Enter an advertised number or q.")?;
        };
        let event = Event::PlayerAction {
            action_id: selected.action_id.clone(),
            bindings: selected.bindings.clone(),
        };
        outcome(out, &session.step(event))?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use thinkbrain_core::{DecimalU64, ObservedEntityItem, ObservedPropertyEntry, ObservedView};

    #[test]
    fn complete_sections_render_without_raw_ids_or_terminal_controls() {
        let obs = Observation {
            world_id: "test_world".into(),
            step: DecimalU64(0),
            ended: None,
            affordances: vec![],
            views: vec![ObservedView {
                id: "hidden_view_id".into(),
                title: "Inspection".into(),
                sections: vec![
                    ObservedSection::Text {
                        title: Some("Brief".into()),
                        text: "Line one\nLine two\u{1b}[2J".into(),
                    },
                    ObservedSection::EntityList {
                        title: "Objects".into(),
                        items: vec![ObservedEntityItem {
                            entity_id: "internal_item_id".into(),
                            label: "Brass key".into(),
                        }],
                    },
                    ObservedSection::PropertyList {
                        title: "Status".into(),
                        entries: vec![ObservedPropertyEntry {
                            label: "Power".into(),
                            value: "5".into(),
                        }],
                    },
                ],
            }],
        };
        let mut output = Vec::new();
        observation(&mut output, &obs).unwrap();
        let text = String::from_utf8(output).unwrap();
        assert!(text.contains("Brief\nLine one\nLine two"));
        assert!(text.contains("Objects:\n  - Brass key"));
        assert!(text.contains("Status:\n  Power: 5"));
        assert!(!text.contains("hidden_view_id"));
        assert!(!text.contains("internal_item_id"));
        assert!(!text.contains('\u{1b}'));
    }
}
