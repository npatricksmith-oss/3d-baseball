# Integrated visuals review

Independent Codex review of main through 83ad1600.

## Findings

P3 — Returning to the broadcast view mid-throw loses the lead runner. In BbDirector.cpp around line 4436, a camera cut clears CamLastHolder and bCamThrowIn. With the ball already airborne, holder is negative and the previous outfielder is unknown. The next infield reception cannot restore the framing either. This pre-existing limitation also applies to the new framing. The comment claiming detection from this frame alone is misleading. Consider tracking possession across camera changes.

## Verification

Traced the holder sequence outfielder, airborne, infielder with and without a cut. Checked the path projection at first, second and third (1, 2, 3), out-call timing and third-out suppression. Checked reset sampling against the remaining lead time, agent matching, the post-blend bat callback and the completed step's conversion from client centimetres to sim-frame metres. No sim writes or changes to game outcomes found. Source review only, no Unreal build.

Follow-up through 5033a64f verified that possession updates before camera selection and survives the cut. Checked the final receiver’s distance gates and that the reset uses a zero offset unless the pose returns a landing. No further defects found.

## Resolution

Fixed P3. The director tracks possession before selecting a camera and clears it when the ball leaves play. A camera cut resets the pan and lens only.
