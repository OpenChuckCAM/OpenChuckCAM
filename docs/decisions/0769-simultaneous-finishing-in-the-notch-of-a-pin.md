# 0769: Simultaneous finishing reads the normal of an edge contact from the ball's centre, treats a face along the axis as no guide to A, and follows a jump of the target (OP-05, OP-06, OP-12; issue #1311)

- **Status:** Accepted by the project owner on 2026-12-20 (answer to Q-137), relayed by the coordinator (decision 0049). Originally: Proposed by lane lane-1311 on 20 Dec 2026; the owner had chosen to fix the path rather than only explain it, in answer to a question on issue #1311.
- **Date:** 20 Dec 2026.
- **Issues:** [#1311](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1311) (split from #1305, item (d) of OI-2365).
- **Requirements:** OP-05 and OP-06 (the axis follows the normal), OP-12 (never cut into the model beyond the tolerance), NFR-06 and GC-07 (determinism), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Builds on:** [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (Q-SE3-NORMAL: the drive's normal for a round tip is read where the dropped ball touches), [decision 0763](0763-simultaneous-contact-and-spacing-fixes.md).
- **Open items:** adds OI-2369 (what is left of the problem); updates OI-2365 item (d).
- **Library API:** no public change.

## Context

On the public crankshaft, finishing with a ball at the defaults reported "the largest tilt used is 88.3 degrees" (1.3 on 0.55.0) and "some moves leave up to 0.2143 mm of material". A bisect of `main` puts the change at #1194, the continuous seed of decision 0729: since then a round tip's drive normal is read at the exact surface point nearest the ball's centre, where the ball touches, and not at the ray's hit point. The 1.3 degrees of 0.55.0 was measured against a normal that was not where the tool cuts.

Where a pin meets a face across the axis (X 10, 15, 25, 30 of the example) the ball rests in a notch, touching the pin and the face or the face's rim. Three things went wrong there:

1. The normal at the nearest point of an *edge* is the face's, the other face's, or their mean, and which one the exact query returns changes with the least move of the ball.
2. When the ball rests on the face itself, the normal is along X. Its angle across the axis, the only angle A can follow, is the polar angle of a few thousandths of a unit and is noise, yet the plan took it as a target.
3. Between two samples (0.5 degree of drive angle) where the ball passes from the pin to the web the target jumps; the plan was a straight line across the jump, so a pose inside it was up to half the jump off its own normal.

![A ball resting in the notch of a pin and a web: two contacts, two normals](0769-simultaneous-finishing-in-the-notch-of-a-pin.svg)

## Decision

1. **The normal is the direction from the contact to the ball's centre** (exact parts, round tips). It equals the face's normal on a smooth face and turns continuously as the ball rolls round an edge. The face's own normal is kept where the two disagree in sign.
2. **A short stretch on a face along the axis, or in an ambiguous contact, does not set the plan.** A drive whose normal's part across the axis is under 0.5 (the surface slopes more than 60 degrees along the axis), or whose contact is ambiguous (the nearest surface changes by more than 15 degrees of that angle when the centre moves 0.05 mm either way across the ray), is *free*. A stretch of free samples that the drive crosses in no more than 30 degrees of drive angle and 2 mm along the part (on an axial pass the drive angle does not change, so the length decides) is left to its neighbours: between two other samples the taut string runs straight across it, at the end of a run it takes the nearest angle. A longer stretch (a dome's nose, a steep shoulder the drive winds round several turns, a ring on a steep cone, an oblique cut along an axial pass) keeps its own angles and winding, so A still turns with the drive there. The note on the largest tilt leaves out poses on faces that slope more than 60 degrees (the note on the slope along the axis reports them) but counts ambiguous contacts whose normal is across the axis, so it does not hide a lean the plan did not follow.
3. **A jump of the target is located.** On an exact part, where the target of two neighbouring samples differs by more than twice the largest tilt plus 5 degrees, the interval is halved (30 times) towards the larger change, and the last sample either side of the jump joins the plan, so the plan is level either side and steep only at the jump. On a mesh this was tried and left out: it made the blade test `req_op_20_blades_without_a_hub_are_finished_on_both_sides` cut 0.17 mm into a blade, and the mesh's smoothed normal does not jump this way.

```mermaid
flowchart TD
  S[Sample the drive along the track] --> N{Round tip on an exact face?}
  N -- yes --> C[Normal = centre minus contact]
  N -- no --> R[Ray's own normal, as before]
  C --> F{Face along the axis, or ambiguous contact?}
  F -- short free stretch --> D[Stretch left to its neighbours]
  F -- no --> J{Target jumps from the next sample?}
  J -- yes --> H[Halve to the jump; keep both sides]
  J -- no --> P[Taut string through the band]
  H --> P
  D --> P
```

## Alternatives considered

- **Only reword the note and the guide.** Left the 0.2143 mm and a note that read 88 degrees for a path that was not 88 degrees from anything the tool cuts; the owner chose to fix the path.
- **Denser sampling.** 0.02 mm in place of 0.1 mm changed nothing (the jumps are between samples however close).

## Consequences

- On the public crankshaft with a 3.175 mm ball at the defaults, the note reads 39.1 degrees, not 88.3 (ambiguous contacts counted), and the warning 0.1217 mm, not 0.2143. Programs of exact parts with a ball change at pin-to-face notches; meshes do not change.
- OI-2369: what is left. The remaining poses are at the rim of the web, where the ball passes from the pin to the web within a step far finer than a sample and A has to swing by tens of degrees; the checks keep each move from cutting in, and the left material is reported.

## Verification

Environment: release builds, 4-core container; base `main` `e5f7a81`.

- `step_strategies::req_op_05_req_op_06_simultaneous_finishing_follows_the_notches_of_the_crankshaft` (kernel): the note's tilt is under 40 degrees and the material left under 0.15 mm on the corpus crankshaft. Before the change the note read 85.8 degrees; after it passes.
- `simultaneous::tests::req_op_06_a_steep_stretch_the_drive_winds_round_keeps_its_angles` (review): a nose, a start, a multi-turn shoulder and a ring pinned at its first sample keep their angles and winding; `req_op_06_a_long_steep_stretch_of_an_axial_pass_keeps_its_angles` (review, constant drive angle); the short-stretch test is `req_op_06_samples_on_a_face_along_the_axis_are_left_to_their_neighbours`.
- `openchuck-path` library tests (319) and the simultaneous integration tests pass; the blade test above fails with a mesh jump search and passes with the exact-only search.
- The example project (finish only, ball 3.175x22, defaults): tilt 88.3 to 39.1 degrees, material left 0.2143 to 0.1217 mm.

**Not verified.** That 0.1217 mm is really left on the part (the simulation's own figure is the unroughed stock); no machine run (NFR-12). Generation time was not measured on a whole job.
