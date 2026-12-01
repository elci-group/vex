// Copyright (c) 2026 Vex Contributors
// SPDX-License-Identifier: MIT

#![cfg(test)]
use sha2::{Digest, Sha256};
use vex::{demo, format, Code};

fn resign(bytes: &mut [u8]) {
    let len = u32::from_le_bytes(
        bytes[16..20]
            .try_into()
            .expect("Failed to convert bytes to u32 for length"),
    ) as usize;
    let mut hash = Sha256::new();
    hash.update(b"VEX-semantic-v1\0");
    hash.update(&bytes[8..16]);
    let Some(data) = bytes.get(88..88 + len) else {
        return;
    };
    hash.update(data);
    bytes[24..56].copy_from_slice(&hash.finalize());
    let mut hash = Sha256::new();
    hash.update(&bytes[..56]);
    hash.update(&bytes[88..]);
    bytes[56..88].copy_from_slice(&hash.finalize());
}

#[test]
fn every_truncated_prefix_and_single_byte_corruption_is_rejected() {
    let bytes = format::encode(
        &demo::factorial(5).expect("Failed to build factorial demo"),
        &[],
    )
    .expect("Failed to encode factorial demo");
    for end in 0..bytes.len() {
        assert!(format::decode(&bytes[..end]).is_err(), "prefix {end}");
    }
    for i in 0..bytes.len() {
        let mut corrupt = bytes.clone();
        corrupt[i] ^= 0x80;
        assert!(format::decode(&corrupt).is_err(), "byte {i}");
    }
    let mut trailing = bytes;
    trailing.push(0);
    assert!(format::decode(&trailing).is_err());
}

#[test]
fn recomputed_integrity_does_not_replace_semantic_verification() {
    let bytes = format::encode(
        &demo::factorial(5).expect("Failed to build factorial demo"),
        &[],
    )
    .expect("Failed to encode factorial demo");
    // Cell count is read before any per-cell allocation.
    let mut huge = bytes.clone();
    huge[88..92].copy_from_slice(&u32::MAX.to_le_bytes());
    resign(&mut huge);
    assert_eq!(format::decode(&huge).unwrap_err().code, Code::Container);
    // Three 24-byte cells, node count, then first node: ID + domain + tag.
    let first = 88 + 4 + 3 * 24 + 4;
    let mut unknown = bytes.clone();
    unknown[first + 20] = 255;
    resign(&mut unknown);
    assert_eq!(
        format::decode(&unknown).unwrap_err().code,
        Code::Unsupported
    );
    let mut invalid = bytes.clone();
    invalid[first + 21..first + 25].copy_from_slice(&999u32.to_le_bytes());
    resign(&mut invalid);
    assert_eq!(format::decode(&invalid).unwrap_err().code, Code::Memory);
    let mut domain = bytes;
    domain[92..100].copy_from_slice(&2u64.to_le_bytes());
    resign(&mut domain);
    assert_eq!(format::decode(&domain).unwrap_err().code, Code::Domain);
}

#[test]
fn deterministic_malformed_input_smoke_fuzz_never_panics() {
    let valid = format::encode(&demo::factorial(5).unwrap(), &[]).unwrap();
    let mut seed = 0xa5a5_1234_9876_fedcu64;
    for i in 0..10_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let mut bytes = if i % 2 == 0 {
            valid.clone()
        } else {
            vec![0; (seed as usize) % 1024]
        };
        if !bytes.is_empty() {
            let j = (seed as usize) % bytes.len();
            bytes[j] ^= (seed >> 32) as u8;
        }
        if i % 4 == 0 {
            resign(&mut bytes);
        }
        // Decode may succeed after a harmless mutation, but must remain panic-free.
        let _ = format::decode(&bytes);
    }
}
