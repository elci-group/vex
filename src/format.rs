// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

//! Strict little-endian canonical container. SHA-256 provides integrity, not trust.
use crate::{
    model::*,
    verify::{verify, Policy},
};
use sha2::{Digest, Sha256};

pub const HEADER_SIZE: usize = 88;
pub const MAX_CONTAINER: usize = 8 * 1024 * 1024;
pub const MAX_HINTS: usize = 65_536;
const MAGIC: &[u8; 4] = b"VEX\0";
const VERSION: u16 = 1;

fn bad(message: &str) -> Error {
    Error::new(Code::Container, message)
}
fn u32le(out: &mut Vec<u8>, value: u32) {
    out.extend(value.to_le_bytes());
}
fn u64le(out: &mut Vec<u8>, value: u64) {
    out.extend(value.to_le_bytes());
}

fn payload(p: &Program) -> Vec<u8> {
    let mut out = Vec::new();
    u32le(&mut out, p.cells.len() as u32);
    for c in &p.cells {
        u64le(&mut out, c.domain.min);
        u64le(&mut out, c.domain.max);
        u64le(&mut out, c.initial);
    }
    let mut nodes: Vec<_> = p.nodes.iter().collect();
    nodes.sort_by_key(|n| n.id);
    u32le(&mut out, nodes.len() as u32);
    for n in nodes {
        u32le(&mut out, n.id);
        u64le(&mut out, n.domain.min);
        u64le(&mut out, n.domain.max);
        let (tag, args) = match n.op {
            Op::Constant(v) => {
                out.push(0);
                u64le(&mut out, v);
                continue;
            }
            Op::Anchor(c) => (1, vec![c]),
            Op::Load(a) => (2, vec![a]),
            Op::Add(a, b) => (3, vec![a, b]),
            Op::Sub(a, b) => (4, vec![a, b]),
            Op::Mul(a, b) => (5, vec![a, b]),
            Op::Div(a, b) => (6, vec![a, b]),
            Op::Rem(a, b) => (7, vec![a, b]),
            Op::Equal(a, b) => (8, vec![a, b]),
            Op::Less(a, b) => (9, vec![a, b]),
            Op::Select(c, a, b) => (10, vec![c, a, b]),
        };
        out.push(tag);
        for arg in args {
            u32le(&mut out, arg);
        }
    }
    let mut transitions = p.transitions.clone();
    transitions.sort();
    u32le(&mut out, transitions.len() as u32);
    for t in transitions {
        u32le(&mut out, t.address);
        u32le(&mut out, t.value);
        u32le(&mut out, t.guard);
    }
    u32le(&mut out, p.halt);
    u32le(&mut out, p.outputs.len() as u32);
    for id in &p.outputs {
        u32le(&mut out, *id);
    }
    out
}

fn hash_semantics(capabilities: u64, bytes: &[u8]) -> [u8; 32] {
    let mut hash = Sha256::new();
    hash.update(b"VEX-semantic-v1\0");
    hash.update(capabilities.to_le_bytes());
    hash.update(bytes);
    hash.finalize().into()
}

fn structural(p: Program) -> Result<()> {
    verify(
        p,
        &Policy {
            granted_capabilities: MEMORY,
            ..Policy::default()
        },
    )
    .map(|_| ())
}

pub fn semantic_hash(p: &Program) -> Result<[u8; 32]> {
    structural(p.clone())?;
    Ok(hash_semantics(p.capabilities, &payload(p)))
}

pub fn encode(p: &Program, hints: &[u8]) -> Result<Vec<u8>> {
    structural(p.clone())?;
    if hints.len() > MAX_HINTS {
        return Err(bad("hint inventory too large"));
    }
    let data = payload(p);
    if HEADER_SIZE + data.len() + hints.len() > MAX_CONTAINER {
        return Err(bad("container too large"));
    }
    let mut out = Vec::new();
    out.extend(MAGIC);
    out.extend(VERSION.to_le_bytes());
    out.extend((HEADER_SIZE as u16).to_le_bytes());
    u64le(&mut out, p.capabilities);
    u32le(&mut out, data.len() as u32);
    u32le(&mut out, hints.len() as u32);
    out.extend(hash_semantics(p.capabilities, &data));
    let mut physical = Sha256::new();
    physical.update(&out);
    physical.update(&data);
    physical.update(hints);
    out.extend(physical.finalize());
    out.extend(data);
    out.extend(hints);
    Ok(out)
}

struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}
impl<'a> Reader<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N]> {
        let end = self
            .cursor
            .checked_add(N)
            .ok_or_else(|| bad("offset overflow"))?;
        let bytes = self
            .bytes
            .get(self.cursor..end)
            .ok_or_else(|| bad("truncated inventory"))?;
        self.cursor = end;
        bytes.try_into().map_err(|_| bad("invalid field width"))
    }
    fn word(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.take()?))
    }
    fn id(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take()?))
    }
    fn count(&mut self, max: usize) -> Result<usize> {
        let count = self.id()? as usize;
        if count > max {
            return Err(bad("inventory count exceeds format limit"));
        }
        Ok(count)
    }
    fn domain(&mut self) -> Result<Domain> {
        Ok(Domain {
            min: self.word()?,
            max: self.word()?,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Decoded {
    pub program: Program,
    pub hints: Vec<u8>,
    pub semantic_hash: [u8; 32],
}

pub fn decode(bytes: &[u8]) -> Result<Decoded> {
    if bytes.len() < HEADER_SIZE || bytes.len() > MAX_CONTAINER {
        return Err(bad("invalid container size"));
    }
    let mut r = Reader { bytes, cursor: 0 };
    if &r.take::<4>()? != MAGIC {
        return Err(bad("invalid magic"));
    }
    if u16::from_le_bytes(r.take()?) != VERSION {
        return Err(Error::new(
            Code::Unsupported,
            "unsupported container version",
        ));
    }
    if u16::from_le_bytes(r.take()?) as usize != HEADER_SIZE {
        return Err(bad("invalid header length"));
    }
    let capabilities = r.word()?;
    let semantic_len = r.count(MAX_CONTAINER)?;
    let hints_len = r.count(MAX_HINTS)?;
    let semantic_hash = r.take::<32>()?;
    let physical_hash = r.take::<32>()?;
    let end = HEADER_SIZE
        .checked_add(semantic_len)
        .ok_or_else(|| bad("section overflow"))?;
    if end.checked_add(hints_len) != Some(bytes.len()) {
        return Err(bad("invalid section lengths or trailing bytes"));
    }
    let mut hash = Sha256::new();
    hash.update(&bytes[..56]);
    hash.update(&bytes[HEADER_SIZE..]);
    if hash.finalize()[..] != physical_hash {
        return Err(bad("physical integrity mismatch"));
    }
    let data = &bytes[HEADER_SIZE..end];
    if hash_semantics(capabilities, data) != semantic_hash {
        return Err(bad("semantic integrity mismatch"));
    }
    let mut r = Reader {
        bytes: data,
        cursor: 0,
    };
    let mut p = Program {
        capabilities,
        ..Program::default()
    };
    for _ in 0..r.count(MAX_CELLS)? {
        p.cells.push(Cell {
            domain: r.domain()?,
            initial: r.word()?,
        });
    }
    for _ in 0..r.count(MAX_NODES)? {
        let id = r.id()?;
        let domain = r.domain()?;
        let op = match r.take::<1>()?[0] {
            0 => Op::Constant(r.word()?),
            1 => Op::Anchor(r.id()?),
            2 => Op::Load(r.id()?),
            3 => Op::Add(r.id()?, r.id()?),
            4 => Op::Sub(r.id()?, r.id()?),
            5 => Op::Mul(r.id()?, r.id()?),
            6 => Op::Div(r.id()?, r.id()?),
            7 => Op::Rem(r.id()?, r.id()?),
            8 => Op::Equal(r.id()?, r.id()?),
            9 => Op::Less(r.id()?, r.id()?),
            10 => Op::Select(r.id()?, r.id()?, r.id()?),
            _ => return Err(Error::new(Code::Unsupported, "unknown operation identifier").at(id)),
        };
        if p.nodes.last().is_some_and(|n| n.id >= id) {
            return Err(bad("entities not in canonical order"));
        }
        p.nodes.push(Node { id, domain, op });
    }
    for _ in 0..r.count(MAX_TRANSITIONS)? {
        let t = Transition {
            address: r.id()?,
            value: r.id()?,
            guard: r.id()?,
        };
        if p.transitions.last().is_some_and(|previous| previous > &t) {
            return Err(bad("transitions not in canonical order"));
        }
        p.transitions.push(t);
    }
    p.halt = r.id()?;
    for _ in 0..r.count(MAX_OUTPUTS)? {
        p.outputs.push(r.id()?);
    }
    if r.cursor != data.len() {
        return Err(bad("trailing semantic data"));
    }
    // Ingestion verifies graph validity; host authorization is still mandatory.
    structural(p.clone())?;
    Ok(Decoded {
        program: p,
        hints: bytes[end..].to_vec(),
        semantic_hash,
    })
}

pub fn hex(hash: &[u8]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}
