// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use crate::{format, model::Result, verify::Verified};

/// A projection for review; this text is never accepted as executable source.
pub fn project(graph: &Verified) -> Result<String> {
    let p = graph.program();
    let mut out = format!("Vex v0.1 reference graph\nsemantic-sha256: {}\nrequired-capabilities: {:#x}\ncells: {}\nentities: {}\ntransitions: {}\nhalt: {}\noutputs: {:?}\n",
        format::hex(&format::semantic_hash(p)?),p.capabilities,p.cells.len(),p.nodes.len(),
        p.transitions.len(),p.halt,p.outputs);
    for (i, c) in p.cells.iter().enumerate() {
        out.push_str(&format!(
            "anchor {i}: initial={} boundary={}..={}\n",
            c.initial, c.domain.min, c.domain.max
        ));
    }
    for (level, ids) in graph.levels().iter().enumerate() {
        out.push_str(&format!("dependency-level {level}: {ids:?}\n"));
    }
    let mut nodes: Vec<_> = p.nodes.iter().collect();
    nodes.sort_by_key(|n| n.id);
    for n in nodes {
        out.push_str(&format!(
            "entity {}: {:?} boundary={}..={} bonds={:?}\n",
            n.id,
            n.op,
            n.domain.min,
            n.domain.max,
            n.op.inputs()
        ));
    }
    let mut transitions = p.transitions.clone();
    transitions.sort();
    for t in transitions {
        out.push_str(&format!(
            "transition: address={} value={} guard={}\n",
            t.address, t.value, t.guard
        ));
    }
    Ok(out)
}
