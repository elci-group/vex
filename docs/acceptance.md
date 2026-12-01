# VEX-TD-001 implementation status

This is an architectural prototype, not programme-owner ratification. Phase 0 and
Phase 1 have concrete deliverables but neither programme exit gate is declared
approved. All later phases remain open. The provided directive governs the
research intent; the reference semantics and binary documents record the narrower
implementation decisions made here. The `.vex` extension, graph ontology subset,
Rust packaging and exact-word domain are provisional choices.

| Directive criterion | Evidence and limit |
| --- | --- |
| Native semantics formally specified | Mathematical state-transition definition in semantics.md; external review/mechanisation pending |
| Computational completeness | Constructive ideal-model Turing-machine reduction; finite executable profile and no universal-machine fixture |
| Deterministic versioned binary | Implemented v1, canonical ordering, semantic/physical SHA-256 separation; roundtrip tests |
| No textual source required | Builder -> binary -> decoder -> verifier -> runtime CLI/API tests |
| Invalid artifacts safely rejected | Truncation, mutation, repaired-hash adversarial inputs and bounded decoder; independent audit pending |
| Unambiguous operational domains | Fixed exact unsigned64 interpretation and checked closed boundaries; other representations deferred |
| Memory isolation/capabilities | Private state vector, checked addressing, explicit host MEMORY grant, no external operations; OS isolation deferred |
| Resource limits | Inventory, byte, epoch, operation, cell and trace bounds; wall-clock watchdog deferred |
| Optimization/differentials | CSE proof argument and recurrence parity tests; differential reconstruction not implemented |
| Interpreter conformance | Repository-owned conformance suite; no independent implementation or official ratified suite |
| Native backend parity | Not implemented |
| Heterogeneous parity | No supported heterogeneous backends; no parity claim |
| Reproducibility | Deterministic graph scheduling, serialization, execution and traces tested; release reproducibility deferred |
| Machine construction documentation | README API and two direct synthesis examples |
| Independent diagnostic tooling | Entity IDs, boundaries, dependencies, capabilities, state and write traces; debugger/graph UI deferred |
| Security fuzzing/malformed input | 10,000 deterministic mutation cases and targeted malformed tests; coverage-guided fuzzing deferred |
| Reproducible benchmarking | No comparative performance results; all directive targets remain hypotheses |
| Compatibility/release governance | Experimental format reject rules only; licensing, compatibility policy and release approval pending |

## Verification gate coverage

V01 container integrity, V02 entity validity, V03 dependency correctness, V04 domain
checks (including runtime guards), V05 VM memory/capability safety, and V06 bounded
resources have prototype implementations. V08 covers only exact CSE with a proof
argument and tests. V10 covers deterministic content hashes and execution, not
authenticated provenance. V07 differential reconstruction and V09 backend
conformance are not implemented. Failed mandatory implemented gates fail closed.

## Next work requiring explicit engineering milestones

1. Review/ratify semantics and format; mechanise the completeness reduction and
   build a universal-machine conformance fixture or formal reference model.
2. Add independent conformance vectors and coverage-guided fuzzing; define a
   static-verification-only profile and a process-isolated execution harness.
3. Implement one CPU native lowering with reference-runtime differential testing.
4. Measure matched baselines, retaining unsuccessful results; only then introduce
   cost-aware differentials, scheduling and exact curve candidates.
5. Define signing, authenticated provenance, revocation, compatibility, licensing
   and release governance before any enterprise-readiness claim.

GPU/NPU/distributed execution, Goya integration, external I/O, AOT/JIT, AI inference
efficiency and all percentage targets remain unimplemented or unmeasured. None is
represented by an empty crate or a successful placeholder gate.

## Prototype validation snapshot

The implementation passes 20 integration/conformance/malformed-input tests,
`cargo fmt --all -- --check`, Clippy with warnings denied, and the command-enabled
Deliver contract. The locally installed `dist/vex` constructs a 535-byte factorial
artifact and returns `[120,120]` in five epochs with 81 evaluations. Exact CSE parity
is tested on both stateless and recurrent graphs; the factorial demo itself contains
no duplicated nodes and is unchanged by CSE. These are smoke/conformance results,
not comparative performance benchmarks.

The full `uni --fail-under 80` analysis was run and **did not pass**: 73/100,
provisional. See `artifacts/uni-report.json` and `artifacts/validation.json`. Production
builder/diagnostic panic paths identified by its first run were removed and the
checks rerun. Remaining findings include test unwraps classified as production
panics, large initial-file hunks, observability controls, portability heuristics,
and unresolved licensing/governance. Its licensing adapter still scans the unrelated
parent repository (346,139 eligible files) even with explicit Vex Git environment
variables; its Poka prerequisite rejects an unsupported tool name, and Scrawny
cannot resolve HEAD in the isolated empty analysis context. No passing full-suite
quality gate or enterprise-readiness conclusion is claimed. The temporary analysis
Git database does not modify or commit the user's parent repository.
