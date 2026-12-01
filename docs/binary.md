# Vex container version 1

Experimental encoding for the v0.1 bounded reference semantics. All integers are
unsigned and little-endian. There is no alignment padding, platform-sized integer,
native pointer, or textual executable content. Maximum artifact size: 8,388,608
bytes, including header and optional hints. Maximum hints: 65,536 bytes.

## Header

| Offset | Bytes | Meaning |
| --- | --- | --- |
| 0 | 4 | Magic: 56 45 58 00 (`VEX` followed by zero) |
| 4 | 2 | Format version: 1 |
| 6 | 2 | Header size: 88 |
| 8 | 8 | Required capabilities: only bit 0 (isolated MEMORY) supported |
| 16 | 4 | Semantic payload byte length |
| 20 | 4 | Hint inventory byte length |
| 24 | 32 | Semantic SHA-256 |
| 56 | 32 | Physical SHA-256 |
| 88 | variable | Semantic payload, then hints |

Lengths must account for exactly all bytes; overflow, truncation and trailing bytes
are rejected. Unknown versions and capabilities are unsupported, not interpreted
using fallback behavior. Operation identifiers are stable within version 1. Future
incompatible domain or inventory extensions require another version. Backward
compatibility beyond this experimental version has not been promised.

Semantic SHA-256 = SHA256(`VEX-semantic-v1\0` || capabilities_le64 || payload).
The prefix is exactly the 16 ASCII bytes including its terminal NUL. Physical
SHA-256 = SHA256(header[0..56] || payload || hints). The physical hash field itself
is excluded. Hints are opaque advisory bytes and never consulted by the verifier,
interpreter, or semantic hasher. Their contents and length cannot change semantic
identity. Neither hash is a signature, proof of trust, or equivalence theorem.

## Semantic payload in order

1. Cell count (u32, <=65,536), then each cell in anchor-index order:
   boundary minimum u64, maximum u64, initial value u64.
2. Entity count (u32, <=65,536), then entities in strictly increasing ID order:
   ID u32, boundary minimum u64, maximum u64, operation tag u8, operation data.
3. Transition count (u32, <=65,536), then each transition:
   address entity u32, value entity u32, guard entity u32. Sort lexicographically
   by this triple; duplicate triples are retained as semantically relevant writes.
4. Halt entity u32.
5. Output count (u32, <=256), then output entity IDs u32 in observation order.

Operand IDs are bonds; boundaries are constraints; initial positions are the state
inventory. This first consolidated layout intentionally does not implement the
directive's full independently addressable inventory table. There are no offsets
inside the payload: bounded cursors traverse exact-width records. Future
differential, signatures and provenance inventories are not silently reserved data.

| Tag | Direction | Data |
| --- | --- | --- |
| 0 | Constant | value u64 |
| 1 | Anchor | cell index u32 |
| 2 | Load | address entity u32 |
| 3 | Add | left u32, right u32 |
| 4 | Sub | left u32, right u32 |
| 5 | Mul | left u32, right u32 |
| 6 | Div | numerator u32, denominator u32 |
| 7 | Rem | numerator u32, denominator u32 |
| 8 | Equal | left u32, right u32 |
| 9 | Less | left u32, right u32 |
| 10 | Select | condition u32, true entity u32, false entity u32 |

Unknown tags are rejected. Nodes need not be listed in dependency order; ID order
is a canonical storage rule. The builder may assign IDs arbitrarily through direct
model construction; its convenience API allocates ascending IDs. Cell order, IDs,
output order and boundaries are semantic structural identity; no graph-isomorphism
normalization occurs. The encoder normalizes entity/transition ordering. The
decoder rejects noncanonical ordering and performs graph verification after
checking hashes. It does not grant execution capabilities; the caller must then
verify with its own host policy before executing.

Canonical programs with the same hints produce identical bytes. Changing a hint
only changes physical identity. Optimization may change semantic graph identity
while preserving computational outcomes. Recompute both hashes after structural
mutation and reverify: a valid checksum alone does not make a program executable.

## Independent golden vector

The conformance suite freezes the 82-byte payload for a stateless graph with entity
0 = Constant(7), boundary [7,7]; entity 1 = Constant(1), boundary [1,1]; halt=1,
outputs=[0]. Its semantic SHA-256 is
`e31d823bc4c8f89f83b959b1a792ab97daec4c2c144eb3e2821d91892617dc58`.
The payload was independently assembled with fixed-width integer packing, rather
than derived by roundtripping the Vex encoder. The full container is 170 bytes.
