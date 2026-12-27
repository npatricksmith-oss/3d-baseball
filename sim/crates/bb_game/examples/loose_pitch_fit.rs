//! How often runners would advance on big-league pitches in our game, beside how often they did.
//! Input lines (analysis/statcast/pitches_that_get_away.py): runners on (like 1-3), the bases
//! from where somebody advanced on a wild pitch or passed ball (like 13; - for nobody), then the tracked x0 y0 z0 vx vy vz ax ay
//! az in feet.
//! Usage: `cargo run --release -p bb_game --example loose_pitch_fit -- <file> [name=value ...]`
use bb_agents::running::{LEAGUE_TAU_S, LeadSize, ShuffleParams};
use bb_game::loose_pitch::{CatcherParams, LooseReadParams, Reader, Receiving};
use bb_game::play::FielderAttrs;
use bb_math::Vec3;
use bb_physics::{BallState, FlightEnv};
use std::collections::BTreeMap;

const FT: f64 = 0.3048;

fn main() {
    let mut args = std::env::args().skip(1);
    let text = std::fs::read_to_string(args.next().expect("a file of pitches")).unwrap();
    let (mut c, mut l) = (CatcherParams::default(), LooseReadParams::default());
    for a in args {
        let (k, v) = a.split_once('=').expect("name=value");
        let v: f64 = v.parse().unwrap();
        *match k {
            "half" => &mut c.block_half_m,
            "top" => &mut c.block_top_m,
            "hop" => &mut c.hop_sigma,
            "kick" => &mut c.kick,
            "spread" => &mut c.kick_log_sigma,
            "side" => &mut c.glove_side_m,
            "up" => &mut c.glove_top_m,
            "glove" => &mut c.glove_sigma_m,
            "clean" => &mut c.clean_m,
            "drop" => &mut c.drop,
            "spare" => &mut l.spare_s,
            "react" => &mut l.react_s,
            _ => panic!("no value {k}"),
        } = v;
    }
    let env = FlightEnv::default_env();
    let field = Default::default();
    let home = bb_game::play::positions_called(
        bb_observe::Hand::Right,
        true,
        false,
        0,
        Default::default(),
    );
    // By where it bounced or crossed: pitches, advances in MLB, advances here, went by him.
    let mut rows: BTreeMap<String, [f64; 4]> = BTreeMap::new();
    let mut states: BTreeMap<String, [f64; 4]> = BTreeMap::new();
    for (i, line) in text.lines().enumerate() {
        let w: Vec<&str> = line.split_whitespace().collect();
        let v: Vec<f64> = w[2..]
            .iter()
            .map(|x| x.parse::<f64>().unwrap() * FT)
            .collect();
        let (r0, v0, a) = (
            Vec3::new(v[0], v[1], v[2]),
            Vec3::new(v[3], v[4], v[5]),
            Vec3::new(v[6], v[7], v[8]),
        );
        let at = |t: f64| (r0 + v0 * t + a * (0.5 * t * t), v0 + a * t);
        // Up to just before the ground, or to two feet in front of the plate.
        let mut t = 0.0;
        while at(t).0.y > 1.0 && at(t).0.z > 0.1 {
            t += 0.002;
        }
        let (r, vel) = at(t);
        // The spin that would bend it as it bent, at 2,200 rpm.
        let bend = a + Vec3::Z * 9.81;
        let axis = vel.cross(bend);
        let s0 = BallState {
            r,
            v: vel,
            w: axis.normalized() * 230.0,
        };
        let front = Vec3::Y * 0.0 + at(((1.4167 * FT - r.y) / vel.y) + t).0;
        let key = if r.z <= 0.11 {
            format!(
                "dirt {}",
                ["0-2 ft before the plate", "2-4", "4+"]
                    [((r.y / FT - 1.4167) / 2.0).clamp(0.0, 2.0) as usize]
            )
        } else if front.z < 0.6 * FT {
            "dirt at the plate".into()
        } else {
            format!(
                "air {}",
                if front.z > 4.8 * FT {
                    "high"
                } else if front.z < 1.2 * FT {
                    "low"
                } else {
                    "mid"
                }
            )
        };
        let key = format!("{key}, {} ft", (front.x.abs() / FT).floor().min(3.0));
        let rec = Receiving {
            env: &env,
            field: &field,
            seed: 1,
            play: i as u32,
            catcher: 0x182,
            attrs: FielderAttrs::average(1),
            pos: home[1],
        };
        let (mut goes, mut by) = (false, false);
        for from in b'1'..=b'3' {
            if w[0].contains(from as char) {
                let e = states
                    .entry(format!("from {}, {}", from as char, w[0]))
                    .or_default();
                e[0] += 1.0;
                e[1] += w[1].contains(from as char) as u8 as f64;
            }
        }
        if let Some(loose) = rec.gets_away(s0, t, &c) {
            by = loose.by_him;
            let sh = ShuffleParams {
                commit_s: 0.0,
                ..Default::default()
            };
            // The clock of the tracked pitch starts 50 ft from the plate, near the release.
            for from in (1..=3u8)
                .rev()
                .filter(|b| w[0].contains((b'0' + b) as char))
            {
                let runner = Reader {
                    id: from as u16,
                    from,
                    primary_s: bb_game::live::primary_s(from, LeadSize::Normal),
                    shuffle: &sh.off(from),
                    v_max: 8.3,
                    tau: LEAGUE_TAU_S,
                };
                let open = from == 3 || goes || !w[0].contains((b'1' + from) as char);
                if open && runner.goes(&rec, &loose, home[0], &l) {
                    goes = true;
                    states.get_mut(&format!("from {from}, {}", w[0])).unwrap()[2] += 1.0;
                }
            }
        }
        for (map, k) in [(&mut rows, key), (&mut states, w[0].to_string())] {
            let e = map.entry(k).or_default();
            e[0] += 1.0;
            e[1] += (w[1] != "-") as u8 as f64;
            e[2] += goes as u8 as f64;
            e[3] += by as u8 as f64;
        }
    }
    println!(
        "{:38} {:>7} {:>6} {:>6} {:>8}",
        "", "pitches", "MLB", "ours", "went by"
    );
    let mut all = [0.0; 4];
    for map in [&rows, &states] {
        all = [0.0; 4];
        for (k, e) in map {
            println!("{k:38} {:7} {:6} {:6} {:8}", e[0], e[1], e[2], e[3]);
            if !k.starts_with("from") {
                (0..4).for_each(|j| all[j] += e[j]);
            }
        }
    }
    println!("all {all:?}");
}
