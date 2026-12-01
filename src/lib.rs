// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

//! Vex's experimental v0.1 reference model. Native programs are graphs, not text.
pub mod builder;
pub mod demo;
pub mod format;
pub mod inspect;
pub mod job;
pub mod model;
pub mod opt;
pub mod runtime;
pub mod verify;

pub use builder::Builder;
pub use job::{Admission, Queue};
pub use model::{Code, Domain, Error, Id, Node, Op, Program, Result, Transition};
pub use runtime::{execute, Execution, Limits};
pub use verify::{verify, Policy, Verified};
