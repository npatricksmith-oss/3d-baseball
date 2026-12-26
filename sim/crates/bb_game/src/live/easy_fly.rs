//! A ball in the air that a man has time for: he runs no faster than he needs (agent-models
//! §5.2, "No faster than he needs"; issue #149; docs/calibration/2026-12-25-easy-flies.md).
//!
//! His first reads of a high fly are metres off and move from look to look. A man who ran hard
//! at each of them made a loop of up to 12 m under a ball that came down close to him. Skilled
//! fielders do not run to a spot and wait there: with less far to go, or a higher ball, they run
//! more slowly and get there with the ball (McLeod & Dienes 1996, experiments 1 and 2).
use super::*;

/// When a man who goes for a ball in the air means to be on his spot. That is the slack a sure
/// call keeps (`CALL_SLACK_S`) and the time by which he counts as early (`EARLY_MARGIN_S`)
/// before the ball by his latest read, so that he can still call it and still be early for it.
/// Going to his set-up behind it (agent-models §5.5), in time to be settled there and come
/// through. `None`: a ball he does not take on its first flight, or a man already coming through.
pub(super) fn be_there_by(fd: &Fielder) -> Option<f64> {
    let first_bounce = fd.belief.as_ref().and_then(BallPath::first_bounce);
    let in_the_air = fd.approach.is_none()
        && fd.doubt_read.is_some()
        && fd.t_int.is_finite()
        && first_bounce.is_none_or(|b| b.0 >= fd.t_int);
    let before = match fd.setup {
        0 => CALL_SLACK_S + EARLY_MARGIN_S,
        1 => come_back_s(&fd.a) + SETUP_SPARE_S,
        _ => return None,
    };
    in_the_air.then_some(fd.t_int - before)
}
