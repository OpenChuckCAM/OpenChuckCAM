#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
mod support;
use openchuck_path::params::names;
use openchuck_path::{MeshSurface, ParameterValue, SimultaneousFinishing};
use openchuck_testkit::parts::prism;
use openchuck_types::ir::MoveKind;
use openchuck_types::tool::ToolShape;
use openchuck_types::units::{Degrees, Millimetres};
use std::collections::BTreeMap;
use support::{Fixture, generate, run, tool};

fn hub_fin() -> Vec<(f64, f64)> {
    let r = 10.0f64;
    let a0 = (1.0f64 / r).asin();
    let lo = std::f64::consts::FRAC_PI_2 + a0;
    let hi = std::f64::consts::TAU + std::f64::consts::FRAC_PI_2 - a0;
    let n = 120;
    let mut s = Vec::new();
    for i in 0..=n {
        let t = lo + (hi - lo) * f64::from(i) / f64::from(n);
        s.push((r * t.cos(), r * t.sin()));
    }
    s.push((1.0, 35.0));
    s.push((-1.0, 35.0));
    s
}

#[test]
fn probe() {
    for lean in [90.0, 0.0] {
        eprintln!("=== max_hidden_lean {lean}");
        let mesh = prism(&hub_fin(), 0.0, 30.0, 30);
        let surface = MeshSurface::new(&mesh).unwrap();
        let t = tool(
            ToolShape::TaperedBall {
                tip_radius: Millimetres(0.5),
                taper_half_angle: Degrees(4.0),
            },
            6.0,
        );
        let f = Fixture::new(surface, 36.0, &t);
        let v: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, 1.0),
            (names::FEED, 300.0),
            (names::PLUNGE_FEED, 100.0),
            ("max_hidden_lean", lean),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        let path = run(|ctx| generate(&SimultaneousFinishing, &f.input(), &v, ctx)).unwrap();
        let sec = hub_fin();
        let dist = |y: f64, z: f64| {
            let mut d = f64::INFINITY;
            for i in 0..sec.len() {
                let (a, b) = (sec[i], sec[(i + 1) % sec.len()]);
                let (dx, dz) = (b.0 - a.0, b.1 - a.1);
                let t = (((y - a.0) * dx + (z - a.1) * dz) / (dx * dx + dz * dz)).clamp(0.0, 1.0);
                d = d.min(((a.0 + t * dx - y).powi(2) + (a.1 + t * dz - z).powi(2)).sqrt());
            }
            d
        };
        let mut low: Vec<(f64, f64, f64, f64, f64, f64)> = Vec::new();
        for s in path
            .group
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Cutting)
        {
            let ax = f.rotary.to_axis(s.end.tip, s.end.a);
            // gap from the tip ball's centre to the section, less the tip radius
            let c = s.end.tip.to_vec() + s.end.axis.get() * 0.5;
            low.push((
                ax.height,
                s.end.tip.x,
                s.end.a.0.rem_euclid(360.0),
                ax.across,
                dist(c.y, c.z) - 0.5,
                (s.end.tip.y.powi(2) + s.end.tip.z.powi(2)).sqrt(),
            ));
        }
        let mid: Vec<_> = low
            .iter()
            .filter(|l| l.1 > 2.0 && l.1 < 28.0)
            .cloned()
            .collect();
        let mut mid = mid;
        mid.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!(
            "middle (2<x<28): n below -5: {}",
            mid.iter().filter(|l| l.0 < -5.0).count()
        );
        for l in mid.iter().take(6) {
            eprintln!(
                "MID height {:.2} x {:.2} a {:.1} across {:.2} tipgap {:.3} tip_r {:.2}",
                l.0, l.1, l.2, l.3, l.4, l.5
            );
        }
        low.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!("cutting moves {}", low.len());
        for l in low.iter().take(6) {
            eprintln!(
                "height {:.2} x {:.2} a {:.1} across {:.2} tipgap {:.3} tip_r {:.2}",
                l.0, l.1, l.2, l.3, l.4, l.5
            );
        }
        let mut side: Vec<_> = low
            .iter()
            .filter(|l| l.0 < -5.0 && l.4 > 0.5)
            .cloned()
            .collect();
        side.sort_by(|a, b| a.partial_cmp(b).unwrap());
        eprintln!("side-only below -5: {}", side.len());
        for l in side.iter().take(8) {
            eprintln!(
                "SIDE height {:.2} x {:.2} a {:.1} across {:.2} tipgap {:.3} tip_r {:.2}",
                l.0, l.1, l.2, l.3, l.4, l.5
            );
        }
        let mut hist = std::collections::BTreeMap::new();
        for l in low.iter().filter(|l| l.0 < -5.0) {
            *hist.entry((l.4 * 10.0).floor() as i64).or_insert(0) += 1;
        }
        eprintln!("tipgap histogram (0.1 mm bins) below -5: {hist:?}");
        eprintln!("n below -5: {}", low.iter().filter(|l| l.0 < -5.0).count());
    }
}
