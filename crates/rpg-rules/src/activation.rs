//! Atomic On Use and On Cast paths. Hosts supply node lookup, world actions,
//! and the exact cost. Only a committed path should advance the host's turn.
use crate::behavior::{NodeId, Output, OutputPort, run_path};

/// A built-in item action applies its own cost. A normal path pays at the end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Continue(Output),
    BuiltIn,
    Cancel(String),
}

pub type Trace = Vec<(NodeId, Option<Output>)>;

/// Run a connected event from node 0. Resolve the graph from the host so this
/// works with both editable wires and compiled jumps. A missing node, cycle,
/// rejected action or failed payment discards the whole draft. Keep external
/// effects (audio, travel notifications, etc.) in the draft until it commits.
/// Use shared::Shared for large collections in S to copy only on mutation.
pub fn run<S: Clone>(
    live: &mut S,
    mut destination: impl FnMut(OutputPort) -> Option<NodeId>,
    prepare: impl FnOnce(&mut S) -> Result<(), String>,
    mut step: impl FnMut(&mut S, NodeId) -> Result<Step, String>,
    built_in: impl FnOnce(&mut S) -> Result<(), String>,
    pay: impl FnOnce(&mut S) -> Result<(), String>,
    mut trace: Option<&mut Trace>,
) -> Result<(), String> {
    let mut draft = live.clone();
    prepare(&mut draft)?;
    let mut built_in = Some(built_in);
    let mut reason = None;
    let mut ran = false;
    if let Some(t) = &mut trace {
        t.push((0, Some(Output::Next)));
    }
    let result = run_path(
        0,
        |node, output| destination(OutputPort { node, output }),
        |id| {
            ran = true;
            let result = step(&mut draft, id).and_then(|step| match step {
                Step::Continue(output) => Ok(output),
                Step::Cancel(message) => Err(if message.trim().is_empty() {
                    "Cancelled".into()
                } else {
                    message
                }),
                Step::BuiltIn => {
                    let apply = built_in.take().ok_or("Run the built-in effect only once")?;
                    apply(&mut draft)?;
                    Ok(Output::Next)
                }
            });
            let output = match result {
                Ok(output) => Some(output),
                Err(error) => {
                    reason = Some(error);
                    None
                }
            };
            if let Some(t) = &mut trace {
                t.push((id, output));
            }
            output
        },
    );
    if !ran || result.is_err() {
        return Err(reason.unwrap_or_else(|| "Incomplete script".into()));
    }
    if built_in.is_some() {
        pay(&mut draft)?;
    }
    *live = draft;
    Ok(())
}
