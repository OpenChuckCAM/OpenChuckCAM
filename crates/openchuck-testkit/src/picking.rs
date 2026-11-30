// SPDX-License-Identifier: AGPL-3.0-or-later
//! The picking workloads of the budget tests (UI-04; decisions 0036 and
//! 0066), shared with the calibration of their work counts (issue #700), so
//! the calibration measures the work the tests count.

use openchuck_types::geometry::{Point3, Vec3};

/// A ray: its origin and direction.
pub type Ray = (Point3, Vec3);

/// 1,024 rays on a fixed grid round the benchmark model's axis (X), from
/// outside the part towards the axis.
pub fn rays_towards_the_axis() -> Vec<Ray> {
    (0..32)
        .flat_map(|i| {
            (0..32).map(move |j| {
                let angle = std::f64::consts::TAU * f64::from(i) / 32.0 + 0.0137;
                let x = 100.0 * (f64::from(j) + 0.37) / 32.0;
                (
                    Point3::new(x, 80.0 * angle.cos(), 80.0 * angle.sin()),
                    Vec3 {
                        x: 0.0,
                        y: -angle.cos(),
                        z: -angle.sin(),
                    },
                )
            })
        })
        .collect()
}

/// A rough scan: a 601 x 601 lattice 100 mm across with a pseudo-random
/// height at each node, so every one of its 720,000 edges turns and is a
/// feature edge (OI-243's worst case), as two-point polylines.
pub fn rough_scan_edges() -> Vec<Vec<Point3>> {
    let n = 601_usize;
    let height = |i: usize, j: usize| {
        let h = (i as u64)
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add((j as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F));
        ((h >> 40) as f64 / (1u64 << 24) as f64) * 3.0
    };
    let node = |i: usize, j: usize| {
        Point3::new(
            100.0 * i as f64 / (n - 1) as f64,
            100.0 * j as f64 / (n - 1) as f64,
            height(i, j),
        )
    };
    let mut lines = Vec::with_capacity(2 * n * (n - 1));
    for i in 0..n {
        for j in 0..n {
            if i + 1 < n {
                lines.push(vec![node(i, j), node(i + 1, j)]);
            }
            if j + 1 < n {
                lines.push(vec![node(i, j), node(i, j + 1)]);
            }
        }
    }
    lines
}

/// 1,024 rays straight down onto the rough scan.
pub fn rays_onto_the_rough_scan() -> Vec<Ray> {
    (0..32)
        .flat_map(|i| {
            (0..32).map(move |j| {
                (
                    Point3::new(
                        100.0 * (f64::from(i) + 0.37) / 32.0,
                        100.0 * (f64::from(j) + 0.61) / 32.0,
                        80.0,
                    ),
                    Vec3 {
                        x: 0.0,
                        y: 0.0,
                        z: -1.0,
                    },
                )
            })
        })
        .collect()
}
