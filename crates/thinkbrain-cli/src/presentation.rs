//! Terminal presentation over the public, player-facing core API.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use thinkbrain_core::{Event, Observation, ObservedSection, Session, StepOutcome, StepOutput};

// Authored text is data, not a terminal control stream. Preserve ordinary
// multiline prose and tabs, but neutralize escape sequences and other controls.
fn plain(text: &str) -> String {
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

fn outcome(out: &mut impl Write, result: &StepOutcome) -> io::Result<()> {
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
            writeln!(out, "\nNot completed: {}", plain(&refusal.message))?;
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
        outcome(out, &session.step(event))?;
        obs = match session.observe() {
            Ok(obs) => obs,
            Err(_) => {
                writeln!(out, "Observation could not be displayed.")?;
                return Ok(ExitCode::FAILURE);
            }
        };
        observation(out, &obs)?;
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
