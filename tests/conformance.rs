// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]
use vex::{demo, format, inspect, model::MEMORY, opt, *};

#[test]
fn builder_enforces_inventory_limits_without_panicking() {
    let mut b = Builder::new();
    for _ in 0..vex::model::MAX_CELLS {
        b.cell(Domain::WORD, 0)
            .expect("Failed to create cell within limit");
    }
    assert_eq!(
        b.cell(Domain::WORD, 0)
            .expect_err("Should fail when exceeding cell limit")
            .code,
        Code::Resource
    );
    for _ in 0..vex::model::MAX_NODES {
        b.constant(0)
            .expect("Failed to create constant within limit");
    }
    assert_eq!(
        b.constant(0)
            .expect_err("Should fail when exceeding node limit")
            .code,
        Code::Resource
    );
    for _ in 0..vex::model::MAX_TRANSITIONS {
        b.transition(0, 0, 0)
            .expect("Failed to create transition within limit");
    }
    assert_eq!(
        b.transition(0, 0, 0)
            .expect_err("Should fail when exceeding transition limit")
            .code,
        Code::Resource
    );
}

fn policy() -> Policy {
    Policy {
        granted_capabilities: MEMORY,
        ..Policy::default()
    }
}
fn run(p: Program) -> Execution {
    let bytes = format::encode(&p, &[]).expect("Failed to encode program");
    let graph = verify(
        format::decode(&bytes)
            .expect("Failed to decode program")
            .program,
        &policy(),
    )
    .expect("Failed to verify program");
    execute(&graph, &Limits::default()).expect("Failed to execute program")
}

#[test]
fn factorial_and_guarded_counter_recurrence() {
    let mut factorial = 1;
    for n in 0..=20 {
        if n > 0 {
            factorial *= n;
        }
        let result = run(demo::factorial(n).unwrap());
        assert_eq!(result.outputs, vec![factorial, factorial]);
        assert_eq!(result.ticks, n);
        let transfer = run(demo::transfer(n).unwrap());
        assert_eq!(transfer.outputs, vec![0, n]);
        assert_eq!(transfer.ticks, n);
    }
}

#[test]
fn finite_state_counter_machine_runs_as_guarded_graph() {
    for n in 0..=64 {
        let result = run(demo::counter_machine(n).unwrap());
        assert_eq!(result.outputs, vec![0, n + 1, 2]);
        assert_eq!(result.ticks, n + 3);
    }
}

#[test]
fn arithmetic_and_comparisons_have_exact_interpretations() {
    let mut b = Builder::new();
    let x = b.constant(17).unwrap();
    let y = b.constant(5).unwrap();
    let halt = b.constant(1).unwrap();
    let mut outputs = Vec::new();
    for op in [
        Op::Add(x, y),
        Op::Sub(x, y),
        Op::Mul(x, y),
        Op::Div(x, y),
        Op::Rem(x, y),
    ] {
        outputs.push(b.node(Domain::WORD, op).unwrap());
    }
    outputs.push(b.node(Domain::BINARY, Op::Equal(x, y)).unwrap());
    outputs.push(b.node(Domain::BINARY, Op::Less(y, x)).unwrap());
    outputs.push(b.node(Domain::WORD, Op::Select(halt, x, y)).unwrap());
    assert_eq!(
        run(b.finish(halt, outputs)).outputs,
        vec![22, 12, 85, 3, 2, 0, 1, 17]
    );
}

#[test]
fn state_is_read_from_snapshot_and_committed_simultaneously() {
    let mut b = Builder::new();
    let a = b.cell(Domain::WORD, 3).unwrap();
    let c = b.cell(Domain::WORD, 7).unwrap();
    let epoch = b.cell(Domain::BINARY, 0).unwrap();
    let av = b.anchor(a).unwrap();
    let cv = b.anchor(c).unwrap();
    let halt = b.anchor(epoch).unwrap();
    let zero = b.constant(0).unwrap();
    let one = b.constant(1).unwrap();
    let two = b.constant(2).unwrap();
    b.transition(zero, cv, one).unwrap();
    b.transition(one, av, one).unwrap();
    b.transition(two, one, one).unwrap();
    assert_eq!(run(b.finish(halt, vec![av, cv])).outputs, vec![7, 3]);
}

#[test]
fn memory_address_can_be_computed_from_state() {
    let mut b = Builder::new();
    let address = b.cell(Domain::WORD, 1).unwrap();
    b.cell(Domain::WORD, 42).unwrap();
    let addr = b.anchor(address).unwrap();
    let loaded = b.node(Domain::WORD, Op::Load(addr)).unwrap();
    let halt = b.constant(1).unwrap();
    assert_eq!(run(b.finish(halt, vec![loaded])).outputs, vec![42]);
}

#[test]
fn independent_entities_and_forward_bonds_are_discovered() {
    let mut p = demo::factorial(6).unwrap();
    p.nodes.reverse();
    p.transitions.reverse();
    let graph = verify(p.clone(), &policy()).unwrap();
    assert!(graph.levels()[0].len() > 1);
    assert_eq!(
        execute(&graph, &Limits::default()).unwrap().outputs,
        vec![720, 720]
    );
    assert_eq!(
        format::encode(&p, &[]).unwrap(),
        format::encode(&demo::factorial(6).unwrap(), &[]).unwrap()
    );
    assert!(inspect::project(&graph)
        .unwrap()
        .contains("dependency-level"));
}

#[test]
fn common_subexpressions_preserve_outputs_state_and_trace() {
    let mut b = Builder::new();
    let x = b.constant(9).unwrap();
    let y = b.constant(9).unwrap();
    let a = b.node(Domain::WORD, Op::Mul(x, y)).unwrap();
    let c = b.node(Domain::WORD, Op::Mul(y, x)).unwrap();
    let halt = b.constant(1).unwrap();
    let graph = verify(b.finish(halt, vec![a, c]), &policy()).unwrap();
    let optimized = opt::deduplicate(&graph, &policy()).unwrap();
    assert_eq!(optimized.removed, 2);
    assert_eq!(optimized.representatives[&a], optimized.representatives[&c]);
    let before = execute(&graph, &Limits::default()).unwrap();
    let after = execute(&optimized.graph, &Limits::default()).unwrap();
    assert_eq!(before.outputs, after.outputs);
    assert_eq!(before.state, after.state);
    assert_eq!(before.trace, after.trace);
    assert!(after.operations < before.operations);
    assert!(
        format::encode(optimized.graph.program(), &[])
            .unwrap()
            .len()
            < format::encode(graph.program(), &[]).unwrap().len()
    );
    assert_eq!(
        opt::deduplicate(&optimized.graph, &policy())
            .unwrap()
            .removed,
        0
    );
}

#[test]
fn optimizer_folds_safe_constants_but_retains_trapping_operations() {
    let mut b = Builder::new();
    let six = b.constant(6).unwrap();
    let seven = b.constant(7).unwrap();
    let one = b.constant(1).unwrap();
    let product = b.node(Domain::WORD, Op::Mul(six, seven)).unwrap();
    let sum = b.node(Domain::WORD, Op::Add(product, one)).unwrap();
    let halt = b.constant(1).unwrap();
    let graph = verify(b.finish(halt, vec![sum]), &policy()).unwrap();
    let optimized = opt::deduplicate(&graph, &policy()).unwrap();
    assert_eq!(optimized.folded, 2);
    assert_eq!(
        execute(&optimized.graph, &Limits::default())
            .unwrap()
            .outputs,
        vec![43]
    );
    assert!(optimized
        .graph
        .program()
        .nodes
        .iter()
        .all(|node| !matches!(node.op, Op::Add(_, _) | Op::Mul(_, _))));

    let mut b = Builder::new();
    let one = b.constant(1).unwrap();
    let zero = b.constant(0).unwrap();
    let divide = b.node(Domain::WORD, Op::Div(one, zero)).unwrap();
    let halt = b.constant(1).unwrap();
    let graph = verify(b.finish(halt, vec![divide]), &policy()).unwrap();
    let optimized = opt::deduplicate(&graph, &policy()).unwrap();
    assert_eq!(optimized.folded, 0);
    assert_eq!(
        execute(&optimized.graph, &Limits::default())
            .unwrap_err()
            .code,
        Code::Constraint
    );
}

#[test]
fn cse_preserves_recurrence_for_a_family_of_programs() {
    for n in 0..=20 {
        let mut p = demo::factorial(n).unwrap();
        let mut duplicate = p.nodes[0].clone();
        duplicate.id = 500;
        p.nodes.push(duplicate);
        p.outputs.push(500);
        let graph = verify(p, &policy()).unwrap();
        let opt = opt::deduplicate(&graph, &policy()).unwrap();
        let limits = Limits {
            max_trace_events: 1000,
            ..Limits::default()
        };
        let a = execute(&graph, &limits).unwrap();
        let b = execute(&opt.graph, &limits).unwrap();
        assert_eq!(
            (a.outputs, a.state, a.ticks, a.trace),
            (b.outputs, b.state, b.ticks, b.trace)
        );
    }
}

#[test]
fn folding_preserves_recurrent_state_and_write_traces() {
    let limits = Limits {
        max_trace_events: 256,
        ..Limits::default()
    };
    for n in 0..=20 {
        let graph = verify(demo::factorial(n).unwrap(), &policy()).unwrap();
        let optimized = opt::deduplicate(&graph, &policy()).unwrap();
        let before = execute(&graph, &limits).unwrap();
        let after = execute(&optimized.graph, &limits).unwrap();
        assert_eq!(
            (before.outputs, before.state, before.ticks, before.trace),
            (after.outputs, after.state, after.ticks, after.trace)
        );
    }
    for n in 0..=128 {
        let graph = verify(demo::counter_machine(n).unwrap(), &policy()).unwrap();
        let optimized = opt::deduplicate(&graph, &policy()).unwrap();
        let before = execute(&graph, &limits).unwrap();
        let after = execute(&optimized.graph, &limits).unwrap();
        assert_eq!(
            (before.outputs, before.state, before.ticks, before.trace),
            (after.outputs, after.state, after.ticks, after.trace)
        );
    }
}

#[test]
fn folding_keeps_overflow_underflow_and_zero_divisor_traps() {
    for (left, right, op) in [
        (u64::MAX, 1, 0),
        (0, 1, 1),
        (u64::MAX, 2, 2),
        (1, 0, 3),
        (1, 0, 4),
    ] {
        let mut b = Builder::new();
        let a = b.constant(left).unwrap();
        let c = b.constant(right).unwrap();
        let operation = match op {
            0 => Op::Add(a, c),
            1 => Op::Sub(a, c),
            2 => Op::Mul(a, c),
            3 => Op::Div(a, c),
            _ => Op::Rem(a, c),
        };
        let value = b.node(Domain::WORD, operation).unwrap();
        let halt = b.constant(1).unwrap();
        let graph = verify(b.finish(halt, vec![value]), &policy()).unwrap();
        let optimized = opt::deduplicate(&graph, &policy()).unwrap();
        assert_eq!(optimized.folded, 0);
        assert_eq!(
            execute(&graph, &Limits::default()).unwrap_err().code,
            execute(&optimized.graph, &Limits::default())
                .unwrap_err()
                .code
        );
    }
}

#[test]
fn hints_change_physical_bytes_without_changing_semantic_identity() {
    let p = demo::factorial(5).unwrap();
    let a = format::encode(&p, b"CPU").unwrap();
    let b = format::encode(&p, b"other").unwrap();
    assert_ne!(a, b);
    let a = format::decode(&a).unwrap();
    let b = format::decode(&b).unwrap();
    assert_eq!(a.semantic_hash, b.semantic_hash);
    assert_eq!(a.semantic_hash, format::semantic_hash(&p).unwrap());
    assert_eq!(a.hints, b"CPU");
    assert_eq!(
        format::encode(&a.program, &a.hints).unwrap(),
        format::encode(&p, b"CPU").unwrap()
    );
}

#[test]
fn canonical_payload_matches_independent_v1_golden_vector() {
    let mut b = Builder::new();
    let value = b.constant(7).unwrap();
    let halt = b.constant(1).unwrap();
    let p = b.finish(halt, vec![value]);
    let bytes = format::encode(&p, &[]).unwrap();
    assert_eq!(format::hex(&bytes[format::HEADER_SIZE..]),
        "00000000020000000000000007000000000000000700000000000000000700000000000000010000000100000000000000010000000000000000010000000000000000000000010000000100000000000000");
    assert_eq!(
        format::hex(&format::semantic_hash(&p).unwrap()),
        "e31d823bc4c8f89f83b959b1a792ab97daec4c2c144eb3e2821d91892617dc58"
    );
}

#[test]
fn no_capability_is_inherited_and_instances_are_isolated() {
    let p = demo::factorial(5).unwrap();
    assert_eq!(
        verify(p.clone(), &Policy::default()).unwrap_err().code,
        Code::Capability
    );
    let graph = verify(p, &policy()).unwrap();
    let a = execute(&graph, &Limits::default()).unwrap();
    let b = execute(&graph, &Limits::default()).unwrap();
    assert_eq!(a, b);
    assert_eq!(graph.program().cells[0].initial, 1);
    let mut no_permission = graph.program().clone();
    no_permission.capabilities = 0;
    assert_eq!(
        verify(no_permission, &policy()).unwrap_err().code,
        Code::Capability
    );
}

#[test]
fn resource_limits_and_trace_caps_are_enforced() {
    let graph = verify(demo::factorial(5).unwrap(), &policy()).unwrap();
    for limits in [
        Limits {
            max_ticks: 4,
            ..Limits::default()
        },
        Limits {
            max_operations: 1,
            ..Limits::default()
        },
        Limits {
            max_cells: 2,
            ..Limits::default()
        },
    ] {
        assert_eq!(execute(&graph, &limits).unwrap_err().code, Code::Resource);
    }
    let traced = execute(
        &graph,
        &Limits {
            max_trace_events: 2,
            ..Limits::default()
        },
    )
    .unwrap();
    assert_eq!(traced.trace.len(), 2);
    assert!(traced.trace_truncated);
    assert_eq!(traced.outputs, vec![120, 120]);
    let mut p = demo::transfer(1).unwrap();
    p.halt = p.nodes.iter().find(|n| n.op == Op::Constant(0)).unwrap().id;
    let graph = verify(p, &policy()).unwrap();
    assert_eq!(
        execute(
            &graph,
            &Limits {
                max_ticks: 5,
                ..Limits::default()
            }
        )
        .unwrap_err()
        .code,
        Code::Resource
    );
}

#[test]
fn invalid_graphs_fail_before_execution() {
    let base = demo::factorial(5).unwrap();
    let mut p = base.clone();
    p.nodes.push(p.nodes[0].clone());
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Structure);
    let mut p = base.clone();
    p.nodes[0].op = Op::Add(999, 0);
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Dependency);
    let mut p = base.clone();
    p.nodes[0].op = Op::Add(0, 0);
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Dependency);
    let mut p = base.clone();
    p.nodes[0].domain = Domain { min: 3, max: 2 };
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Domain);
    let mut p = base.clone();
    p.halt = p.nodes[0].id;
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Domain);
    let mut p = base.clone();
    p.nodes[0].op = Op::Anchor(999);
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Memory);
    let mut p = base;
    p.capabilities |= 1 << 63;
    assert_eq!(verify(p, &policy()).unwrap_err().code, Code::Unsupported);
}

#[test]
fn invalid_arithmetic_and_domains_are_runtime_constraints() {
    for op in [
        Op::Div(0, 1),
        Op::Rem(0, 1),
        Op::Sub(1, 0),
        Op::Add(0, 0),
        Op::Mul(0, 0),
    ] {
        let mut b = Builder::new();
        b.constant(u64::MAX).unwrap();
        b.constant(0).unwrap();
        let value = b.node(Domain::WORD, op).unwrap();
        let halt = b.constant(1).unwrap();
        let graph = verify(b.finish(halt, vec![value]), &policy()).unwrap();
        assert_eq!(
            execute(&graph, &Limits::default()).unwrap_err().code,
            Code::Constraint
        );
    }
    let mut b = Builder::new();
    let a = b.constant(10).unwrap();
    let c = b.constant(1).unwrap();
    let bad = b.node(Domain::BINARY, Op::Add(a, c)).unwrap();
    let graph = verify(b.finish(c, vec![bad]), &policy()).unwrap();
    assert_eq!(
        execute(&graph, &Limits::default()).unwrap_err().code,
        Code::Constraint
    );
}

#[test]
fn indirect_bounds_and_conflicting_writes_fail_closed() {
    let mut b = Builder::new();
    b.cell(Domain::WORD, 0).unwrap();
    let address = b.constant(u64::MAX).unwrap();
    let value = b.node(Domain::WORD, Op::Load(address)).unwrap();
    let halt = b.constant(1).unwrap();
    let graph = verify(b.finish(halt, vec![value]), &policy()).unwrap();
    assert_eq!(
        execute(&graph, &Limits::default()).unwrap_err().code,
        Code::Memory
    );
    for (address, expected) in [(0, Code::Constraint), (999, Code::Memory)] {
        let mut b = Builder::new();
        b.cell(Domain::BINARY, 0).unwrap();
        let zero = b.constant(0).unwrap();
        let one = b.constant(1).unwrap();
        let addr = b.constant(address).unwrap();
        b.transition(addr, one, one).unwrap();
        b.transition(addr, one, one).unwrap();
        let graph = verify(b.finish(zero, vec![]), &policy()).unwrap();
        assert_eq!(
            execute(&graph, &Limits::default()).unwrap_err().code,
            expected
        );
    }
}

#[test]
fn inactive_transitions_do_not_write_and_selection_is_eager() {
    let mut b = Builder::new();
    b.cell(Domain::BINARY, 0).unwrap();
    let halt = b.anchor(0).unwrap();
    let zero = b.constant(0).unwrap();
    let one = b.constant(1).unwrap();
    let invalid_address = b.constant(999).unwrap();
    b.transition(invalid_address, one, zero).unwrap();
    b.transition(zero, one, one).unwrap();
    assert_eq!(run(b.finish(halt, vec![halt])).outputs, vec![1]);
    let mut b = Builder::new();
    let zero = b.constant(0).unwrap();
    let one = b.constant(1).unwrap();
    let unsafe_arm = b.node(Domain::WORD, Op::Div(one, zero)).unwrap();
    let selected = b
        .node(Domain::WORD, Op::Select(one, one, unsafe_arm))
        .unwrap();
    let graph = verify(b.finish(one, vec![selected]), &policy()).unwrap();
    assert_eq!(
        execute(&graph, &Limits::default()).unwrap_err().code,
        Code::Constraint
    );
}
