// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use crate::model::*;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Debug)]
pub struct Policy {
    pub granted_capabilities: u64,
    pub max_cells: usize,
    pub max_nodes: usize,
    pub max_transitions: usize,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            granted_capabilities: 0,
            max_cells: MAX_CELLS,
            max_nodes: MAX_NODES,
            max_transitions: MAX_TRANSITIONS,
        }
    }
}

/// Only this module can construct a verified graph; it cannot be mutated later.
#[derive(Clone, Debug)]
pub struct Verified {
    pub(crate) program: Program,
    pub(crate) order: Vec<usize>,
    pub(crate) index: BTreeMap<Id, usize>,
    pub(crate) levels: Vec<Vec<Id>>,
}
impl Verified {
    pub fn program(&self) -> &Program {
        &self.program
    }
    pub fn levels(&self) -> &[Vec<Id>] {
        &self.levels
    }
}

pub fn verify(program: Program, policy: &Policy) -> Result<Verified> {
    if program.capabilities & !MEMORY != 0 {
        return Err(Error::new(Code::Unsupported, "unknown capability bits"));
    }
    if program.capabilities & !policy.granted_capabilities != 0 {
        return Err(Error::new(
            Code::Capability,
            "required capabilities were not granted",
        ));
    }
    if program.cells.len() > policy.max_cells.min(MAX_CELLS)
        || program.nodes.len() > policy.max_nodes.min(MAX_NODES)
        || program.transitions.len() > policy.max_transitions.min(MAX_TRANSITIONS)
        || program.outputs.len() > MAX_OUTPUTS
    {
        return Err(Error::new(
            Code::Resource,
            "inventory exceeds verification limit",
        ));
    }
    if !program.cells.is_empty() && program.capabilities & MEMORY == 0 {
        return Err(Error::new(
            Code::Capability,
            "state requires explicit MEMORY capability",
        ));
    }
    for cell in &program.cells {
        if !cell.domain.valid() || !cell.domain.contains(cell.initial) {
            return Err(Error::new(Code::Domain, "invalid initial cell boundary"));
        }
    }
    let mut index = BTreeMap::new();
    for (i, node) in program.nodes.iter().enumerate() {
        if index.insert(node.id, i).is_some() {
            return Err(Error::new(Code::Structure, "duplicate entity ID").at(node.id));
        }
        if !node.domain.valid() {
            return Err(Error::new(Code::Domain, "empty domain").at(node.id));
        }
    }
    let lookup = |id: Id| -> Result<&Node> {
        index
            .get(&id)
            .map(|i| &program.nodes[*i])
            .ok_or_else(|| Error::new(Code::Dependency, "missing entity bond").at(id))
    };
    let binary = |id| -> Result<()> {
        if !lookup(id)?.domain.binary() {
            return Err(Error::new(Code::Domain, "condition requires binary boundary").at(id));
        }
        Ok(())
    };
    let mut indegree = vec![0; program.nodes.len()];
    let mut consumers = vec![Vec::new(); program.nodes.len()];
    for (i, node) in program.nodes.iter().enumerate() {
        for input in node.op.inputs() {
            let source = *index
                .get(&input)
                .ok_or_else(|| Error::new(Code::Dependency, "missing operand").at(node.id))?;
            consumers[source].push(i);
            indegree[i] += 1;
        }
        match node.op {
            Op::Constant(value) if !node.domain.contains(value) => {
                return Err(Error::new(Code::Domain, "constant outside boundary").at(node.id))
            }
            Op::Anchor(cell) if cell as usize >= program.cells.len() => {
                return Err(Error::new(Code::Memory, "anchor outside state inventory").at(node.id))
            }
            Op::Load(_) if program.capabilities & MEMORY == 0 => {
                return Err(Error::new(Code::Capability, "load requires MEMORY").at(node.id))
            }
            Op::Equal(_, _) | Op::Less(_, _) if !node.domain.binary() => {
                return Err(
                    Error::new(Code::Domain, "comparison requires binary result boundary")
                        .at(node.id),
                )
            }
            Op::Select(c, _, _) => binary(c)?,
            _ => (),
        }
    }
    binary(program.halt)?;
    for output in &program.outputs {
        lookup(*output)?;
    }
    for transition in &program.transitions {
        lookup(transition.address)?;
        lookup(transition.value)?;
        binary(transition.guard)?;
    }
    let mut ready: BTreeSet<(Id, usize)> = program
        .nodes
        .iter()
        .enumerate()
        .filter(|(i, _)| indegree[*i] == 0)
        .map(|(i, n)| (n.id, i))
        .collect();
    let mut order = Vec::with_capacity(program.nodes.len());
    let mut depth = vec![0; program.nodes.len()];
    while let Some((_, i)) = ready.pop_first() {
        order.push(i);
        for &target in &consumers[i] {
            depth[target] = depth[target].max(depth[i] + 1);
            indegree[target] -= 1;
            if indegree[target] == 0 {
                ready.insert((program.nodes[target].id, target));
            }
        }
    }
    if order.len() != program.nodes.len() {
        return Err(Error::new(
            Code::Dependency,
            "same-epoch cycle; feedback must cross state boundary",
        ));
    }
    let mut levels = VecDeque::<Vec<Id>>::new();
    for &i in &order {
        while levels.len() <= depth[i] {
            levels.push_back(Vec::new());
        }
        levels[depth[i]].push(program.nodes[i].id);
    }
    Ok(Verified {
        program,
        order,
        index,
        levels: levels.into_iter().collect(),
    })
}
