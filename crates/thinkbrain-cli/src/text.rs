//! CLI terminal wrapper over the reusable `thinkbrain-text` interpreter library.

use crate::presentation;
use std::io::{self, BufRead, Read, Write};
use std::process::ExitCode;
use thinkbrain_core::{Event, Session, StepOutcome};

pub(crate) use thinkbrain_text::{
    Adapter, LimitUsage, MAX_ALIAS_BYTES, MAX_INPUT_BYTES, Resolution, TextAdmissionLimits,
    TextCompileError,
};
#[cfg(test)]
pub(crate) use thinkbrain_text::{MAX_ALIAS_NODES, MAX_ROUTES, MAX_SECTION_FILTERS};

#[cfg(test)]
pub(crate) fn play(
    input: &mut impl BufRead,
    out: &mut impl Write,
    session: &mut Session,
    adapter: &Adapter,
) -> io::Result<ExitCode> {
    play_with_options(input, out, session, adapter, false, false)
}

pub(crate) fn play_with_options(
    input: &mut impl BufRead,
    out: &mut impl Write,
    session: &mut Session,
    adapter: &Adapter,
    echo_input: bool,
    compact: bool,
) -> io::Result<ExitCode> {
    let mut printed_opening = false;
    loop {
        let Ok(obs) = session.observe() else {
            writeln!(out, "Observation could not be displayed.")?;
            return Ok(ExitCode::FAILURE);
        };
        if !printed_opening && obs.step.0 == 0 && !adapter.opening_lines().is_empty() {
            for line in adapter.opening_lines() {
                writeln!(out, "{}", presentation::plain(line))?;
            }
        }
        printed_opening = true;
        presentation::observation(out, &obs)?;
        if let Some(ending_id) = &obs.ended
            && !adapter.has_ended_response_for(ending_id)
        {
            return Ok(ExitCode::SUCCESS);
        }
        loop {
            write!(out, "Type a command, an advertised number, or q: ")?;
            out.flush()?;
            // Bound allocation before reading. End this playtest on an oversized
            // line, rather than treating its unread suffix as a second command.
            let mut bytes = Vec::new();
            if (&mut *input)
                .take((MAX_INPUT_BYTES + 2) as u64)
                .read_until(b'\n', &mut bytes)?
                == 0
            {
                writeln!(out, "\nEnd of input.")?;
                return Ok(ExitCode::SUCCESS);
            }
            if bytes.last() == Some(&b'\n') {
                bytes.pop();
                if bytes.last() == Some(&b'\r') {
                    bytes.pop();
                }
            }
            if bytes.len() > MAX_INPUT_BYTES {
                writeln!(out, "Command too long. Leaving the playtest.")?;
                return Ok(ExitCode::FAILURE);
            }
            let Ok(line) = std::str::from_utf8(&bytes) else {
                writeln!(out, "{}", presentation::plain(adapter.unknown_message()))?;
                continue;
            };
            if echo_input {
                writeln!(out, "\nInput: {}", presentation::plain(line))?;
            }
            let choice = line.trim();
            if choice.eq_ignore_ascii_case("q") || choice.eq_ignore_ascii_case("quit") {
                writeln!(out, "Leaving the adventure.")?;
                return Ok(ExitCode::SUCCESS);
            }
            let resolved = if let Some(ending_id) = &obs.ended {
                let Some(lines) = adapter.render_ended(ending_id) else {
                    return Ok(ExitCode::SUCCESS);
                };
                Resolution::Display(lines)
            } else if let Ok(number) = choice.parse::<usize>() {
                number
                    .checked_sub(1)
                    .and_then(|index| obs.affordances.get(index))
                    .map_or(Resolution::Unknown, |affordance| {
                        Resolution::Event(Event::PlayerAction {
                            action_id: affordance.action_id.clone(),
                            bindings: affordance.bindings.clone(),
                        })
                    })
            } else {
                adapter.resolve(line, &obs)
            };
            match resolved {
                Resolution::Unknown => {
                    writeln!(out, "{}", presentation::plain(adapter.unknown_message()))?
                }
                Resolution::Ambiguous => {
                    writeln!(out, "{}", presentation::plain(adapter.ambiguous_message()))?
                }
                Resolution::Display(lines) => {
                    for display_line in lines {
                        writeln!(out, "{}", presentation::plain(&display_line))?;
                    }
                }
                Resolution::Event(event) => {
                    let result = session.step(event);
                    presentation::outcome_with_refusal_prefix(
                        out,
                        &result,
                        adapter.refusal_prefix(),
                    )?;
                    if compact && matches!(result, StepOutcome::Refused(_)) {
                        continue;
                    }
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod grammar_tests;
#[cfg(test)]
mod interpreter_tests;
#[cfg(test)]
mod scribe_tests;
#[cfg(test)]
mod text_tests;
