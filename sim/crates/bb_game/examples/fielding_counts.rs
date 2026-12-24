//! Count first-base coverage and deep returns in literal seeds 0..N.
//! cargo run --release -p bb_game --example fielding_counts -- 100
use bb_game::{
    game::Game,
    live::{choice_trace, job_trace},
};
use bb_rules::{Event, Input, OutKind};

fn main() {
    let games = std::env::args().nth(1).unwrap().parse::<u64>().unwrap();
    let (mut deep, mut via, mut received, mut relays, mut flies, mut fly_via) = (0, 0, 0, 0, 0, 0);
    let (mut covers, mut feeds, mut running, mut touches) = (0, 0, 0, 0);
    let (mut signals, mut cut, mut direct_returns, mut redirected) = (0, 0, 0, 0);
    let (mut ground_breaks, mut from_first, mut ground_feeds) = (0, 0, 0);
    job_trace::ON.set(true);
    for seed in 0..games {
        let mut g = Game::new(seed, true);
        loop {
            let (step, choices) = choice_trace::capture(|| g.step_pitch());
            let Some(step) = step else { break };
            let jobs = job_trace::take();
            let v = &step.viz;
            signals += usize::from(v.first_base_call.is_some());
            // Same grounder definition as the infield's first read.
            let ground = step.record.contact_state.is_some_and(|(at, _)| {
                step.batted
                    .as_ref()
                    .and_then(|p| p.first_bounce())
                    .is_some_and(|(t, x, y)| t - at < 1.0 && x.hypot(y) < 25.0)
            });
            // Count a break once per play, after he actually moves towards first.
            if jobs.iter().any(|k| k.job[0] == 11 && k.vel[0].x > 2.0) {
                covers += 1;
                ground_breaks += usize::from(ground);
            }
            // "decide" is his two-out choice; the throw or carry has its own record.
            for c in choices
                .iter()
                .filter(|c| !matches!(c.action, "carry" | "decide"))
            {
                let next = v.secured.iter().find(|s| s.0 > c.t);
                if c.base == 1
                    && !c.through
                    && let Some(&(t, id)) = next
                    && id & 127 == 1
                {
                    feeds += 1;
                    ground_feeds += usize::from(ground);
                    from_first += usize::from(c.holder & 127 == 3);
                    let speed = jobs.iter().rev().find(|k| k.t < t).unwrap().vel[0].norm();
                    running += usize::from(speed > 2.0);
                    touches += usize::from(step.facts.iter().any(|f| matches!(f,
                        Input::BaseTouched { t: touch, agent, base: 1, holding_ball: true } if *agent == id && *touch >= t
                    )));
                }
                // Measure depth at the catch, before the thrower's steps in.
                if c.holder & 127 < 7 || !step.facts.iter().any(|f| matches!(f,
                    Input::GloveSecured { t, x, y, .. } if *t == c.possession && x.hypot(*y) > 80.0
                )) {
                    continue;
                }
                deep += 1;
                let fly = step.rules_events.iter().any(|e| {
                    matches!(
                        e,
                        Event::RunnerOut {
                            kind: OutKind::FlyOut,
                            ..
                        }
                    )
                });
                flies += usize::from(fly);
                // Credit a relay only on a second release by the man who caught it.
                let threw_on = |t, id| {
                    v.released
                        .iter()
                        .find(|s| s.0 > t)
                        .is_some_and(|s| s.1 == id)
                };
                if !c.through {
                    if c.action == "return" {
                        direct_returns += 1;
                    }
                    if let Some(&(t, id)) = next
                        && (3..=6).contains(&(id & 127))
                        && jobs
                            .iter()
                            .rev()
                            .find(|k| k.t < t)
                            .is_some_and(|k| (21..=24).contains(&k.job[(id & 127) as usize - 1]))
                    {
                        cut += 1;
                        redirected += usize::from(threw_on(t, id));
                    }
                    continue;
                }
                via += 1;
                fly_via += usize::from(fly);
                if let Some(&(t, id)) = next
                    && (3..=6).contains(&(id & 127))
                {
                    received += 1;
                    relays += usize::from(threw_on(t, id));
                }
            }
        }
    }
    println!(
        "{signals} wave-offs, {direct_returns} deep direct returns with no play, {cut} deep direct throws cut ({redirected} thrown on)"
    );
    println!(
        "{games} games, {deep} deep throws, {via} via cutoff ({received} received, {relays} thrown on), {fly_via}/{flies} via after fly outs"
    );
    println!(
        "{covers} pitcher breaks ({ground_breaks} on grounders), {feeds} catches at first ({ground_feeds} on grounders, {from_first} from first baseman, {running} moving >2 m/s), {touches} touches"
    );
}
