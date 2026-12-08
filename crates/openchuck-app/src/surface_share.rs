// SPDX-License-Identifier: AGPL-3.0-or-later
//! The exact surface of a STEP part, shared by the operations that machine
//! it (issue #1161; NFR-04).
//!
//! An operation on a STEP part builds [`BrepSurface`] over the part's faces,
//! and the Thorough gouge check measures every tessellation triangle against
//! its exact face: minutes on a part with many B-spline faces, and the same
//! answer for every operation on the same faces. A run that regenerates five
//! operations built it three times. The last few bases are kept here, found
//! by comparing the placed part itself, so a changed part, face choice or
//! setup offset never meets an old one; each operation still has its own
//! drop settings ([`BrepSurface::from_base`]).

use std::sync::Mutex;

use openchuck_path::{BrepBase, BrepSurface};
use openchuck_types::brep::{BrepModel, FaceId};

/// How many bases are kept: a run alternates between a few parts and face
/// choices, and each holds its faces' tessellations and error data.
const KEPT: usize = 3;

struct Entry {
    brep: BrepModel,
    faces: Option<Vec<FaceId>>,
    base: BrepBase,
}

static KEPT_BASES: Mutex<Vec<Entry>> = Mutex::new(Vec::new());

/// The surface over all of `brep`'s faces (`faces` `None`) or over the faces
/// named, with the defaults of [`BrepSurface::new`]; over the base kept from
/// an earlier call for the same part and faces when there is one.
pub(crate) fn surface(
    brep: &BrepModel,
    faces: Option<&[FaceId]>,
) -> Result<BrepSurface, openchuck_path::PathError> {
    if let Ok(mut kept) = KEPT_BASES.lock()
        && let Some(at) = kept
            .iter()
            .position(|e| e.faces.as_deref() == faces && e.brep == *brep)
    {
        // The newest last, so the oldest is the one dropped.
        let entry = kept.remove(at);
        let base = entry.base.clone();
        kept.push(entry);
        return Ok(BrepSurface::from_base(base));
    }
    let made = match faces {
        Some(ids) => BrepSurface::with_faces(brep, ids)?,
        None => BrepSurface::new(brep)?,
    };
    if let Ok(mut kept) = KEPT_BASES.lock() {
        if kept.len() >= KEPT {
            kept.remove(0);
        }
        kept.push(Entry {
            brep: brep.clone(),
            faces: faces.map(<[FaceId]>::to_vec),
            base: made.base(),
        });
    }
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    // One test: the kept bases are process-wide, and the tests of a binary
    // run in one process.
    #[test]
    fn req_nfr_04_operations_on_one_part_share_its_exact_surface_and_a_changed_part_does_not() {
        let shaft = openchuck_testkit::brep::shouldered_shaft(4);
        let a = surface(&shaft, None).unwrap();
        let b = surface(&shaft, None).unwrap();
        assert!(a.base().is_same_as(&b.base()), "the same part, one base");
        // Each has its own settings.
        let exact = surface(&shaft, None).unwrap().with_exact_drops(true);
        assert!(exact.exact_drops());
        assert!(!surface(&shaft, None).unwrap().exact_drops());
        // A face choice is its own base, and is shared by the same choice.
        let ids: Vec<FaceId> = shaft.faces.iter().take(2).map(|f| f.id).collect();
        let part_a = surface(&shaft, Some(&ids)).unwrap();
        let part_b = surface(&shaft, Some(&ids)).unwrap();
        assert!(part_a.base().is_same_as(&part_b.base()));
        assert!(!part_a.base().is_same_as(&a.base()));
        // A changed part never meets an old base.
        let other = openchuck_testkit::brep::shouldered_shaft(5);
        assert_ne!(other, shaft);
        let c = surface(&other, None).unwrap();
        assert!(!c.base().is_same_as(&a.base()));
        // An error is not kept: the same refusal each time.
        let bad = [FaceId(u32::MAX)];
        assert!(surface(&shaft, Some(&bad)).is_err());
        assert!(surface(&shaft, Some(&bad)).is_err());
    }
}
