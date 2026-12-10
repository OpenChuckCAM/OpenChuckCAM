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

/// The kept bases. The process-wide one is [`KEPT_BASES`]; a test makes its
/// own, so operation tests running beside it cannot evict its entries.
struct Cache {
    kept: Mutex<Vec<Entry>>,
}

static KEPT_BASES: Cache = Cache::new();

#[cfg(test)]
thread_local! {
    /// What a test runs once, on the thread, after a surface is built and
    /// before it is entered in the cache: another job that built the same one.
    static BUILT: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn built_hook() {
    if let Some(job) = BUILT.with(|h| h.borrow_mut().take()) {
        job();
    }
}

impl Cache {
    const fn new() -> Self {
        Self {
            kept: Mutex::new(Vec::new()),
        }
    }

    /// The surface over all of `brep`'s faces (`faces` `None`) or over the
    /// faces named, with the defaults of [`BrepSurface::new`]; over the base
    /// kept from an earlier call for the same part and faces when there is
    /// one.
    fn surface(
        &self,
        brep: &BrepModel,
        faces: Option<&[FaceId]>,
    ) -> Result<BrepSurface, openchuck_path::PathError> {
        if let Ok(mut kept) = self.kept.lock()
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
        #[cfg(test)]
        built_hook();
        if let Ok(mut kept) = self.kept.lock() {
            // Another job may have made the same base while this one built
            // its own outside the lock: use that one, so the two share.
            if let Some(at) = kept
                .iter()
                .position(|e| e.faces.as_deref() == faces && e.brep == *brep)
            {
                let entry = kept.remove(at);
                let base = entry.base.clone();
                kept.push(entry);
                return Ok(BrepSurface::from_base(base));
            }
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
}

/// The surface over all of `brep`'s faces (`faces` `None`) or over the faces
/// named, from the process-wide kept bases ([`Cache::surface`]).
pub(crate) fn surface(
    brep: &BrepModel,
    faces: Option<&[FaceId]>,
) -> Result<BrepSurface, openchuck_path::PathError> {
    KEPT_BASES.surface(brep, faces)
}

#[cfg(test)]
mod tests {
    use super::*;

    // The test's own cache: the process-wide one is used by every operation
    // test, which run beside this one under `cargo test`.
    #[test]
    fn req_nfr_04_operations_on_one_part_share_its_exact_surface_and_a_changed_part_does_not() {
        let cache = Cache::new();
        let surface = |m: &BrepModel, f: Option<&[FaceId]>| cache.surface(m, f);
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

    // Two jobs that miss together each build outside the lock; the second to
    // enter the cache finds the first's entry and shares its base.
    #[test]
    fn req_nfr_04_two_jobs_that_build_the_same_part_together_share_one_base() {
        let cache = std::rc::Rc::new(Cache::new());
        let shaft = std::rc::Rc::new(openchuck_testkit::brep::shouldered_shaft(4));
        let other = std::rc::Rc::new(std::cell::RefCell::new(None));
        let (c, m, o) = (cache.clone(), shaft.clone(), other.clone());
        BUILT.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                *o.borrow_mut() = Some(c.surface(&m, None).unwrap());
            }));
        });
        let outer = cache.surface(&shaft, None).unwrap();
        let inner = other.borrow_mut().take().unwrap();
        assert!(outer.base().is_same_as(&inner.base()), "one base");
        assert_eq!(cache.kept.lock().unwrap().len(), 1, "no duplicate entry");
    }
}
