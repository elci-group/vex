// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

use std::fmt;

pub type Id = u32;
pub type Result<T> = std::result::Result<T, Error>;
pub const MEMORY: u64 = 1;
pub const MAX_CELLS: usize = 65_536;
pub const MAX_NODES: usize = 65_536;
pub const MAX_TRANSITIONS: usize = 65_536;
pub const MAX_OUTPUTS: usize = 256;

/// Closed representational boundary; metadata constrains values, not declarations.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Domain {
    pub min: u64,
    pub max: u64,
}

impl Domain {
    pub const WORD: Self = Self {
        min: 0,
        max: u64::MAX,
    };
    pub const BINARY: Self = Self { min: 0, max: 1 };
    pub const fn contains(self, value: u64) -> bool {
        self.min <= value && value <= self.max
    }
    pub const fn valid(self) -> bool {
        self.min <= self.max
    }
    pub const fn binary(self) -> bool {
        self.valid() && self.max <= 1
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Op {
    Constant(u64),
    Anchor(u32),
    Load(Id),
    Add(Id, Id),
    Sub(Id, Id),
    Mul(Id, Id),
    Div(Id, Id),
    Rem(Id, Id),
    Equal(Id, Id),
    Less(Id, Id),
    Select(Id, Id, Id),
}

impl Op {
    /// Same-epoch bonds. State feedback occurs only across epoch boundaries.
    pub fn inputs(&self) -> Vec<Id> {
        match *self {
            Self::Constant(_) | Self::Anchor(_) => vec![],
            Self::Load(a) => vec![a],
            Self::Add(a, b)
            | Self::Sub(a, b)
            | Self::Mul(a, b)
            | Self::Div(a, b)
            | Self::Rem(a, b)
            | Self::Equal(a, b)
            | Self::Less(a, b) => vec![a, b],
            Self::Select(c, a, b) => vec![c, a, b],
        }
    }

    pub fn remap(&self, mut f: impl FnMut(Id) -> Id) -> Self {
        match *self {
            Self::Constant(v) => Self::Constant(v),
            Self::Anchor(a) => Self::Anchor(a),
            Self::Load(a) => Self::Load(f(a)),
            Self::Add(a, b) => Self::Add(f(a), f(b)),
            Self::Sub(a, b) => Self::Sub(f(a), f(b)),
            Self::Mul(a, b) => Self::Mul(f(a), f(b)),
            Self::Div(a, b) => Self::Div(f(a), f(b)),
            Self::Rem(a, b) => Self::Rem(f(a), f(b)),
            Self::Equal(a, b) => Self::Equal(f(a), f(b)),
            Self::Less(a, b) => Self::Less(f(a), f(b)),
            Self::Select(c, a, b) => Self::Select(f(c), f(a), f(b)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: Id,
    pub domain: Domain,
    pub op: Op,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub domain: Domain,
    pub initial: u64,
}

/// An enabled transition replaces one coordinate of the state vector atomically.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Transition {
    pub address: Id,
    pub value: Id,
    pub guard: Id,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Program {
    pub capabilities: u64,
    pub cells: Vec<Cell>,
    pub nodes: Vec<Node>,
    pub transitions: Vec<Transition>,
    pub halt: Id,
    pub outputs: Vec<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    Container,
    Structure,
    Dependency,
    Domain,
    Memory,
    Resource,
    Unsupported,
    Capability,
    Constraint,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub code: Code,
    pub entity: Option<Id>,
    pub message: String,
}

impl Error {
    pub fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            entity: None,
            message: message.into(),
        }
    }
    pub fn at(mut self, entity: Id) -> Self {
        self.entity = Some(entity);
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.code)?;
        if let Some(id) = self.entity {
            write!(f, " at entity {id}")?;
        }
        write!(f, ": {}", self.message)
    }
}
impl std::error::Error for Error {}
