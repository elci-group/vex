# Vex bounded reference semantics v0.1

Status: proposed experimental design decision for VEX-TD-001, not a ratified
programme-wide specification. Wire format version 1 describes this profile only.

## Ontology and mathematical objects

A program is P = (C, S0, N, B, U, h, O). C is a set of required capabilities;
S0 is a finite ordered vector of initial positions; N is an inventory of pure
transformation entities; B is the set of operand bonds embedded in N; U is an
unordered multiset of guarded coordinate transformations; h is a halt entity;
O is an ordered observation projection. An entity has a stable u32 identifier,
an operation and a closed representational boundary [min, max]. State coordinates
have stable anchor indices, initial values, and their own closed boundaries.

Position, vector, bond, boundary, anchor, and projection have concrete meanings here.
Direction and magnitude are the transformation and its operands, rather than stored
geometric coordinates. A field is the shared exact-word/capability/epoch context.
Convergence is dependency fan-in; divergence is selection or independent fan-out.
Separate wire entities for these concepts have not demonstrated necessity. Curves
and differential inventories are reserved for later research. No Euclidean geometry
is imposed on discrete state. The entire state vector transformation is semantic;
the format is not an encoding of a textual statement sequence.

The reference domain W = {0, ..., 2^64-1} has exact unsigned interpretation. An
entity boundary is a subset interval of W. Binary conditions have a valid interval
contained in {0,1}. Width and interpretation are fixed by this profile, never
guessed from bytes. Signed, floating, encoded sequence, and other domains require
future explicitly versioned profiles. Boundaries are operational metadata; the
prototype does not pretend that this eliminates machine representation information.

## Same-epoch resolution

For state S_t, evaluate every entity once in an acyclic dependency graph:

| Direction | Interpretation |
| --- | --- |
| Constant(v) | v |
| Anchor(k) | S_t[k] |
| Load(a) | S_t[value(a)], checked isolated address |
| Add/Sub/Mul(a,b) | Exact arithmetic; overflow or underflow fails |
| Div/Rem(a,b) | Unsigned quotient/remainder; zero divisor fails |
| Equal/Less(a,b) | Exact comparison, yielding 0 or 1 |
| Select(c,a,b) | a when c=1, otherwise b; all operands evaluated eagerly |

Every result must lie in the entity boundary. Every entity is evaluated even when
unobserved, an update guard is false, or h will evaluate to 1. Select is a total
value selector, not lazy control flow. For guarded decrement, compute
delta = Select(x>0,1,0), then x-delta. Do not place x-1 in an inactive branch.

The reference scheduler uses Kahn dependency resolution with the smallest available
entity ID first. Operand order is semantic, inventory storage order is not.
Dependency levels expose available concurrency; this interpreter runs them serially.
There is no instruction pointer, statement order, jump offset, or call stack in
the runtime. Sequential behavior is an explicit causal dependency or epoch bond.

## State transition and termination

After successful resolution, if value(h)=1, return the observations value(O), state
S_t, and execution counters. No writes occur on a halting epoch. Otherwise, for
each (address, value, guard) in U whose guard is 1, form a pending coordinate
replacement. Each address must be valid, each value must satisfy the destination
boundary, and no two enabled transitions may target the same coordinate. Even
identical competing writes fail. False guards suppress the write/address check,
but never suppress entity evaluation.

Validate the entire pending set before committing. Then:

    S_(t+1)[k] = pending[k] if present; otherwise S_t[k]

All reads use S_t; no transition observes another transition in the same epoch.
Epoch feedback supports recurrence, state machines, conditional control, and
indirect computation without allowing a same-epoch dependency cycle. A failure
returns no partial execution result, invokes no host side effects, and leaves the
immutable verified artifact unchanged. Independent runs allocate separate state.

## Constructive computational completeness of the ideal model

This paragraph defines an ideal extension W=N with arbitrary natural precision,
unbounded runtime and sufficient state. It is **not** the implemented wire profile.
We construct a simulation of any deterministic single-tape Turing machine with a
finite alphabet of b>=2 symbols numbered 0..b-1, blank=0, and finite control Q.

Use four natural-valued state coordinates (q,s,L,R): control state, current symbol,
and left/right tape stacks in radix b, nearest symbol as the least significant
digit. Infinitely many blank symbols are represented by the implicit leading zeros
of either stack. Initialize these coordinates from any finite input configuration.

For each machine rule (q_i,s_i) -> (q_j,w,move), construct the guard
g_i = Equal(q,q_i) * Equal(s,s_i). Products have boundary [0,1]. Determinism ensures
at most one guard is true. Each rule proposes four guarded coordinate replacements:

| Move | q' | s' | L' | R' |
| --- | --- | --- | --- | --- |
| Right | q_j | R rem b | b*L+w | R div b |
| Left | q_j | L rem b | L div b | b*R+w |
| Stay | q_j | w | L | R |

All rule expressions are total over naturals (b is nonzero). The halt entity is the
sum of mutually exclusive equality predicates for halting control states, with a
binary boundary. Missing non-halting rules may be completed with a transition to
a designated halting state. No runtime instruction selector or dynamic opcodes are
needed: guards and four-coordinate atomic replacement define the machine step.

Proof: base case is the encoded initial tape. Assume the four coordinates encode
the machine configuration after t steps. Exactly its applicable rule is enabled.
The radix push/pop identities in the table perform the write and head movement;
all other rules make no writes. Atomic replacement therefore encodes precisely
configuration t+1. Induction establishes step-for-step simulation until halt, and
non-halting machines produce unbounded recurrence. Since the construction accepts
any such machine, the ideal Vex model can simulate a universal Turing machine.

The finite reference implementation agrees with this construction only for runs
where **all eagerly evaluated intermediate values**, including inactive rules,
fit their boundaries and host budgets. It deliberately traps otherwise. It does
not claim finite-memory hardware is literally unbounded, nor ship an unbounded
integer runtime or a universal-machine fixture. Formal mechanisation and review
of this proof remain Phase 0 work.

The executable `demo::counter_machine(n)` is a smaller conformance witness. Its
three state coordinates are control state, x and y. It first increments x once,
then repeatedly decrements x and increments y until x reaches zero, then halts.
For every tested n from 0 through 64, the graph returns `[0,n+1,2]` after `n+3`
commits. It exercises finite control, state predicates, recurrence and guarded
updates through encoded graph operations. It supports confidence in those
semantics but is not a universal-machine execution or a mechanized proof of the
preceding reduction.

## Verification, authority and resource accounting

The decoder checks lengths before slicing or inventory growth; inventories have
fixed limits. The verifier checks unique IDs, existing operands, an acyclic graph,
valid boundaries and constants, binary conditions, valid anchors and observations,
supported capability bits, and host capability grants. Runtime guards discharge
remaining arithmetic, derived-boundary, dynamic-address, write-conflict and
destination-boundary obligations. There is no static-only execution profile yet.

The verified graph owns immutable input and its schedule. Each execution allocates
private values and state. MEMORY (bit 0) is required for any state inventory or
indirect load, and the host must grant it explicitly. No file, network, device,
process, syscall, or privileged operation is representable. Unknown capability bits
and operation tags fail closed. This is VM memory isolation, not OS process isolation.
This revision exposes a single bounded profile, not the directive's five profiles.

Budgets count one operation per evaluated entity and per inspected transition
(including false guards). The final halting epoch still costs entity evaluations.
The tick limit bounds commits, not observations. At tick limit T, S_T may be
evaluated and returned if halting; otherwise execution fails. A zero-operation
budget cannot execute even an initially halting graph. Inventory ceilings bound
work outside that counter. Trace requests are capped at 1,000,000 write records;
truncation preserves execution, and trace=0 disables capture. There is no wall-clock
watchdog; bounded operation count and inventories are the current controls.

Errors distinguish container corruption, invalid structure, missing/cyclic
dependencies, domain violations, unsafe memory references, exhausted resources,
unsupported features, denied capabilities, and dynamic constraint failures. Entity
IDs accompany attributable errors. The chosen first failing node is reproducible
for the reference scheduler. Failure attribution across future backends needs a
separately defined conformance policy.

## Exact optimization contract

CSE processes verified nodes in dependency order, replaces identical (boundary,
direction, remapped operands) nodes by the earliest encountered representative,
and rewrites all bonds, observations, and transitions. Constants and anchors are
included. It does not delete a unique unused entity or fold away fallible operations.
Induction on the DAG proves retained values equal their originals for every valid
state; the transition relation and observations consequently agree by induction
over epochs. A representative map preserves diagnostic correspondence.

Successful outputs, final state, tick count, and state-write traces are preserved
given sufficient budgets. Evaluation counts, physical/semantic graph identities,
budget exhaustion points, and first failure attribution may change. The semantic
hash identifies canonical structure, not the mathematical equivalence class of
all programs. CSE is not differential reconstruction and does not claim a speedup.

Before CSE, the optimizer may fold a node when every operand is already a proven
constant, checked evaluation succeeds, and the result is within that node's original
boundary. It replaces only that operation with a constant at the same entity ID.
Overflow, underflow, division/remainder by zero, and out-of-bound results are never
folded; the original operation remains executable and fails at runtime as before.
This preserves successful values and trapping behavior, while operation counts and
error attribution can change for safely folded operations.
