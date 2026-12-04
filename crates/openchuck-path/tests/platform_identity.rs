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

/// A closed section of `4 * k` points on the unit circle from the rational parametrisation
/// `((1 - t^2) / (1 + t^2), 2 t / (1 + t^2))` with `t = i / k`. It uses only `+ - * /`, which
/// IEEE 754 rounds correctly, so every platform builds the same bits (no platform `sin` or `cos`).
fn rational_circle(k: i32) -> Vec<(f64, f64)> {
    let point = |i: i32| {
        let t = f64::from(i) / f64::from(k);
        let d = 1.0 + t * t;
        ((1.0 - t * t) / d, 2.0 * t / d)
    };
    let mut out = Vec::new();
    for i in -k..k {
        out.push(point(i));
    }
    for i in (-k + 1..=k).rev() {
        let (c, s) = point(i);
        out.push((-c, s));
    }
    out
}

/// The libm-free parts of the pose table: prisms whose sections are rational circles (a
/// circle, an ellipse and a concave toothed star), so the mesh, the ray origins and the
/// directions come from correctly rounded operations only and any difference between
/// platforms is the mesh queries' own.
fn pose_hashes() -> Vec<(String, u64)> {
    let circle = rational_circle(48);
    let ellipse: Vec<(f64, f64)> = circle.iter().map(|&(y, z)| (15.0 * y, 9.0 * z)).collect();
    let star: Vec<(f64, f64)> = circle
        .iter()
        .enumerate()
        .map(|(i, &(y, z))| {
            let r = if i % 2 == 0 { 15.0 } else { 12.0 };
            (r * y, r * z)
        })
        .collect();
    let round: Vec<(f64, f64)> = circle.iter().map(|&(y, z)| (15.0 * y, 15.0 * z)).collect();
    let rays = rational_circle(90);
    [("circle", round), ("ellipse", ellipse), ("star", star)]
        .into_iter()
        .map(|(name, section)| {
            let mesh = openchuck_testkit::parts::prism(&section, -20.0, 20.0, 12);
            let surface = MeshSurface::new(&mesh).unwrap();
            let mut values = Vec::new();
            for xi in 0..=24_u32 {
                let x = -22.0 + 44.0 * f64::from(xi) / 24.0;
                for &(c, s) in &rays {
                    let origin = Point3::new(x, 60.0 * c, 60.0 * s);
                    let dir = UnitVec3::new(Vec3::new(0.1, -c, -s)).unwrap();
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
            (format!("pose:{name}"), hash_bits(values))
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

/// The hashes measured on the `ubuntu-latest` CI runner (x86-64 Linux, the platform the golden
/// files are blessed on; a developer's glibc may differ, `hypot` already does), not on a
/// developer machine. Every other platform is compared with these.
///
/// Note on the runners: `windows-latest` is x86-64 (MSVC), but `macos-latest` is **arm64**
/// (aarch64-apple-darwin), so a difference there is an arm64 result, not an x86-64 one; no CI
/// leg runs x86-64 macOS (issue #695, decision 0113).
const EXPECTED: &[(&str, u64)] = &[
    ("sin", 0xad56b998920407f2),
    ("cos", 0xb7d9d1d51eb42c8c),
    ("sin_cos", 0x4a4df851b3d90ceb),
    ("tan", 0x9828dc5900809c12),
    ("acos", 0x49d4c072b9a5fec8),
    ("asin", 0xa5f05c434845a2b6),
    ("atan2", 0x1ce4f837fd7ba33c),
    ("hypot", 0x458fba35a7c5056d),
    ("exp", 0x2fb880dcdf50a5a9),
    ("ln", 0x23f6198df16338ff),
    ("powf", 0x9820aedda10fec13),
    ("sqrt", 0x93af621c2b94d6d1),
    ("part:cylinder", 0x4adceaf9619214a5),
    ("part:cone", 0x6828a88f7ea92625),
    ("part:sphere", 0x8d2da4df2ba10e95),
    ("part:helical_groove", 0x5994a7281b24aca8),
    ("part:ruled_hyperboloid", 0x23b023e3eef022a5),
    ("pose:circle", 0x84f2220e7d49d477),
    ("pose:ellipse", 0xb8066c43e36acd19),
    ("pose:star", 0x06b07e82a88793e0),
];

/// The tables whose inputs and operations are correctly rounded (`+ - * /` and `sqrt`): the
/// mesh and ray inputs are built without a platform `sin` or `cos`, so the hash measures the
/// mesh queries of `parry3d-f64` alone. These must be identical on every platform.
fn libm_free(name: &str) -> bool {
    name == "sqrt" || name.starts_with("pose:")
}

/// GC-07, NFR-06: the correctly rounded tables (`sqrt`, the mesh queries on libm-free inputs)
/// give the same bits on every platform the release ships. The tables that go through the
/// platform's mathematics library (`sin`, `cos`, `tan`, `acos`, `asin`, `atan2`, `hypot`, `exp`,
/// `ln`, `powf`, and the part evaluators that call them) are printed and compared with the
/// `ubuntu-latest` runner's values, and a difference is reported as `DIFFERS`, not failed:
/// the policy decision on them is the owner's (issue #695).
#[test]
fn req_gc_07_req_nfr_06_evaluator_and_pose_hashes_match_the_committed_ones() {
    let hashes = all_hashes();
    let mut failed = Vec::new();
    let mut differing = Vec::new();
    for (name, h) in &hashes {
        let same = EXPECTED.iter().any(|(e, x)| e == name && x == h);
        let kind = if libm_free(name) {
            "libm-free"
        } else {
            "platform-maths"
        };
        println!(
            "HASH {} {name} {h:016x} {kind} {}",
            std::env::consts::ARCH,
            if same { "same" } else { "DIFFERS" }
        );
        if !same && libm_free(name) {
            failed.push(format!("{name}={h:016x}"));
        } else if !same {
            differing.push((name.clone(), *h));
        }
    }
    // A passing test's output is hidden in CI, so a platform-maths
    // difference is written to the job's step summary as well (issue #1106).
    if let (Some(text), Ok(path)) = (
        differences_summary(std::env::consts::ARCH, &differing),
        std::env::var(STEP_SUMMARY),
    ) {
        append(std::path::Path::new(&path), &text);
    }
    assert!(
        failed.is_empty(),
        "libm-free tables that differ: {failed:?}"
    );
}

/// The file GitHub Actions shows as the step's summary, named by this variable.
const STEP_SUMMARY: &str = "GITHUB_STEP_SUMMARY";

/// The step-summary text for the platform-maths tables that differ from the committed
/// hashes: a heading naming the architecture and one line per table. `None` when none
/// differ. They are reported, not failed: decision 0719 option B leaves the policy on
/// them to the owner.
fn differences_summary(arch: &str, differing: &[(String, u64)]) -> Option<String> {
    if differing.is_empty() {
        return None;
    }
    let mut text =
        format!("### Platform maths differ on {arch} (reported, not failed; decision 0719)\n\n");
    for (name, h) in differing {
        text.push_str(&format!("- `{name}`: `{h:016x}`\n"));
    }
    text.push('\n');
    Some(text)
}

/// Appends `text` to the file at `path`, creating it if need be.
fn append(path: &std::path::Path, text: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .unwrap_or_else(|e| panic!("cannot open the step summary {}: {e}", path.display()));
    file.write_all(text.as_bytes())
        .unwrap_or_else(|e| panic!("cannot write the step summary {}: {e}", path.display()));
}

/// Issue #1106: a platform-maths table that differs is named in the step summary, which
/// CI shows on the run's page although the test passes; with none differing nothing is
/// written.
#[test]
fn req_gc_07_a_platform_maths_difference_is_named_in_the_step_summary() {
    assert_eq!(differences_summary("x86_64", &[]), None);
    let text = differences_summary(
        "aarch64",
        &[("sin".into(), 0x1234), ("part:cone".into(), 0xabcd)],
    )
    .unwrap();
    assert!(text.contains("Platform maths differ on aarch64"), "{text}");
    assert!(text.contains("- `sin`: `0000000000001234`"), "{text}");
    assert!(text.contains("- `part:cone`: `000000000000abcd`"), "{text}");
    // Appended to what is there, as each step's writers do.
    let dir = std::env::temp_dir().join(format!("platform-identity-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("summary.md");
    std::fs::write(&path, "before\n").unwrap();
    append(&path, &text);
    let written = std::fs::read_to_string(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    assert_eq!(written, format!("before\n{text}"));
}

/// GC-07: the tables are the same on a second run in the same process (no hidden state).
#[test]
fn req_gc_07_hashes_are_repeatable() {
    assert_eq!(all_hashes(), all_hashes());
}
