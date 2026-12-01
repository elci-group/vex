// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use crate::{model::*, verify::Verified};

#[derive(Clone, Debug)]
pub struct Limits {
    pub max_ticks: u64,
    pub max_operations: u64,
    pub max_cells: usize,
    /// Trace stores only changed coordinates, bounded across the entire run.
    pub max_trace_events: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_ticks: 10_000,
            max_operations: 1_000_000,
            max_cells: MAX_CELLS,
            max_trace_events: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceEvent {
    pub tick: u64,
    pub address: usize,
    pub before: u64,
    pub after: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Execution {
    pub outputs: Vec<u64>,
    pub state: Vec<u64>,
    pub ticks: u64,
    pub operations: u64,
    pub trace: Vec<TraceEvent>,
    pub trace_truncated: bool,
}

/// Deterministic CPU reference interpretation with atomic epoch commits.
pub fn execute(graph: &Verified, limits: &Limits) -> Result<Execution> {
    let p = &graph.program;
    if p.cells.len() > limits.max_cells || limits.max_trace_events > 1_000_000 {
        return Err(Error::new(
            Code::Resource,
            "runtime allocation boundary exceeded",
        ));
    }
    let mut state: Vec<_> = p.cells.iter().map(|c| c.initial).collect();
    let mut values = vec![0u64; p.nodes.len()];
    let mut trace = Vec::new();
    let mut trace_truncated = false;
    let mut operations = 0u64;
    let mut tick = 0u64;
    loop {
        for &i in &graph.order {
            if operations >= limits.max_operations {
                return Err(Error::new(Code::Resource, "operation budget exhausted"));
            }
            operations += 1;
            let node = &p.nodes[i];
            let get = |id: Id| values[graph.index[&id]];
            let value = match node.op {
                Op::Constant(value) => Some(value),
                Op::Anchor(cell) => Some(state[cell as usize]),
                Op::Load(address) => {
                    let address = usize::try_from(get(address)).ok();
                    Some(*address.and_then(|a| state.get(a)).ok_or_else(|| {
                        Error::new(Code::Memory, "indirect read outside isolated state").at(node.id)
                    })?)
                }
                Op::Add(a, b) => get(a).checked_add(get(b)),
                Op::Sub(a, b) => get(a).checked_sub(get(b)),
                Op::Mul(a, b) => get(a).checked_mul(get(b)),
                Op::Div(a, b) => get(a).checked_div(get(b)),
                Op::Rem(a, b) => get(a).checked_rem(get(b)),
                Op::Equal(a, b) => Some(u64::from(get(a) == get(b))),
                Op::Less(a, b) => Some(u64::from(get(a) < get(b))),
                Op::Select(c, a, b) => Some(if get(c) == 1 { get(a) } else { get(b) }),
            }
            .ok_or_else(|| {
                Error::new(
                    Code::Constraint,
                    "arithmetic overflow, underflow, or zero divisor",
                )
                .at(node.id)
            })?;
            if !node.domain.contains(value) {
                return Err(
                    Error::new(Code::Constraint, "derived value outside boundary").at(node.id),
                );
            }
            values[i] = value;
        }
        let get = |id: Id| values[graph.index[&id]];
        if get(p.halt) == 1 {
            return Ok(Execution {
                outputs: p.outputs.iter().map(|id| get(*id)).collect(),
                state,
                ticks: tick,
                operations,
                trace,
                trace_truncated,
            });
        }
        if tick >= limits.max_ticks {
            return Err(Error::new(Code::Resource, "epoch budget exhausted"));
        }
        // Validate every write before modifying any coordinate.
        let mut pending = std::collections::BTreeMap::new();
        for t in &p.transitions {
            if operations >= limits.max_operations {
                return Err(Error::new(Code::Resource, "operation budget exhausted"));
            }
            operations += 1;
            if get(t.guard) == 0 {
                continue;
            }
            let address = usize::try_from(get(t.address))
                .ok()
                .filter(|a| *a < state.len())
                .ok_or_else(|| {
                    Error::new(Code::Memory, "indirect write outside isolated state").at(t.address)
                })?;
            let value = get(t.value);
            if !p.cells[address].domain.contains(value) {
                return Err(Error::new(Code::Constraint, "write outside cell boundary").at(t.value));
            }
            if pending.insert(address, value).is_some() {
                return Err(
                    Error::new(Code::Constraint, "conflicting writes in same epoch").at(t.address),
                );
            }
        }
        for (address, value) in pending {
            if limits.max_trace_events > 0 {
                if trace.len() < limits.max_trace_events {
                    trace.push(TraceEvent {
                        tick,
                        address,
                        before: state[address],
                        after: value,
                    });
                } else {
                    trace_truncated = true;
                }
            }
            state[address] = value;
        }
        tick += 1;
    }
}
