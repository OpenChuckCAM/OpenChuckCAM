// SPDX-License-Identifier: AGPL-3.0-or-later
//! Scratch probe only (issue #695, never merged): the same sweeps as `platform_identity.rs`
//! through the pure-Rust `libm` crate, to see whether it gives the same bits on every platform.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::cast_precision_loss)]

fn hash_bits(values: impl IntoIterator<Item = f64>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in values {
        for byte in v.to_bits().to_le_bytes() {
            h ^= u64::from(byte);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

#[test]
fn req_gc_07_libm_tables_probe() {
    let a: Vec<f64> = (0..8192_u32)
        .map(|i| (f64::from(i) - 4096.0) * 0.003_141_592_653_589_793 + f64::from(i % 7) * 1e-9)
        .collect();
    let unit: Vec<f64> = (0..8192_u32).map(|i| f64::from(i) / 4096.0 - 1.0).collect();
    let pos: Vec<f64> = (1..8193_u32).map(|i| f64::from(i) * 0.0123).collect();
    let rows: Vec<(&str, u64)> = vec![
        ("sin", hash_bits(a.iter().map(|x| libm::sin(*x)))),
        ("cos", hash_bits(a.iter().map(|x| libm::cos(*x)))),
        ("sin_cos", hash_bits(a.iter().flat_map(|x| {
            let (s, c) = libm::sincos(*x);
            [s, c]
        }))),
        ("tan", hash_bits(a.iter().map(|x| libm::tan(*x)))),
        ("acos", hash_bits(unit.iter().map(|x| libm::acos(*x)))),
        ("asin", hash_bits(unit.iter().map(|x| libm::asin(*x)))),
        ("atan2", hash_bits(a.iter().zip(a.iter().rev()).map(|(y, x)| libm::atan2(*y, *x)))),
        ("hypot", hash_bits(a.iter().zip(a.iter().rev()).map(|(y, x)| libm::hypot(*y, *x)))),
        ("exp", hash_bits(unit.iter().map(|x| libm::exp(x * 8.0)))),
        ("ln", hash_bits(pos.iter().map(|x| libm::log(*x)))),
        ("powf", hash_bits(pos.iter().map(|x| libm::pow(*x, 0.37)))),
    ];
    for (n, h) in rows {
        println!("HASH {} libm:{n} {h:016x}", std::env::consts::ARCH);
    }
}
