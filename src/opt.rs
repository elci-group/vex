// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

//! Exact constant folding and common-subexpression elimination.
use crate::{
    model::*,
    verify::{verify, Policy, Verified},
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Optimized {
    pub graph: Verified,
    /// Diagnostic identity map from every original entity to its representative.
    pub representatives: BTreeMap<Id, Id>,
    pub removed: usize,
    pub folded: usize,
}

fn constant_value(op: &Op, constants: &BTreeMap<Id, u64>) -> Option<u64> {
    let get = |id: &Id| constants.get(id).copied();
    match *op {
        Op::Constant(value) => Some(value),
        Op::Anchor(_) | Op::Load(_) => None,
        Op::Add(a, b) => get(&a)?.checked_add(get(&b)?),
        Op::Sub(a, b) => get(&a)?.checked_sub(get(&b)?),
        Op::Mul(a, b) => get(&a)?.checked_mul(get(&b)?),
        Op::Div(a, b) => get(&a)?.checked_div(get(&b)?),
        Op::Rem(a, b) => get(&a)?.checked_rem(get(&b)?),
        Op::Equal(a, b) => Some(u64::from(get(&a)? == get(&b)?)),
        Op::Less(a, b) => Some(u64::from(get(&a)? < get(&b)?)),
        Op::Select(c, a, b) => Some(if get(&c)? == 1 { get(&a)? } else { get(&b)? }),
    }
}

pub fn deduplicate(input: &Verified, policy: &Policy) -> Result<Optimized> {
    let mut p = input.program.clone();
    let mut representatives = BTreeMap::new();
    let mut inventory = BTreeMap::new();
    let mut nodes = Vec::new();
    let mut constants = BTreeMap::new();
    let mut folded = 0;
    for &i in &input.order {
        let original = &p.nodes[i];
        let mut op = original.op.remap(|id| representatives[&id]);
        if !matches!(op, Op::Constant(_)) {
            if let Some(value) =
                constant_value(&op, &constants).filter(|value| original.domain.contains(*value))
            {
                op = Op::Constant(value);
                folded += 1;
            }
        }
        let key = (original.domain, op.clone());
        if let Some(&existing) = inventory.get(&key) {
            representatives.insert(original.id, existing);
        } else {
            inventory.insert(key, original.id);
            representatives.insert(original.id, original.id);
            nodes.push(Node {
                id: original.id,
                domain: original.domain,
                op: op.clone(),
            });
        }
        if let Op::Constant(value) = op {
            constants.insert(original.id, value);
        }
    }
    let removed = p.nodes.len() - nodes.len();
    p.nodes = nodes;
    for t in &mut p.transitions {
        t.address = representatives[&t.address];
        t.value = representatives[&t.value];
        t.guard = representatives[&t.guard];
    }
    p.halt = representatives[&p.halt];
    for id in &mut p.outputs {
        *id = representatives[id];
    }
    Ok(Optimized {
        graph: verify(p, policy)?,
        representatives,
        removed,
        folded,
    })
}
