// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

//! Host-side admission queue. Execution stays on the reference interpreter.
use crate::format::semantic_hash;
use crate::model::{Code, Error, Program, Result};
use crate::runtime::{execute, Execution, Limits};
use crate::verify::{verify, Policy};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// One admitted run of a verified programme. The hash is computed here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Admission {
    pub job_id: u64,
    pub generation: u64,
    pub semantic_hash: [u8; 32],
    pub memory_charge: u64,
    pub speculative: bool,
}

#[derive(Debug)]
struct Pending {
    admission: Admission,
    program: Program,
    policy: Policy,
}

/// Pending jobs for the current generation. Results are retained until polled.
#[derive(Debug)]
pub struct Queue {
    capacity: usize,
    memory_budget: u64,
    generation: u64,
    pending: VecDeque<Pending>,
    held: BTreeMap<(u64, u64), Result<Execution>>,
    taken: BTreeSet<(u64, u64)>,
}

impl Queue {
    /// Generation starts at 1. `capacity` counts pending jobs, not retained results.
    pub fn new(capacity: usize, memory_budget: u64) -> Self {
        Self {
            capacity,
            memory_budget,
            generation: 1,
            pending: VecDeque::new(),
            held: BTreeMap::new(),
            taken: BTreeSet::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.pending.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }

    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn admit(
        &mut self,
        program: Program,
        job_id: u64,
        speculative: bool,
        policy: &Policy,
    ) -> Result<Admission> {
        let verified = verify(program, policy)?;
        let program = verified.program().clone();
        let hash = semantic_hash(&program)?;
        if let Some(job) = self.pending.iter().find(|job| {
            job.admission.job_id == job_id && job.admission.generation == self.generation
        }) {
            return Ok(job.admission);
        }
        let memory_charge = (program.cells.len() as u64) * 8;
        let pending_charge: u64 = self
            .pending
            .iter()
            .map(|job| job.admission.memory_charge)
            .sum();
        let over_budget = memory_charge > self.memory_budget
            || pending_charge
                .checked_add(memory_charge)
                .map(|total| total > self.memory_budget)
                .unwrap_or(true);
        if over_budget {
            return Err(Error::new(Code::Resource, "memory budget exceeded"));
        }
        if self.pending.len() >= self.capacity {
            return Err(Error::new(Code::Resource, "job capacity exceeded"));
        }
        let admission = Admission {
            job_id,
            generation: self.generation,
            semantic_hash: hash,
            memory_charge,
            speculative,
        };
        let job = Pending {
            admission,
            program,
            policy: policy.clone(),
        };
        if speculative {
            self.pending.push_back(job);
        } else {
            // Mandatory work stays ahead of speculative work; each class keeps admission order.
            let index = self
                .pending
                .iter()
                .position(|job| job.admission.speculative)
                .unwrap_or(self.pending.len());
            self.pending.insert(index, job);
        }
        Ok(admission)
    }

    pub fn execute_next(&mut self, limits: &Limits) -> Result<Execution> {
        let Some(job) = self.pending.pop_front() else {
            return Err(Error::new(Code::Resource, "no pending job"));
        };
        let key = (job.admission.generation, job.admission.job_id);
        let result = verify(job.program, &job.policy).and_then(|graph| execute(&graph, limits));
        self.held.insert(key, result.clone());
        result
    }

    pub fn poll(&mut self, job_id: u64) -> Result<Execution> {
        let key = (self.generation, job_id);
        if let Some(result) = self.held.remove(&key) {
            self.taken.insert(key);
            return result;
        }
        if self.taken.contains(&key) {
            return Err(Error::new(Code::Constraint, "job result already taken"));
        }
        Err(Error::new(Code::Dependency, "unknown job"))
    }

    pub fn recover(&mut self) {
        self.generation += 1;
        self.pending.clear();
        self.held.clear();
        self.taken.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::MEMORY;
    use crate::{execute, verify, Builder, Code, Domain, Limits, Op, Policy};

    fn policy() -> Policy {
        Policy {
            granted_capabilities: MEMORY,
            ..Policy::default()
        }
    }

    fn product(left: u64, right: u64) -> Program {
        let mut builder = Builder::new();
        let a = builder.constant(left).unwrap();
        let b = builder.constant(right).unwrap();
        let value = builder.node(Domain::WORD, Op::Mul(a, b)).unwrap();
        let halt = builder.constant(1).unwrap();
        builder.finish(halt, vec![value])
    }

    fn anchored(initial: u64) -> Program {
        let mut builder = Builder::new();
        let cell = builder.cell(Domain::WORD, initial).unwrap();
        let value = builder.anchor(cell).unwrap();
        let halt = builder.constant(1).unwrap();
        builder.finish(halt, vec![value])
    }

    #[test]
    fn admitted_job_matches_reference_execution() {
        let program = product(6, 7);
        let limits = Limits::default();
        let verified = verify(program.clone(), &Policy::default()).unwrap();
        let reference = execute(&verified, &limits).unwrap();
        let mut queue = Queue::new(2, 0);
        let admission = queue
            .admit(program.clone(), 1, false, &Policy::default())
            .unwrap();
        assert_eq!(admission.job_id, 1);
        assert_eq!(admission.generation, 1);
        assert_eq!(admission.memory_charge, 0);
        assert!(!admission.speculative);
        assert_eq!(admission.semantic_hash, semantic_hash(&program).unwrap());
        let ran = queue.execute_next(&limits).unwrap();
        assert_eq!(ran.outputs, reference.outputs);
        assert_eq!(ran, reference);
        assert!(queue.execute_next(&limits).is_err());
    }

    #[test]
    fn duplicate_pending_job_id_does_not_grow_the_queue() {
        let program = product(6, 7);
        let mut queue = Queue::new(1, 0);
        let first = queue
            .admit(program.clone(), 9, false, &Policy::default())
            .unwrap();
        let second = queue.admit(program, 9, true, &Policy::default()).unwrap();
        assert_eq!(first, second);
        assert_eq!(queue.len(), 1);
        assert!(!second.speculative);
    }

    #[test]
    fn poll_returns_one_result() {
        let mut queue = Queue::new(2, 0);
        queue
            .admit(product(6, 7), 3, false, &Policy::default())
            .unwrap();
        let ran = queue.execute_next(&Limits::default()).unwrap();
        let polled = queue.poll(3).unwrap();
        assert_eq!(polled.outputs, ran.outputs);
        assert_eq!(polled, ran);
        let again = queue.poll(3).unwrap_err();
        let unknown = queue.poll(4).unwrap_err();
        assert_eq!(again.code, Code::Constraint);
        assert_eq!(unknown.code, Code::Dependency);
        assert_ne!(again, unknown);
    }

    #[test]
    fn rejected_programme_is_not_enqueued() {
        let mut queue = Queue::new(2, 64);
        let error = queue
            .admit(anchored(1), 1, false, &Policy::default())
            .unwrap_err();
        assert_eq!(error.code, Code::Capability);
        assert_eq!(queue.len(), 0);
        assert!(queue.execute_next(&Limits::default()).is_err());
    }

    #[test]
    fn memory_budget_and_capacity_reject_overflow() {
        let program = anchored(4);
        assert_eq!((program.cells.len() as u64) * 8, 8);

        let mut queue = Queue::new(4, 7);
        let too_large = queue
            .admit(program.clone(), 1, false, &policy())
            .unwrap_err();
        assert_eq!(too_large.code, Code::Resource);
        assert_eq!(queue.len(), 0);

        let mut queue = Queue::new(4, 8);
        queue.admit(program.clone(), 1, false, &policy()).unwrap();
        let budget = queue
            .admit(program.clone(), 2, false, &policy())
            .unwrap_err();
        assert_eq!(budget.code, Code::Resource);
        assert_eq!(budget.message, "memory budget exceeded");
        assert_eq!(queue.len(), 1);
        queue.execute_next(&Limits::default()).unwrap();
        queue.admit(program.clone(), 3, false, &policy()).unwrap();
        assert_eq!(queue.len(), 1);

        let mut queue = Queue::new(1, 64);
        queue.admit(program.clone(), 1, false, &policy()).unwrap();
        let capacity = queue.admit(program, 2, false, &policy()).unwrap_err();
        assert_eq!(capacity.code, Code::Resource);
        assert_eq!(capacity.message, "job capacity exceeded");
        assert_eq!(queue.len(), 1);
        assert_ne!(budget.message, capacity.message);
    }

    #[test]
    fn speculative_job_runs_only_when_no_mandatory_job_is_pending() {
        let mut queue = Queue::new(4, 0);
        let limits = Limits::default();
        queue
            .admit(product(2, 3), 1, true, &Policy::default())
            .unwrap();
        queue
            .admit(product(6, 7), 2, false, &Policy::default())
            .unwrap();
        queue
            .admit(product(3, 3), 3, false, &Policy::default())
            .unwrap();
        queue
            .admit(product(4, 5), 4, true, &Policy::default())
            .unwrap();
        assert_eq!(queue.execute_next(&limits).unwrap().outputs, vec![42]);
        assert_eq!(queue.execute_next(&limits).unwrap().outputs, vec![9]);
        assert_eq!(queue.execute_next(&limits).unwrap().outputs, vec![6]);
        assert_eq!(queue.execute_next(&limits).unwrap().outputs, vec![20]);
        assert!(queue.is_empty());
    }

    #[test]
    fn recover_drops_pending_jobs_and_unpolled_results() {
        let program = product(6, 7);
        let mut queue = Queue::new(4, 0);
        let pending = queue
            .admit(program.clone(), 1, true, &Policy::default())
            .unwrap();
        assert_eq!(pending.generation, queue.generation());
        queue
            .admit(program.clone(), 2, false, &Policy::default())
            .unwrap();
        let ran = queue.execute_next(&Limits::default()).unwrap();
        assert_eq!(ran.outputs, vec![42]);
        assert_eq!(queue.len(), 1);
        queue.recover();
        assert_eq!(queue.generation(), 2);
        assert_eq!(queue.len(), 0);
        let dropped_pending = queue.poll(1).unwrap_err();
        let dropped_result = queue.poll(2).unwrap_err();
        assert_eq!(dropped_pending.code, Code::Dependency);
        assert_eq!(dropped_result.code, Code::Dependency);
        assert!(queue.execute_next(&Limits::default()).is_err());
        let next = queue.admit(program, 1, false, &Policy::default()).unwrap();
        assert_eq!(next.generation, 2);
        assert_eq!(queue.len(), 1);
    }
}
