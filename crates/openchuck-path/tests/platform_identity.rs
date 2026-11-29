// SPDX-License-Identifier: AGPL-3.0-or-later
//! Cross-platform bit identity of the evaluators and the pose table (GC-07, NFR-06, NFR-08;
//! issue #695, OI-28, OI-64, OI-75).
//!
//! Every table below is computed from fixed inputs and hashed over the bit patterns of its
//! `f64` results (FNV-1a, 64 bits, so the hash needs no dependency). Each runner prints its
//! hashes (`--nocapture`) and compares them with the committed ones, so a platform whose
//! mathematics library or ray casts round differently fails here, naming the table.
//!
//! The tables are split by function so a difference points at one of them: the platform's
//! `sin`, `cos`, `tan`, `acos`, `atan2`, `hypot`, `exp`, `ln` and `powf`, the kinematics'
//! `sin_cos`, the closed-form evaluators of the standard parts, and the mesh queries
//! (`cast_ray`, `project`) of `parry3d-f64`'s bounding volume hierarchy.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use openchuck_path::{MeshSurface, SurfaceSource};
use openchuck_testkit::parts::standard_parts;
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};

/// FNV-1a over the bit patterns of the given values.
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

/// The fixed argument sweep: 8192 angles in radians from an integer sequence (no platform
/// function in the inputs), covering several turns and the awkward small and large arguments.
fn angles() -> Vec<f64> {
    (0..8192_u32)
        .map(|i| (f64::from(i) - 4096.0) * 0.003_141_592_653_589_793 + f64::from(i % 7) * 1e-9)
        .collect()
}

/// The hashes of the platform-mathematics tables, in a fixed order.
fn evaluator_hashes() -> Vec<(&'static str, u64)> {
    let a = angles();
    let unit: Vec<f64> = (0..8192_u32).map(|i| f64::from(i) / 4096.0 - 1.0).collect();
    let pos: Vec<f64> = (1..8193_u32).map(|i| f64::from(i) * 0.0123).collect();
    vec![
        ("sin", hash_bits(a.iter().map(|x| x.sin()))),
        ("cos", hash_bits(a.iter().map(|x| x.cos()))),
        (
            "sin_cos",
            hash_bits(a.iter().flat_map(|x| {
                let (s, c) = x.sin_cos();
                [s, c]
            })),
        ),
        ("tan", hash_bits(a.iter().map(|x| x.tan()))),
        ("acos", hash_bits(unit.iter().map(|x| x.acos()))),
        ("asin", hash_bits(unit.iter().map(|x| x.asin()))),
        (
            "atan2",
            hash_bits(a.iter().zip(a.iter().rev()).map(|(y, x)| y.atan2(*x))),
        ),
        (
            "hypot",
            hash_bits(a.iter().zip(a.iter().rev()).map(|(y, x)| y.hypot(*x))),
        ),
        ("exp", hash_bits(unit.iter().map(|x| (x * 8.0).exp()))),
        ("ln", hash_bits(pos.iter().map(|x| x.ln()))),
        ("powf", hash_bits(pos.iter().map(|x| x.powf(0.37)))),
        ("sqrt", hash_bits(pos.iter().map(|x| x.sqrt()))),
    ]
}

/// The closed-form evaluators of the standard parts (radius at a position and angle).
fn part_hashes() -> Vec<(String, u64)> {
    standard_parts()
        .iter()
        .map(|part| {
            let (x0, x1) = part.x_range();
            let mut values = Vec::new();
            for xi in 0..=64_u32 {
                let x = x0 + (x1 - x0) * f64::from(xi) / 64.0;
                for ai in 0..180_u32 {
                    let angle = f64::from(ai) * 2.0_f64.to_radians();
                    values.push(part.radius_at(x, angle));
                }
            }
            (format!("part:{}", part.name()), hash_bits(values))
        })
        .collect()
}

/// The pose table: rays cast from around the X axis at every 2 degrees, and closest-point
/// queries on a grid, against the mesh of each standard part.
fn pose_hashes() -> Vec<(String, u64)> {
    standard_parts()
        .iter()
        .map(|part| {
            let mesh = part.mesh(48, 120);
            let surface = MeshSurface::new(&mesh).unwrap();
            let (x0, x1) = part.x_range();
            let mut values = Vec::new();
            for xi in 0..=24_u32 {
                let x = x0 + (x1 - x0) * f64::from(xi) / 24.0;
                for ai in 0..180_u32 {
                    let a = f64::from(ai) * 2.0_f64.to_radians();
                    let (s, c) = a.sin_cos();
                    let origin = Point3::new(x, 60.0 * c, 60.0 * s);
                    let dir = UnitVec3::new(Vec3::new(0.0, -c, -s)).unwrap();
                    if let Some(hit) = surface.cast_ray(origin, dir, 200.0) {
                        values.extend([hit.distance, hit.point.x, hit.point.y, hit.point.z]);
                        let n = hit.normal.get();
                        values.extend([n.x, n.y, n.z]);
                    }
                    let near = Point3::new(x, 30.0 * c, 30.0 * s);
                    if let Some(p) = surface.project(near) {
                        values.extend([p.point.x, p.point.y, p.point.z]);
                        let n = p.normal.get();
                        values.extend([n.x, n.y, n.z]);
                    }
                }
            }
            (format!("pose:{}", part.name()), hash_bits(values))
        })
        .collect()
}

fn all_hashes() -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = evaluator_hashes()
        .into_iter()
        .map(|(n, h)| (n.to_string(), h))
        .collect();
    out.extend(part_hashes());
    out.extend(pose_hashes());
    out
}

/// The hashes measured on Linux x86-64 (the platform the golden files are blessed on); every
/// other platform is compared with these. `OPENCHUCK_PRINT_HASHES=1` prints the current ones.
const EXPECTED: &[(&str, u64)] = &[
    ("sin", 0xad56b998920407f2),
    ("cos", 0xb7d9d1d51eb42c8c),
    ("sin_cos", 0x4a4df851b3d90ceb),
    ("tan", 0x9828dc5900809c12),
    ("acos", 0x49d4c072b9a5fec8),
    ("asin", 0xa5f05c434845a2b6),
    ("atan2", 0x1ce4f837fd7ba33c),
    ("hypot", 0x2486f54e9997f4f9),
    ("exp", 0x2fb880dcdf50a5a9),
    ("ln", 0x23f6198df16338ff),
    ("powf", 0x9820aedda10fec13),
    ("sqrt", 0x93af621c2b94d6d1),
    ("part:cylinder", 0x4adceaf9619214a5),
    ("part:cone", 0x6828a88f7ea92625),
    ("part:sphere", 0x8d2da4df2ba10e95),
    ("part:helical_groove", 0x5994a7281b24aca8),
    ("part:ruled_hyperboloid", 0x23b023e3eef022a5),
    ("pose:cylinder", 0x1dac7efefe70dae0),
    ("pose:cone", 0xda26d5f5e9d4f042),
    ("pose:sphere", 0xd70d1e96cd8d2552),
    ("pose:helical_groove", 0x1ad4ddeb465488a4),
    ("pose:ruled_hyperboloid", 0xd5d00f8d82d44dc7),
];

/// GC-07, NFR-06: the platform's mathematics and the mesh queries give the same bits on every
/// platform the release ships.
#[test]
fn req_gc_07_req_nfr_06_evaluator_and_pose_hashes_match_the_committed_ones() {
    let hashes = all_hashes();
    for (name, h) in &hashes {
        println!("HASH {} {name} {h:016x}", std::env::consts::ARCH);
    }
    let differing: Vec<String> = hashes
        .iter()
        .filter(|(n, h)| {
            EXPECTED
                .iter()
                .find(|(e, _)| e == n)
                .is_none_or(|(_, x)| x != h)
        })
        .map(|(n, h)| format!("{n}={h:016x}"))
        .collect();
    assert!(differing.is_empty(), "tables that differ: {differing:?}");
}

/// GC-07: the tables are the same on a second run in the same process (no hidden state).
#[test]
fn req_gc_07_hashes_are_repeatable() {
    assert_eq!(all_hashes(), all_hashes());
}
