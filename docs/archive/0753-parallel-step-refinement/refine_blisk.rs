// SPDX-License-Identifier: AGPL-3.0-or-later
//! Times the refinement of the public blisk's tessellation to 0.003125 mm
//! (a quarter of a 0.0125 mm gouge-check limit), the target of a flat end's
//! placement with the Thorough gouge check on. Run it in release mode;
//! `RAYON_NUM_THREADS` sets the thread count.

use std::path::Path;

use openchuck_app::model::TransformStep;
use openchuck_geom::transform::{brep_placement, transform_brep};
use openchuck_import::step::StepImporter;
use openchuck_import::{ImportOptions, ModelImporter};
use openchuck_path::surface::SurfaceSource;
use openchuck_path::{BrepSurface, ToolLine};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::model::ModelGeometry;
use openchuck_types::tool::{Tool, ToolShape};
use openchuck_types::units::Millimetres;

fn main() {
    let bytes = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/step/valid/blisk.step"),
    )
    .unwrap();
    let cancel = CancelToken::new();
    let imported = StepImporter::new()
        .import(
            &bytes,
            &ImportOptions::default(),
            &JobContext::new(&cancel, &NoProgress),
        )
        .unwrap();
    let ModelGeometry::Brep(model) = imported.geometry else {
        panic!("not a B-rep");
    };
    let transform = [
        TransformStep::CentreOnRotaryAxis,
        TransformStep::Translate {
            x: 10.0,
            y: 0.0,
            z: 0.0,
        },
    ];
    let map = brep_placement(&model, &transform).unwrap();
    let placed = transform_brep(&model, &map).unwrap();
    let offset = openchuck_geom::transform::Affine3::translation(Vec3::new(17.990234375, 0.0, 0.0));
    let model = transform_brep(&placed, &offset).unwrap();
    let tool = Tool {
        shape: ToolShape::FlatEnd,
        diameter: Millimetres(3.0),
        flute_length: Millimetres(16.0),
        overall_length: Millimetres(45.0),
        shank_diameter: Millimetres(3.0),
        flute_count: 2,
        material: None,
        centre_cutting: Some(true),
        stick_out: None,
    };
    let profile = tool.profile().unwrap();
    let surface = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(0.003125));
    let line = ToolLine {
        origin: Point3::new(41.266417, -2.008165, -15.885710),
        axis: UnitVec3::new(Vec3::new(0.0, 0.970823, -0.239796)).unwrap(),
    };
    // The import's own gap data first, so the time below is refinement's.
    let _ = surface.tessellation();
    let started = std::time::Instant::now();
    let rest = surface.drop_tool(&profile, &line).unwrap();
    println!(
        "threads {} first refined drop in {:?}, rests at {:?}",
        rayon::current_num_threads(),
        started.elapsed(),
        rest.offset.to_bits()
    );
}
