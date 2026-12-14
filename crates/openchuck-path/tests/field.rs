// SPDX-License-Identifier: AGPL-3.0-or-later
//! The remaining-stock heightfield rotary roughing plans against (OP-03,
//! OP-14; decision record 0033 item 2).
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

mod support;

use openchuck_path::{AnalyticStock, HeightStock, RotaryMapping, StockModel};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::tool::ToolShape;
use support::{machine, tool};

fn field(radius: f64) -> (HeightStock, RotaryMapping) {
    let rotary = RotaryMapping::of_profile(&machine());
    let stock = AnalyticStock::Cylinder {
        radius,
        x_start: 0.0,
        x_end: 30.0,
    };
    let f = HeightStock::from_stock(&stock, rotary, (-5.0, 35.0), radius, 2.0, 0.5).unwrap();
    (f, rotary)
}

fn down(rotary: &RotaryMapping, a: f64) -> UnitVec3 {
    UnitVec3::new(-rotary.tool_axis(openchuck_types::units::Degrees(a)).get()).unwrap()
}

#[test]
fn req_op_03_the_field_reads_the_stock_it_is_built_from() {
    let (f, _) = field(12.0);
    assert!(f.max_radius().unwrap() > 11.9 && f.max_radius().unwrap() <= 12.0 + 1e-6);
    assert!(f.contains(Point3::new(10.0, 0.0, 5.0)));
    assert!(f.contains(Point3::new(10.0, 8.0, 8.0)));
    assert!(
        !f.contains(Point3::new(10.0, 0.0, 13.5)),
        "outside the radius"
    );
    assert!(!f.contains(Point3::new(-3.0, 0.0, 5.0)), "before the stock");
    assert!(!f.contains(Point3::new(32.0, 0.0, 5.0)), "past the stock");
    // A ray from above meets the top, within a cell or so (the queries are
    // dilated by a cell on the safe side).
    let rotary = RotaryMapping::of_profile(&machine());
    for a in [0.0, 37.0, 140.0, 290.0] {
        let origin = rotary.to_model(
            openchuck_path::rotary::AxisPosition {
                along: 15.0,
                across: 0.0,
                height: 20.0,
            },
            openchuck_types::units::Degrees(a),
        );
        let d = f.ray_entry(origin, down(&rotary, a), 40.0).unwrap();
        assert!((d - 8.0).abs() < 0.6, "{a}: {d}");
    }
    // A ray that stays clear of the stock.
    let miss = f.ray_entry(
        Point3::new(15.0, 0.0, 20.0),
        UnitVec3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap(),
        40.0,
    );
    assert!(miss.is_none());
}

#[test]
fn req_op_03_a_cut_removes_the_cells_the_tool_covers_and_no_others() {
    let (mut f, rotary) = field(12.0);
    let profile = tool(ToolShape::FlatEnd, 6.0).profile().unwrap();
    // The tool over the top (A = 0 faces +Z... wherever it is, the same
    // point on the axis line), tip at height 10, a flat bottom 3 mm in radius.
    let at = |along: f64, across: f64, height: f64, a: f64| {
        rotary.to_model(
            openchuck_path::rotary::AxisPosition {
                along,
                across,
                height,
            },
            openchuck_types::units::Degrees(a),
        )
    };
    let before = f.excess(&profile, 15.0, 0.0, 0.0, 10.0);
    assert!(before > 1.5, "{before}");
    f.cut(&profile, 15.0, 0.0, 0.0, 10.0, 0.0);
    // The material above the tip under the tool's centre is gone ...
    assert!(!f.contains(at(15.0, 0.0, 10.6, 0.0)));
    assert!(f.contains(at(15.0, 0.0, 9.0, 0.0)), "below the tip stays");
    // ... and none is gone beyond its reach along the axis or across it.
    assert!(
        f.contains(at(20.0, 0.0, 11.5, 0.0)),
        "beyond the radius along X"
    );
    assert!(f.contains(at(15.0, 0.0, 11.5, 40.0)), "round the part");
    // Nothing left under the tool to cut at that depth.
    assert!(f.excess(&profile, 15.0, 0.0, 0.0, 10.0) <= 0.05);
    // Cutting again changes nothing.
    let g = f.clone();
    f.cut(&profile, 15.0, 0.0, 0.0, 10.0, 0.0);
    for ix in 0..f.cells().0 {
        for ia in 0..f.cells().1 {
            assert_eq!(f.top_at(ix, ia), g.top_at(ix, ia));
        }
    }
}

#[test]
fn req_op_14_a_cell_the_tool_only_partly_covers_is_not_taken_as_cut() {
    let (mut f, _) = field(12.0);
    let profile = tool(ToolShape::FlatEnd, 6.0).profile().unwrap();
    // Centred on a cell edge at the tool's reach: the outermost cells are not
    // wholly inside, so their material stays (the safe side).
    f.cut(&profile, 15.0, 0.0, 0.0, 10.0, 0.0);
    let (nx, na) = f.cells();
    let mut cut_cells = 0;
    let mut partial = 0;
    for ix in 0..nx {
        for ia in 0..na {
            let top = f.top_at(ix, ia);
            if top < 11.0 {
                cut_cells += 1;
            } else if top < 11.99 {
                partial += 1;
            }
        }
    }
    assert!(cut_cells > 20, "{cut_cells}");
    assert_eq!(partial, 0, "a cell is either cut to the tool or untouched");
    // A larger tool cuts more cells.
    let (mut g, _) = field(12.0);
    let big = tool(ToolShape::FlatEnd, 10.0).profile().unwrap();
    g.cut(&big, 15.0, 0.0, 0.0, 10.0, 0.0);
    let more = (0..nx)
        .flat_map(|ix| (0..na).map(move |ia| (ix, ia)))
        .filter(|(ix, ia)| g.top_at(*ix, *ia) < 11.0)
        .count();
    assert!(more > cut_cells);
}

#[test]
fn req_op_03_the_field_is_refused_for_a_degenerate_size() {
    let rotary = RotaryMapping::of_profile(&machine());
    let stock = AnalyticStock::Cylinder {
        radius: 5.0,
        x_start: 0.0,
        x_end: 10.0,
    };
    assert!(HeightStock::from_stock(&stock, rotary, (5.0, 5.0), 5.0, 1.0, 0.5).is_err());
    assert!(HeightStock::from_stock(&stock, rotary, (0.0, 10.0), 0.0, 1.0, 0.5).is_err());
    assert!(HeightStock::from_stock(&stock, rotary, (0.0, 10.0), 5.0, 1.0, 0.0).is_err());
    // A huge part gets coarser cells, not an out-of-memory.
    let big = HeightStock::from_stock(&stock, rotary, (0.0, 10_000.0), 5.0, 1.0, 0.01).unwrap();
    let (nx, na) = big.cells();
    assert!(nx * na <= openchuck_path::field::MAX_CELLS);
}

/// Issue #1236 (low links of rotary roughing): the field gives the highest
/// material over a disc about a tool's axis, never below any material it
/// holds, so a link checked against it cannot miss a cell between the lines
/// it casts. The field of a round stock 12 mm in radius, cut down in a few
/// places by a flat end so it is not round, is read over discs about tool
/// axes at several angles, positions across the axis and radii; every point
/// of material within the disc's radius of the axis must stand no higher
/// along it than the read. Over the round part the read is the stock's
/// radius, to within the field's dilation by a cell.
/// The CLI test of the first cut (review of #1236): a low link of rotary
/// roughing over a pocket the tool sits in must not read the uncut stock
/// beside the pocket in A at its full height. A sector a few degrees off the
/// tool's angle comes under a narrow disc only near the rotary axis, where it
/// is low. A 3 mm flat end cuts a pocket to 9 mm in stock of 12 mm, A 16 to
/// 24 degrees; a disc of 1 mm about the pocket's middle reads the floor and
/// the low inner part of the walls, well below the 12 mm stock, and never
/// below any material.
#[test]
fn req_op_14_req_nfr_12_the_field_reads_a_pocket_not_the_stock_beside_it() {
    let (mut f, rotary) = field(12.0);
    let profile = tool(ToolShape::FlatEnd, 3.0).profile().unwrap();
    for x in [7.0, 7.5, 8.0, 8.5, 9.0] {
        for a in [16.0, 18.0, 20.0, 22.0, 24.0] {
            f.cut(&profile, x, a, 0.0, 9.0, 0.0);
        }
    }
    f.recompute_max();
    let deg = openchuck_types::units::Degrees;
    let centre = rotary.to_model(
        openchuck_path::rotary::AxisPosition {
            along: 8.0,
            across: 0.0,
            height: 20.0,
        },
        deg(20.0),
    );
    let axis = rotary.tool_axis(deg(20.0));
    let top = f.top_over_disc(centre, axis, 1.0).unwrap();
    assert!(
        top <= -10.0,
        "the pocket at 9 mm reads {top} below the centre at 20 mm"
    );
    for ix in 0..=40 {
        let x = 6.0 + 0.1 * f64::from(ix);
        for ia in 0..=400 {
            let a = 10.0 + 0.05 * f64::from(ia);
            for ir in 0..=60 {
                let r = 0.2 * f64::from(ir) + 0.05;
                let p = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: x,
                        across: 0.0,
                        height: r,
                    },
                    deg(a),
                );
                if !f.contains(p) {
                    continue;
                }
                let v = p - centre;
                let h = v.dot(axis.get());
                if (v - axis.get() * h).length() <= 1.0 {
                    assert!(
                        h <= top + 1e-9,
                        "a point {p:?} stands {h} over the read {top}"
                    );
                }
            }
        }
    }
}

#[test]
fn req_op_14_req_nfr_12_the_field_bounds_its_material_over_a_disc() {
    let (mut f, rotary) = field(12.0);
    let profile = tool(ToolShape::FlatEnd, 3.0).profile().unwrap();
    for (x, a, tip) in [(8.0, 20.0, 9.0), (8.6, 24.0, 7.5), (20.0, 200.0, 10.5)] {
        f.cut(&profile, x, a, 0.0, tip, 0.0);
    }
    f.recompute_max();
    let deg = openchuck_types::units::Degrees;
    // The material, sampled finely: every point the field holds.
    let mut points = Vec::new();
    for ix in 0..=120 {
        let x = 4.0 + 0.1 * f64::from(ix);
        for ia in 0..360 {
            let a = f64::from(ia);
            for ir in 0..=60 {
                let r = 0.2 * f64::from(ir) + 0.05;
                let p = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: x,
                        across: 0.0,
                        height: r,
                    },
                    deg(a),
                );
                if f.contains(p) {
                    points.push(p);
                }
            }
        }
    }
    for (x, a, across, radius) in [
        (8.0, 20.0, 0.0, 1.5),
        (8.5, 22.0, 0.7, 1.0),
        (10.0, 10.0, -1.2, 3.0),
        (7.0, 35.0, 2.0, 0.5),
    ] {
        let centre = rotary.to_model(
            openchuck_path::rotary::AxisPosition {
                along: x,
                across,
                height: 20.0,
            },
            deg(a),
        );
        let axis = rotary.tool_axis(deg(a));
        let top = f.top_over_disc(centre, axis, radius).unwrap();
        for p in &points {
            let v = *p - centre;
            let h = v.dot(axis.get());
            if (v - axis.get() * h).length() <= radius {
                assert!(
                    h <= top + 1e-9,
                    "a point {p:?} stands {h} over the disc at X {x}, A {a}; read {top}"
                );
            }
        }
    }
    // Over the round part, at X 15 and A 100: the stock's radius, below the
    // centre at 20 mm.
    let centre = rotary.to_model(
        openchuck_path::rotary::AxisPosition {
            along: 15.0,
            across: 0.0,
            height: 20.0,
        },
        deg(100.0),
    );
    let top = f
        .top_over_disc(centre, rotary.tool_axis(deg(100.0)), 2.0)
        .unwrap();
    assert!((top + 8.0).abs() < 0.2, "{top}");
    // A disc past the stock's end holds nothing.
    let past = Point3::new(40.0, 0.0, 20.0);
    let top = f
        .top_over_disc(past, rotary.tool_axis(deg(0.0)), 2.0)
        .unwrap();
    assert_eq!(top, f64::NEG_INFINITY);
}

/// A round stock 5 mm in radius along X from 0 to 30 with one thin pin
/// standing to 12 mm at X 15 and A 31: the material roughing leaves on a
/// thin feature.
#[derive(Debug)]
struct Pinned(RotaryMapping);

impl StockModel for Pinned {
    fn contains(&self, p: Point3) -> bool {
        let round = (0.0..=30.0).contains(&p.x) && p.y.hypot(p.z) <= 5.0;
        let q = self.0.to_axis(p, openchuck_types::units::Degrees(31.0));
        let pin = (q.along - 15.0).abs() <= 0.3
            && q.across.abs() <= 0.3
            && (0.0..=12.0).contains(&q.height);
        round || pin
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        let n = (max_distance / 0.01).ceil() as usize;
        (0..=n)
            .map(|i| (i as f64 * 0.01).min(max_distance))
            .find(|&t| self.contains(origin + direction.get() * t))
    }

    fn max_radius(&self) -> Option<f64> {
        Some(12.1)
    }
}

/// Issue #1236 (low links of rotary roughing): over the field of a thin pin
/// on low round stock, a disc whose axis passes beside the pin, on either
/// side, reads at least the pin's material within it, and a disc that does
/// not reach the pin reads the round stock, not the pin.
#[test]
fn req_op_14_req_nfr_12_the_field_bounds_a_thin_pin_over_a_disc() {
    let rotary = RotaryMapping::of_profile(&machine());
    let f = HeightStock::from_stock(&Pinned(rotary), rotary, (-5.0, 35.0), 12.5, 2.0, 0.5).unwrap();
    let deg = openchuck_types::units::Degrees;
    let mut points = Vec::new();
    for ix in 0..=60 {
        let x = 12.0 + 0.1 * f64::from(ix);
        for ia in 0..=400 {
            let a = 15.0 + 0.05 * f64::from(ia);
            for ir in 0..=130 {
                let r = 0.1 * f64::from(ir) + 0.05;
                let p = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: x,
                        across: 0.0,
                        height: r,
                    },
                    deg(a),
                );
                if f.contains(p) {
                    points.push(p);
                }
            }
        }
    }
    let read = |x: f64, a: f64, across: f64, radius: f64| {
        let centre = rotary.to_model(
            openchuck_path::rotary::AxisPosition {
                along: x,
                across,
                height: 20.0,
            },
            deg(a),
        );
        let axis = rotary.tool_axis(deg(a));
        let top = f.top_over_disc(centre, axis, radius).unwrap();
        let mut highest = f64::NEG_INFINITY;
        for p in &points {
            let v = *p - centre;
            let h = v.dot(axis.get());
            if (v - axis.get() * h).length() <= radius {
                highest = highest.max(h);
            }
        }
        assert!(
            highest <= top + 1e-9,
            "material {highest} over the read {top} at X {x}, A {a}, across {across}"
        );
        top
    };
    // Beside the pin on either side and at either angle, the pin is read.
    for (a, across) in [
        (25.0, 1.5),
        (25.0, -1.5),
        (37.0, 1.5),
        (37.0, -1.5),
        (31.0, 0.8),
    ] {
        read(15.0, a, across, 1.0);
    }
    // Wide discs that hold the whole pin off their axis, where the pin's
    // highest point along the axis is at the edge of its span nearest the
    // axis.
    for a in [21.0, 26.0, 36.0, 41.0] {
        read(15.0, a, 0.0, 4.0);
    }
    // At A 31, 3 mm across, a 1 mm disc does not reach the pin: the round
    // stock's top, 5 mm out, is read (to within a cell's dilation).
    let top = read(15.0, 31.0, 3.0, 1.0);
    assert!(top <= -20.0 + 5.0 + 0.3, "{top}");
}

/// Stock with material only behind the rotary axis from a tool at A 0: a
/// thin pin at X 15 and A 180, from 2 to 6 mm out.
#[derive(Debug)]
struct Behind(RotaryMapping);

impl StockModel for Behind {
    fn contains(&self, p: Point3) -> bool {
        let q = self.0.to_axis(p, openchuck_types::units::Degrees(180.0));
        (q.along - 15.0).abs() <= 0.3 && q.across.abs() <= 0.3 && (2.0..=6.0).contains(&q.height)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        let n = (max_distance / 0.01).ceil() as usize;
        (0..=n)
            .map(|i| (i as f64 * 0.01).min(max_distance))
            .find(|&t| self.contains(origin + direction.get() * t))
    }

    fn max_radius(&self) -> Option<f64> {
        Some(6.1)
    }
}

/// Review of #1236: material that meets a disc only behind the rotary axis,
/// seen from the tool, is still material under the disc. A tool at A 0 over
/// a pin at A 180 has the pin within its disc, every point of it below the
/// rotary axis along the tool's axis. The read must say there is material,
/// no lower than any of it, not that there is none.
#[test]
fn req_op_14_req_nfr_12_the_field_reads_material_behind_the_rotary_axis() {
    let rotary = RotaryMapping::of_profile(&machine());
    let f = HeightStock::from_stock(&Behind(rotary), rotary, (-5.0, 35.0), 6.5, 2.0, 0.5).unwrap();
    let deg = openchuck_types::units::Degrees;
    let centre = rotary.to_model(
        openchuck_path::rotary::AxisPosition {
            along: 15.0,
            across: 0.0,
            height: 20.0,
        },
        deg(0.0),
    );
    let axis = rotary.tool_axis(deg(0.0));
    let top = f.top_over_disc(centre, axis, 1.0).unwrap();
    assert!(top.is_finite(), "material behind the axis reads as {top}");
    let mut highest = f64::NEG_INFINITY;
    for ix in 0..=20 {
        let x = 14.0 + 0.1 * f64::from(ix);
        for ia in 0..=200 {
            let a = 170.0 + 0.1 * f64::from(ia);
            for ir in 0..=70 {
                let r = 0.1 * f64::from(ir) + 0.05;
                let p = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: x,
                        across: 0.0,
                        height: r,
                    },
                    deg(a),
                );
                if !f.contains(p) {
                    continue;
                }
                let v = p - centre;
                let h = v.dot(axis.get());
                if (v - axis.get() * h).length() <= 1.0 {
                    highest = highest.max(h);
                }
            }
        }
    }
    assert!(highest.is_finite(), "the pin is under the disc");
    assert!(
        highest <= top + 1e-9,
        "material {highest} over the read {top}"
    );
}
