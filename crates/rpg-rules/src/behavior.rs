use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Keep the serialized names and published branch slots stable.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub enum Output {
    Next = 0,
    Yes = 1,
    No = 2,
}

impl Output {
    pub fn branch(result: bool) -> Self {
        if result { Self::Yes } else { Self::No }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Next => "Next",
            Self::Yes => "Yes",
            Self::No => "No",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure<Id> {
    Cycle(Id),
    Stopped(Id),
}

/// Start at the event's Next wire. An unwired output completes a path.
/// A missing node or rejected action returns None from execute. A host that
/// needs atomic execution should stage effects and commit only on success.
pub fn run_path<Id: Copy + Ord>(
    root: Id,
    mut destination: impl FnMut(Id, Output) -> Option<Id>,
    mut execute: impl FnMut(Id) -> Option<Output>,
) -> Result<(), Failure<Id>> {
    let mut seen = BTreeSet::new();
    let (mut from, mut output) = (root, Output::Next);
    while let Some(id) = destination(from, output) {
        if !seen.insert(id) {
            return Err(Failure::Cycle(id));
        }
        output = execute(id).ok_or(Failure::Stopped(id))?;
        from = id;
    }
    Ok(())
}

pub type NodeId = u32;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct OutputPort {
    pub node: NodeId,
    pub output: Output,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Wire {
    pub from: OutputPort,
    pub to: NodeId,
}

pub fn wire(wires: &[Wire], from: OutputPort) -> Option<Wire> {
    wires.iter().copied().find(|w| w.from == from)
}

pub fn disconnect(wires: &mut Vec<Wire>, from: OutputPort) {
    wires.retain(|w| w.from != from);
}

/// Validate node types in the host before connecting. Replacing an output
/// keeps other branches intact and leaves identical connections in place.
pub fn connect(wires: &mut Vec<Wire>, from: OutputPort, to: NodeId) {
    if from.node == to || wire(wires, from).is_some_and(|w| w.to == to) {
        return;
    }
    disconnect(wires, from);
    wires.push(Wire { from, to });
}

/// Check a complete, acyclic event, including both sides of each branch.
/// Only the event root lacks an input. Multiple paths may merge.
pub fn validate(
    root: NodeId,
    nodes: impl Iterator<Item = NodeId>,
    wires: &[Wire],
    outputs: impl Fn(NodeId) -> &'static [Output],
) -> Result<(), &'static str> {
    use std::collections::BTreeMap;
    let mut ids: BTreeSet<_> = nodes.collect();
    if !ids.insert(root) {
        return Err("The event ID is reserved");
    }
    let mut links = BTreeMap::new();
    for w in wires {
        if !ids.contains(&w.from.node)
            || !ids.contains(&w.to)
            || w.to == root
            || !outputs(w.from.node).contains(&w.from.output)
        {
            return Err("Invalid connection");
        }
        if links.insert(w.from, w.to).is_some() {
            return Err("An output has two connections");
        }
    }
    let mut pending = vec![(root, false)];
    let mut active = BTreeSet::new();
    let mut done = BTreeSet::new();
    while let Some((node, finished)) = pending.pop() {
        if finished {
            active.remove(&node);
            done.insert(node);
            continue;
        }
        if done.contains(&node) {
            continue;
        }
        if !active.insert(node) {
            return Err("Remove the loop before applying");
        }
        pending.push((node, true));
        for &output in outputs(node) {
            if let Some(&to) = links.get(&OutputPort { node, output }) {
                pending.push((to, false));
            } else if node == root || output != Output::Next {
                return Err("Connect the event and both sides of every branch");
            }
        }
    }
    if done != ids {
        return Err("Connect or remove unused steps");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_slot_names_and_path() {
        let outputs = [Output::Next, Output::Yes, Output::No];
        assert_eq!(outputs.map(|o| o as usize), [0, 1, 2]);
        assert_eq!(
            serde_json::to_string(&outputs).unwrap(),
            r#"["Next","Yes","No"]"#
        );
        for yes in [false, true] {
            let mut calls = vec![];
            run_path(
                0,
                |id, out| match id {
                    0 => Some(1),
                    1 => Some(1 + out as usize),
                    _ => None,
                },
                |id| {
                    calls.push(id);
                    Some(Output::branch(yes))
                },
            )
            .unwrap();
            assert_eq!(calls, [1, if yes { 2 } else { 3 }]);
        }
    }
    #[test]
    fn stops_without_repeating_an_effect() {
        let mut count = 0;
        assert_eq!(
            run_path(
                0,
                |_, _| Some(1),
                |_| {
                    count += 1;
                    Some(Output::Next)
                }
            ),
            Err(Failure::Cycle(1))
        );
        assert_eq!(count, 1);
        assert_eq!(
            run_path(0, |_, _| Some(4), |_| None),
            Err(Failure::Stopped(4))
        );
    }
}
