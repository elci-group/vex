# Vex

Vex is an experimental machine-native computational language prototype implementing
a bounded reference profile of VEX-TD-001. Programs are dependency graphs defining
transformations of a state vector. Their canonical executable representation is a
versioned `.vex` binary; no textual Vex source, lexer, or parser exists.

This is Phase 0/1 architectural exploration, pending programme-owner ratification.
It is not an enterprise release or evidence of a performance advantage.

The implementation is deliberately consolidated into one Rust package with separate
model, format, builder, verifier, runtime, optimizer, and inspection modules. It is
independent of Goya. The package has its own workspace to avoid inheriting unrelated
configuration from the parent directory. No licensing grant is asserted; licensing
remains subject to programme governance.

## Try it

With a stable Rust toolchain and the locked dependencies available:

```sh
cargo test --locked --all-targets
cargo run --locked -- demo artifacts/factorial.vex
cargo run --locked -- demo-counter 7 artifacts/counter.vex
cargo run --locked -- run artifacts/counter.vex --memory
cargo run --locked -- inspect artifacts/factorial.vex
cargo run --locked -- verify artifacts/factorial.vex --memory
cargo run --locked -- run artifacts/factorial.vex --memory --trace 6
cargo run --locked -- optimize artifacts/factorial.vex artifacts/factorial-opt.vex --memory
cargo run --locked -- run artifacts/factorial-opt.vex --memory
```

The factorial example outputs `[120, 120]` after five simultaneous state transitions.
The second output is an indirect memory read. `demo` constructs the graph using the
Rust builder API, serializes it directly, and refuses to overwrite an existing file.
Choose fresh output paths when repeating artifact creation. `artifacts/` is included
as a working destination. `inspect` does not execute the program. `run` and `verify`
deny required state capabilities unless the host supplies `--memory`.

`demo-counter N FILE` constructs the guarded counter-machine graph directly. For
N=7, it returns `[0, 8, 2]` in 10 epochs. It needs no intermediate source text.

Execution has default ceilings of 10,000 transitions between epochs, 1,000,000 node
and transition evaluations, and 65,536 isolated cells. The CLI accepts `--ticks N`,
`--operations N`, and `--trace N`. No external operations are implemented or granted.
The library additionally exposes cell and inventory limits. Traces record bounded
state writes and report truncation.

## Machine construction

```rust
use vex::{Builder, Domain, Op, Policy, Limits, verify, execute, format};

let mut b = Builder::new();
let a = b.constant(6)?;
let c = b.constant(7)?;
let product = b.node(Domain::WORD, Op::Mul(a, c))?;
let halt = b.constant(1)?;
let program = b.finish(halt, vec![product]);
let bytes = format::encode(&program, &[])?;
let decoded = format::decode(&bytes)?;
let verified = verify(decoded.program, &Policy::default())?;
let result = execute(&verified, &Limits::default())?;
assert_eq!(result.outputs, vec![42]);
# Ok::<(), vex::Error>(())
```

Builder output is untrusted until verified. Representation metadata specifies exact
unsigned 64-bit interpretation and closed value boundaries. There are no source
type declarations or implicit reinterpretation. Every derived value is checked.
`Select` is eager: both arms are graph dependencies. Guard unsafe arithmetic in its
operands, as demonstrated by `demo::transfer`, rather than assuming lazy branches.

`demo::counter_machine(n)` is a runnable guarded state-machine example that returns
`[0, n+1, 2]` in `n+3` epochs. It exercises a different control-flow pattern from the
factorial sample and provides a small witness for the documented state semantics.

The optimizer folds constant operations only when checked evaluation succeeds and
the result fits the original boundary, then performs exact common-subexpression
elimination. It returns an entity identity map and retains trapping operations and
all distinct computations. It does not yet implement structural differential
containers or curve execution.

## Specification and verification

- [Reference semantics and completeness construction](docs/semantics.md)
- [Canonical binary format v1](docs/binary.md)
- [Directive acceptance and roadmap status](docs/acceptance.md)

```sh
deliver --spec deliver.toml --strict --allow-commands
uni --fail-under 80 .
```

The initial Deliver gate passes. The full `uni` snapshot scores 73/100 and fails
the 80-point gate, with adapter scope defects and outstanding governance and
observability findings. See the [validation status](docs/acceptance.md#prototype-validation-snapshot).

The tests cover binary construction and execution, arithmetic boundaries, recurrence,
atomic transitions, indirect addressing, domain/capability/resource failures,
deterministic serialization, hint-independent semantic hashes, optimization parity,
all truncated artifact prefixes, byte corruption, adversarial rehashed payloads, and
10,000 deterministic malformed-input mutations. The mutation loop is a smoke fuzzer;
coverage-guided fuzzing and independent security review remain future work.

SHA-256 detects changes; it does not authenticate authors. Signing, provenance trust,
OS process isolation, native AOT/JIT, heterogeneous execution, external I/O, real
differential reconstruction, curve computation, translators, and comparative
benchmarks are not implemented. No numerical target from the directive is claimed.
