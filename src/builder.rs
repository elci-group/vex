// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use crate::model::{
    Cell, Code, Domain, Error, Id, Node, Op, Program, Result, Transition, MAX_CELLS, MAX_NODES,
    MAX_TRANSITIONS, MEMORY,
};

/// Machine construction only: no parser, lexer, or source-language frontend.
#[derive(Default)]
pub struct Builder {
    program: Program,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn cell(&mut self, domain: Domain, initial: u64) -> Result<u32> {
        if self.program.cells.len() >= MAX_CELLS {
            return Err(Error::new(
                Code::Resource,
                "builder cell inventory exhausted",
            ));
        }
        let id = self.program.cells.len() as u32;
        self.program.cells.push(Cell { domain, initial });
        self.program.capabilities |= MEMORY;
        Ok(id)
    }
    pub fn node(&mut self, domain: Domain, op: Op) -> Result<Id> {
        if self.program.nodes.len() >= MAX_NODES {
            return Err(Error::new(
                Code::Resource,
                "builder entity inventory exhausted",
            ));
        }
        let id = self.program.nodes.len() as u32;
        self.program.nodes.push(Node { id, domain, op });
        Ok(id)
    }
    pub fn constant(&mut self, value: u64) -> Result<Id> {
        self.node(
            Domain {
                min: value,
                max: value,
            },
            Op::Constant(value),
        )
    }
    pub fn anchor(&mut self, cell: u32) -> Result<Id> {
        // Unknown cell references remain representable and fail verification.
        let domain = self
            .program
            .cells
            .get(cell as usize)
            .map_or(Domain::WORD, |c| c.domain);
        self.node(domain, Op::Anchor(cell))
    }
    pub fn transition(&mut self, address: Id, value: Id, guard: Id) -> Result<()> {
        if self.program.transitions.len() >= MAX_TRANSITIONS {
            return Err(Error::new(
                Code::Resource,
                "builder transition inventory exhausted",
            ));
        }
        self.program.transitions.push(Transition {
            address,
            value,
            guard,
        });
        Ok(())
    }
    pub fn finish(mut self, halt: Id, outputs: Vec<Id>) -> Program {
        self.program.halt = halt;
        self.program.outputs = outputs;
        self.program
    }
}
