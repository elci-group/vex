// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

//! Examples construct graphs directly; Rust is the host API, never Vex source.
use crate::{Builder, Domain, Op, Program, Result};

/// Tiny two-counter machine: state 0 increments x, state 1 transfers x into y,
/// and state 2 halts. This is a bounded execution witness,
/// not itself a universal machine.
pub fn counter_machine(n: u64) -> Result<Program> {
    let mut b = Builder::new();
    let pc_cell = b.cell(Domain { min: 0, max: 2 }, 0)?;
    let x_cell = b.cell(Domain::WORD, n)?;
    let y_cell = b.cell(Domain::WORD, 0)?;
    let pc = b.anchor(pc_cell)?;
    let x = b.anchor(x_cell)?;
    let y = b.anchor(y_cell)?;
    let zero = b.constant(0)?;
    let one = b.constant(1)?;
    let two = b.constant(2)?;
    let pc_address = b.constant(pc_cell as u64)?;
    let x_address = b.constant(x_cell as u64)?;
    let y_address = b.constant(y_cell as u64)?;
    let state_zero = b.node(Domain::BINARY, Op::Equal(pc, zero))?;
    let state_one = b.node(Domain::BINARY, Op::Equal(pc, one))?;
    let active = b.node(Domain::BINARY, Op::Add(state_zero, state_one))?;
    let not_state_zero = b.node(Domain::BINARY, Op::Less(zero, pc))?;
    let done = b.node(Domain::BINARY, Op::Equal(pc, two))?;
    let nonzero = b.node(Domain::BINARY, Op::Less(zero, x))?;
    let transferring = b.node(Domain::BINARY, Op::Mul(state_one, nonzero))?;
    let decrement = b.node(Domain::WORD, Op::Select(nonzero, one, zero))?;
    let increment = b.node(Domain::WORD, Op::Select(state_zero, one, zero))?;
    let next_x_down = b.node(Domain::WORD, Op::Sub(x, decrement))?;
    let next_x = b.node(Domain::WORD, Op::Add(x, increment))?;
    let next_y = b.node(Domain::WORD, Op::Add(y, one))?;
    let next_pc = b.node(Domain::WORD, Op::Select(state_zero, one, two))?;
    let continue_pc = b.node(Domain::WORD, Op::Select(nonzero, one, two))?;
    let pc_value = b.node(
        Domain::WORD,
        Op::Select(not_state_zero, continue_pc, next_pc),
    )?;
    b.transition(pc_address, pc_value, one)?;
    let x_next = b.node(Domain::WORD, Op::Select(state_zero, next_x, next_x_down))?;
    b.transition(x_address, x_next, active)?;
    b.transition(y_address, next_y, transferring)?;
    Ok(b.finish(done, vec![x, y, pc]))
}

/// Recurrent factorial with indirect write and read; for 5, outputs [120, 120].
pub fn factorial(n: u64) -> Result<Program> {
    let mut b = Builder::new();
    let counter = b.cell(Domain::WORD, 1)?;
    let accumulator = b.cell(Domain::WORD, 1)?;
    b.cell(Domain::WORD, 1)?;
    let i = b.anchor(counter)?;
    let acc = b.anchor(accumulator)?;
    let zero = b.constant(0)?;
    let one = b.constant(1)?;
    let two = b.constant(2)?;
    let limit = b.constant(n)?;
    let halt = b.node(Domain::BINARY, Op::Less(limit, i))?;
    let next_i = b.node(Domain::WORD, Op::Add(i, one))?;
    let step = b.node(Domain::WORD, Op::Select(halt, one, i))?;
    let next_acc = b.node(Domain::WORD, Op::Mul(acc, step))?;
    let loaded = b.node(Domain::WORD, Op::Load(two))?;
    b.transition(zero, next_i, one)?;
    b.transition(one, next_acc, one)?;
    b.transition(two, next_acc, one)?;
    Ok(b.finish(halt, vec![acc, loaded]))
}

/// Two-counter recurrence implementing guarded decrement and state selection.
/// Saturation is explicit because all operands are evaluated eagerly.
pub fn transfer(n: u64) -> Result<Program> {
    let mut b = Builder::new();
    let source = b.cell(Domain::WORD, n)?;
    let target = b.cell(Domain::WORD, 0)?;
    let x = b.anchor(source)?;
    let y = b.anchor(target)?;
    let zero = b.constant(0)?;
    let one = b.constant(1)?;
    let halt = b.node(Domain::BINARY, Op::Equal(x, zero))?;
    let nonzero = b.node(Domain::BINARY, Op::Less(zero, x))?;
    let delta = b.node(Domain::WORD, Op::Select(nonzero, one, zero))?;
    let next_x = b.node(Domain::WORD, Op::Sub(x, delta))?;
    let next_y = b.node(Domain::WORD, Op::Add(y, delta))?;
    b.transition(zero, next_x, nonzero)?;
    b.transition(one, next_y, nonzero)?;
    Ok(b.finish(halt, vec![x, y]))
}
