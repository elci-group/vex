# VEX-JOB-001 — Host-side job admission

**Status:** Admitted for implementation. This directive does not change the `.vex` binary, add a heterogeneous backend, or claim a speedup.
**Repository:** `/home/sal/vex`
**Depends on:** `format::semantic_hash`, `verify::verify`, `runtime::execute`.

## 1. Why this increment

Vex already verifies an exact unsigned-64 graph and runs it on the reference interpreter. It has no admission record that can name one run of that graph, pin the generation, and refuse a second execution of the same job.

VCPOGI's job descriptor needs that record before any GPU queue exists. This increment is the record. Execution stays `runtime::execute` on a `Verified` programme.

## 2. Record

A host-side job carries:

| Field | Meaning |
| --- | --- |
| `job_id` | Caller identity of this admission. |
| `generation` | Queue generation at admission. |
| `semantic_hash` | `format::semantic_hash` of the programme. |
| `memory_charge` | `cells.len() * 8` bytes of isolated state. |
| `speculative` | When true, the job yields to a mandatory job and is dropped on recovery. |

The programme bytes and the hash are not a new container version. Hints stay outside the semantic hash, as they do today.

## 3. Queue

Add `src/job.rs` and export it from `src/lib.rs`.

`Queue::new(capacity, memory_budget)` stores pending jobs in a `VecDeque`.

`admit(program, job_id, speculative, policy)`:

1. `verify` the programme with the supplied policy. Failure is the verifier's error.
2. Compute `semantic_hash`. A caller-supplied hash is not accepted.
3. Charge `cells.len() * 8`. Reject when the charge, or the sum of charges already pending, exceeds `memory_budget`.
4. Reject when `pending.len() == capacity`.
5. When `job_id` is already pending in the current generation, return the existing admission and do not enqueue a second copy.
6. Otherwise enqueue. Mandatory jobs sit ahead of speculative jobs. Relative order inside each class is admission order.

`execute_next(limits)` runs the front job through `verify` again and then `runtime::execute`. The result is retained once, keyed by `job_id` and generation. A second `execute_next` does not run that job again.

`poll(job_id)` returns the retained result once. A second poll is an error. An unknown id is a different error from an already-taken id.

`recover()` increments the generation, drops every pending job, and drops every unpolled result. A later poll of a dropped id fails. New admissions carry the new generation.

## 4. Tests

Cover:

- a verified programme admits and `execute_next` matches `runtime::execute` on the same graph;
- a second `admit` of the same `job_id` does not grow the queue;
- `poll` returns one result, and the second poll fails;
- a programme that fails `verify` is not enqueued;
- memory budget and capacity reject the overflowing admission;
- a speculative job runs only when no mandatory job is pending;
- `recover` drops a pending job and an unpolled result, and a later admission uses the next generation.

Use the existing builder. Do not add a fixture file. Do not add GPU, network, or `unsafe`.

## 5. Rejection

Native lowering, differential reconstruction, signing, and any device backend stay unimplemented, as `docs/acceptance.md` already records. No numerical target from VEX-TD-001 is claimed.
