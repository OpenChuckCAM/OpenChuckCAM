// SPDX-License-Identifier: AGPL-3.0-or-later
//! Times a STEP part's gap data (the exact-face error of each tessellation
//! triangle, `SurfaceSource::tool_gap_accuracy`) and prints a hash of the
//! errors. Usage: `gap_errors <file.step>`; release mode;
//! `RAYON_NUM_THREADS` sets the threads.

use openchuck_import::step::StepImporter;
use openchuck_import::{ImportOptions, ModelImporter};
use openchuck_path::BrepSurface;
use openchuck_path::surface::SurfaceSource;
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::model::ModelGeometry;

fn main() {
    let path = std::env::args().nth(1).expect("a STEP file");
    let bytes = std::fs::read(path).unwrap();
    let cancel = CancelToken::new();
    let started = std::time::Instant::now();
    let imported = StepImporter::new()
        .import(
            &bytes,
            &ImportOptions::default(),
            &JobContext::new(&cancel, &NoProgress),
        )
        .unwrap();
    println!("import {:?}", started.elapsed());
    let ModelGeometry::Brep(model) = imported.geometry else {
        panic!("not a B-rep");
    };
    println!(
        "faces {} triangles {}",
        model.faces.len(),
        model
            .faces
            .iter()
            .map(|f| f.tessellation.triangles.len())
            .sum::<usize>()
    );
    let surface = BrepSurface::new(&model).unwrap();
    let started = std::time::Instant::now();
    let largest = surface.tool_gap_accuracy();
    println!(
        "threads {} gap data {:?} largest {:?}",
        rayon::current_num_threads(),
        started.elapsed(),
        largest.to_bits()
    );
}
