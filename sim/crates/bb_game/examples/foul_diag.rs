//! Foul diagnostics: where contact goes (spray, launch), what timing error produced it, and
//! the Statcast-style swing measures of research note R13 (docs/research/r13-foul-direction.md)
//! with the MLB values beside them.
//!
//! Usage: `cargo run --release -p bb_game --example foul_diag -- [PAs] [timing σ ms] [bat-control σ cm] [K_perception] [bat angle °]`
//!
//! The optional bat angle is a counterfactual (R13 check 4): the swing template's pivot is
//! swung about a middle-middle aim point so the bat meets it at that vertical angle
//! (`SwingTemplate::with_bat_angle`); `-` keeps an earlier argument's default.
//!
//! Definitions (R13 "Sources"): attack direction (AD) is the horizontal direction of the
//! sweet spot's velocity at the bat-ball intercept, pull-positive; attack angle (AA) its
//! elevation. For a whiff the intercept is the instant of closest approach. Intercept depth
//! is the ball's y at that instant relative to the batter's mean, positive out front. The
//! vertical bat angle is the bat axis' elevation (negative = barrel below the hands); swing
//! path tilt is the swing plane's angle to the ground; swing length is the sweet spot's
//! path over the last 150 ms. Check swings are left out of the swing measures (Statcast
//! keeps competitive swings only). The pitch is re-resolved from the recorded release and
//! executed swing, which reproduces the world's result exactly (asserted).
use bb_game::pa::{B1Report, Call, Knobs, Matchup, PA_PLAY_STRIDE, PitchRecord, simulate_pa};
use bb_math::{Vec3, m};
use bb_observe::{Hand, PitchType};
use bb_physics::contact::BatPose;
use bb_physics::flight::Crossing;
use bb_world::pitch::{SwingResult, pitch_flight, resolve_pitch};

const DEG: f64 = 180.0 / core::f64::consts::PI;
const IN: f64 = 0.0254;

fn pct(v: &[f64], q: f64) -> f64 {
    if v.is_empty() {
        return f64::NAN;
    }
    let mut v = v.to_vec();
    v.sort_by(|a, b| a.total_cmp(b));
    v[((v.len() - 1) as f64 * q) as usize]
}
fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len().max(1) as f64
}
fn sd(v: &[f64]) -> f64 {
    let mu = mean(v);
    m::sqrt(v.iter().map(|x| (x - mu) * (x - mu)).sum::<f64>() / v.len().max(1) as f64)
}
/// Least-squares slope of y on x.
fn slope(x: &[f64], y: &[f64]) -> (f64, f64) {
    let (mx, my) = (mean(x), mean(y));
    let sxy: f64 = x.iter().zip(y).map(|(a, b)| (a - mx) * (b - my)).sum();
    let sxx: f64 = x.iter().map(|a| (a - mx) * (a - mx)).sum();
    let syy: f64 = y.iter().map(|b| (b - my) * (b - my)).sum();
    (sxy / sxx, sxy / m::sqrt(sxx * syy))
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    FairPull,
    FairOppo,
    Foul,
    Whiff,
}

/// One competitive swing, measured at the intercept.
struct Sw {
    out: Outcome,
    ty: PitchType,
    /// Normalized pitch height at the plate: 0 = zone bottom, 1 = zone top.
    h: f64,
    /// Plate x toward the batter from the plate's center, m (+ = inside).
    x_in: f64,
    ad: f64,
    aa: f64,
    vba: f64,
    tilt: f64,
    length_ft: f64,
    bat_mph: f64,
    /// Intercept y, m (made relative to the mean later).
    y: f64,
    /// Contact only: exit speed mph, launch angle °, landing direction ° (pull-positive).
    ev: f64,
    la: f64,
    land_dir: f64,
    /// Launch direction (exit velocity), pull-positive, degrees.
    launch_dir: f64,
    /// Whiff only, judged against the bat's axis extended past the tip (the world's
    /// closest-approach station is clamped to the bat, so "closest at the tip" alone does not
    /// say whether a longer bat would have hit): 1 = a longer barrel would have hit, 2 = inside
    /// the knob, 3 = the closest approach is at the edge of the contact search window, 4 = the
    /// ball passed above the bat (swung under it), 5 = below it (swung over it).
    miss: u8,
    /// Whiff only: surface clearance from the extended axis, cm, and how far past the tip the
    /// ball's axial station was, cm (0 if within the bat).
    clear_cm: f64,
    past_tip_cm: f64,
    /// Intercept time minus the swing's nominal contact time, ms.
    dt_ms: f64,
    /// Where the swing was aimed, against the ball: the executed swing's timing error (its
    /// nominal contact time minus when the ball truly reaches the sweet spot's depth then, ms,
    /// negative = early) and its height error there (sweet spot above the ball's center, cm,
    /// positive = the bat over the ball), split into the batter's aim (his perceived point
    /// minus the true one at his contact depth), the template's aim offset, and the rest
    /// (execution noise and the aim-to-sweet-spot depth difference).
    t_err_ms: f64,
    h_nom_cm: f64,
    h_aim_cm: f64,
    h_off_cm: f64,
    /// Whiff only: the bat axis above the ball's center at closest approach, cm. Its excess
    /// over `h_nom_cm` is what the swing's path added between nominal and the intercept.
    h_int_cm: f64,
    /// The batter read the pitch type right at commit (`PitchRecord::read`; the final read of
    /// the adjustment loop is not recorded).
    read_ok: bool,
    /// At the last adjustment tick: the batter's estimate minus his aim (what he knew and had
    /// not yet corrected), height cm and timing ms; and his estimate minus the truth at the
    /// estimate's own depth (height cm). The aim error is measured at the aim's depth, so the
    /// three do not sum exactly when the two depths differ.
    gap_z_cm: f64,
    gap_t_ms: f64,
    est_z_cm: f64,
    /// Horizontal direction of the bat's face (square to the barrel), pull-positive, degrees.
    axis_dir: f64,
    /// Pitch speed at release, mph.
    pitch_mph: f64,
}

fn measure(mu: &Matchup, p: &PitchRecord) -> Option<Sw> {
    let sw = p.swing?;
    if !p.swung || p.check_swing || sw.t_brake.is_some() {
        return None;
    }
    let side = match mu.batter.bats {
        Hand::Right => 1.0,
        Hand::Left => -1.0,
    };
    let res = resolve_pitch(&mu.env, p.release, Some(&sw), &mu.bat);
    let (t, y, contact) = match &res.swing {
        SwingResult::Contact(b) => {
            let (ev, la, _) = p.batted.expect("re-resolved contact matches the record");
            assert!((b.exit_speed - ev).abs() < 1e-9 && (b.launch_angle - la).abs() < 1e-9, "re-resolution differs from the world");
            (b.contact.point.t, b.contact.point.ball.r.y, Some(b))
        }
        SwingResult::Miss(ca) => {
            assert!(p.batted.is_none(), "re-resolved miss matches the record");
            (ca.t, res.pitch.at(ca.t).0.y, None)
        }
        SwingResult::NoSwing => return None,
    };
    let uss = mu.bat.profile.length() - mu.bat.contact.ss_from_tip;
    let v_ss = |t: f64| {
        let k = sw.at(t);
        k.point_velocity(k.point(uss), mu.bat.mass.u_cm)
    };
    let k = sw.at(t);
    let v = v_ss(t);
    // The `dir=` counterfactual turns the bat past the direction Statcast reports.
    let ad = (m::atan2(-side * v.x, v.y) - mu.template.direction) * DEG;
    let aa = m::atan2(v.z, m::hypot(v.x, v.y)) * DEG;
    let vba = m::asin(k.axis.z) * DEG;
    let tilt = m::acos(sw.n.z.abs().min(1.0)) * DEG;
    let steps = 150;
    let mut len = 0.0;
    for i in 0..steps {
        let tt = t - 0.150 + (i as f64 + 0.5) * 0.150 / steps as f64;
        len += v_ss(tt).norm() * 0.150 / steps as f64;
    }
    let plate = p.plate.unwrap_or(Vec3::ZERO);
    let h = (plate.z - mu.zone.bottom) / (mu.zone.top - mu.zone.bottom);
    let x_in = -side * plate.x;
    let (mut miss, mut clear_cm, mut past_tip_cm, mut h_int_cm) = (0, f64::NAN, f64::NAN, f64::NAN);
    if let SwingResult::Miss(ca) = &res.swing {
        let len_bat = mu.bat.profile.length();
        let ball = res.pitch.at(ca.t).0;
        let u_raw = (ball - k.knob).dot(k.axis);
        let u_c = u_raw.max(0.0);
        let tr = ball - (k.knob + k.axis * u_c);
        clear_cm = 100.0 * (tr.norm() - mu.bat.profile.radius(u_c.min(len_bat)) - mu.env.ball.radius);
        past_tip_cm = 100.0 * (u_raw - len_bat).max(0.0);
        h_int_cm = -100.0 * tr.z;
        let (lo, hi) = (sw.t_c - bb_physics::contact::WINDOW_S, sw.t_c + bb_physics::contact::WINDOW_S);
        miss = if (ca.t - lo).abs() < 2e-4 || (ca.t - hi).abs() < 2e-4 {
            3
        } else if u_raw > len_bat && clear_cm <= 0.0 {
            1
        } else if u_raw < 0.0 {
            2
        } else if tr.z > 0.0 {
            4
        } else {
            5
        };
    }
    let dt_ms = 1000.0 * (t - sw.t_c);
    let free = pitch_flight(&mu.env, p.release);
    let ss = sw.at(sw.t_c).point(uss);
    // A pitch that comes down before the sweet spot's depth has no nominal error; the swing
    // stays in every other measure.
    let (t_err_ms, h_nom_cm) = match free.find(Crossing::YBelow(ss.y)) {
        Some(tb) => (1000.0 * (sw.t_c - tb), 100.0 * (ss.z - free.at(tb).0.z)),
        None => (f64::NAN, f64::NAN),
    };
    let read_ok = p.read == p.ty;
    let (gap_z_cm, gap_t_ms) = p.known_gap.map_or((f64::NAN, f64::NAN), |g| (100.0 * g.y, 1000.0 * g.z));
    let h_aim_cm = p.aim_error.map_or(f64::NAN, |e| 100.0 * e.y);
    let h_off_cm = 100.0 * mu.template.aim_offset_z;
    let est_z_cm = p.est_error.map_or(f64::NAN, |e| 100.0 * e.y);
    let (out, ev, la, land_dir, launch_dir) = match contact {
        Some(b) => {
            let land = b.flight.last().s.r;
            // Pulled or opposite by where the ball comes down (R13 uses the hit coordinates;
            // the unobstructed first landing stands in for them), not by its launch direction.
            let land_pull = -side * land.x;
            let out = if matches!(p.call, Call::Foul | Call::FoulTip) {
                Outcome::Foul
            } else if land_pull >= 0.0 {
                Outcome::FairPull
            } else {
                Outcome::FairOppo
            };
            (out, b.exit_speed / 0.44704, b.launch_angle * DEG, m::atan2(-side * land.x, land.y) * DEG, -side * b.spray_angle * DEG)
        }
        None => (Outcome::Whiff, f64::NAN, f64::NAN, f64::NAN, f64::NAN),
    };
    Some(Sw {
        out,
        ty: p.ty,
        h,
        x_in,
        ad,
        aa,
        vba,
        tilt,
        length_ft: len / 0.3048,
        bat_mph: v.norm() / 0.44704,
        y,
        ev,
        la,
        land_dir,
        launch_dir,
        miss,
        clear_cm,
        past_tip_cm,
        dt_ms,
        t_err_ms,
        h_nom_cm,
        h_aim_cm,
        h_off_cm,
        h_int_cm,
        read_ok,
        gap_z_cm,
        gap_t_ms,
        est_z_cm,
        axis_dir: m::atan2(k.axis.y, side * k.axis.x) * DEG,
        pitch_mph: p.release.v.norm() / 0.44704,
    })
}

fn main() {
    // Positional arguments, then `key=value` counterfactuals of the mid-swing correction:
    // `adj=<m/s>` (Adjustability), `cut=<ms>` (adjustment cutoff before the aim time),
    // `phase=<fraction>` (phase-rate change); and of the swing's turn: `q=<ratio>` (hands' rate
    // ratio at contact), `cx=<m>` (hand-arc center x).
    let args: Vec<String> = std::env::args().collect();
    let pos = |i: usize| args.iter().filter(|a| !a.contains('=')).nth(i).cloned();
    let flag = |k: &str| args.iter().find_map(|a| a.strip_prefix(&format!("{k}=")).and_then(|v| v.parse::<f64>().ok()));
    let n: u32 = pos(1).and_then(|s| s.parse().ok()).unwrap_or(3000);
    let mut mu = Matchup::average();
    mu.knobs = Knobs::calibrated_m3();
    if let Some(t) = pos(2).and_then(|s| s.parse::<f64>().ok()) {
        mu.batter.timing = t / 1000.0;
    }
    if let Some(c) = pos(3).and_then(|s| s.parse::<f64>().ok()) {
        mu.batter.bat_control = c / 100.0;
    }
    if let Some(k) = pos(4).and_then(|s| s.parse::<f64>().ok()) {
        mu.knobs.perception = k;
    }
    let mid = Vec3::new(0.0, mu.template.contact_y(&mu.batter, 0.0), 0.5 * (mu.zone.bottom + mu.zone.top));
    if let Some(a) = pos(5).and_then(|s| s.parse::<f64>().ok()) {
        mu.template = mu.template.with_bat_angle(&mu.batter, mid, a.to_radians());
    }
    if let Some(v) = flag("adj") {
        mu.batter.adjustability = v;
    }
    if let Some(v) = flag("cut") {
        mu.template.adj_cutoff_s = v / 1000.0;
    }
    if let Some(v) = flag("q") {
        mu.template.hand_rate_ratio = v;
    }
    if let Some(v) = flag("cx") {
        mu.template.center_x = v;
    }
    if let Some(v) = flag("phase") {
        mu.template.adj_phase_frac = v;
    }
    // Tangential restitution e_t of the bat–ball collision held constant, a counterfactual
    // (default: e_t(|c_n|), physics-spec §8.2.1; docs/calibration/2026-11-14-collision-sloped-barrel.md §7).
    if let Some(v) = flag("et") {
        mu.bat.contact = mu.bat.contact.with_constant_e_t(v);
        println!("bat–ball tangential restitution e_t {v:.3} (counterfactual)");
    }
    // How much farther round toward the pull side the bat is at contact than Statcast's attack
    // direction says, degrees (docs/calibration/2026-12-26-thin-tips-slide.md §4), and the
    // friction between ball and bat.
    if let Some(v) = flag("dir") {
        mu.template.direction = v.to_radians();
        println!(
            "bat at contact {v:.1}° farther round than Statcast's attack direction (counterfactual)"
        );
    }
    if let Some(v) = flag("mu") {
        mu.bat.contact.mu = v;
        println!("ball–bat friction {v:.2} (counterfactual)");
    }
    // The bat's lag at contact λ_c, degrees (docs/calibration/2026-11-14-bat-angle-at-contact.md).
    if let Some(v) = flag("lag") {
        mu.template.lag_c = v.to_radians();
        println!("bat's lag at contact λ_c {v:.1}°");
    }
    println!(
        "adjustment: Adjustability {:.2} m/s, cutoff {:.0} ms, phase ±{:.0}%",
        mu.batter.adjustability,
        1000.0 * mu.template.adj_cutoff_s,
        100.0 * mu.template.adj_phase_frac
    );
    println!(
        "timing σ {:.1} ms, bat-control σ {:.2} cm, K_perception {}, bat angle at a middle-middle aim {:.1}°",
        1000.0 * mu.batter.timing,
        100.0 * mu.batter.bat_control,
        mu.knobs.perception,
        mu.template.bat_angle(&mu.batter, mid) * DEG
    );
    let mut rep = B1Report::default();
    let (mut spray, mut la, mut terr, mut zerr) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut contacts, mut fouls, mut back, mut pull, mut oppo, mut swings) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    let mut sws: Vec<Sw> = Vec::new();
    for i in 0..n {
        let pa = simulate_pa(&mu, 1, i * PA_PLAY_STRIDE);
        rep.add(&pa);
        for p in &pa.pitches {
            swings += p.swung as u32;
            if let Some(s) = measure(&mu, p) {
                sws.push(s);
            }
            let Some((_, l, s)) = p.batted else { continue };
            contacts += 1;
            let (l, s) = (l * DEG, s * DEG);
            spray.push(s);
            la.push(l);
            if let Some(e) = p.aim_error {
                terr.push(1000.0 * e.z);
                zerr.push(100.0 * e.y);
            }
            if matches!(p.call, Call::Foul | Call::FoulTip) {
                fouls += 1;
                if s.abs() > 90.0 || l > 90.0 {
                    back += 1;
                } else if s < 0.0 {
                    pull += 1;
                } else {
                    oppo += 1;
                }
            }
        }
    }
    let c = contacts.max(1) as f64;
    println!("swings {swings}, contact {contacts} ({:.1}%), foul {:.1}% of contact: pull side {:.1}, opposite {:.1}, backward {:.1}", 100.0 * c / swings as f64, 100.0 * fouls as f64 / c, 100.0 * pull as f64 / c, 100.0 * oppo as f64 / c, 100.0 * back as f64 / c);
    for (name, v) in [("spray °", &spray), ("launch °", &la), ("aim timing error ms", &terr), ("aim height error cm", &zerr)] {
        println!("{name:20} p5 {:7.1}  p25 {:7.1}  p50 {:7.1}  p75 {:7.1}  p95 {:7.1}", pct(v, 0.05), pct(v, 0.25), pct(v, 0.5), pct(v, 0.75), pct(v, 0.95));
    }
    let out: Vec<String> = rep.rows().iter().map(|(_, name, v, _, lo, hi)| format!("{name} {v:.1}{}", if v < lo || v > hi { "*" } else { "" })).collect();
    println!("{}", out.join(" | "));
    statcast_tables(&sws);
    // One row per competitive swing, for study outside the sim.
    if let Some(path) = args.iter().find_map(|a| a.strip_prefix("csv=")) {
        let mut out = String::from(
            "ad,aa,bat_mph,pitch_mph,depth_in,x_in_ft,h,tilt,spray,la,ev,in_play,whiff,axis_dir\n",
        );
        for s in &sws {
            let fair = matches!(s.out, Outcome::FairPull | Outcome::FairOppo);
            out += &format!(
                "{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
                s.ad,
                s.aa,
                s.bat_mph,
                s.pitch_mph,
                s.y / IN,
                s.x_in / 0.3048,
                s.h,
                s.tilt,
                s.land_dir,
                s.la,
                s.ev,
                fair as u8,
                (s.out == Outcome::Whiff) as u8,
                s.axis_dir
            );
        }
        std::fs::write(path, out).expect("write the swings");
    }
}

/// Where the best-hit fair balls go against the sweet spot's reported direction. Squared-up
/// share as Statcast defines it: exit speed over 1.23 bat speed + 0.2116 release speed. MLB:
/// `analysis/statcast/square_contact_direction.py`.
fn square_contact(sws: &[Sw]) {
    println!(
        "\nBest-hit fair balls (launch −5 to 30°, |AD| ≤ 10°): landing direction − AD and launch angle − attack angle, medians"
    );
    for thr in [0.90, 0.95] {
        let b: Vec<&Sw> = sws
            .iter()
            .filter(|s| {
                matches!(s.out, Outcome::FairPull | Outcome::FairOppo)
                    && (-5.0..30.0).contains(&s.la)
                    && s.ad.abs() <= 10.0
            })
            .filter(|s| s.ev / (1.23 * s.bat_mph + 0.2116 * s.pitch_mph) > thr)
            .collect();
        let (ds, dl): (Vec<f64>, Vec<f64>) =
            b.iter().map(|s| (s.land_dir - s.ad, s.la - s.aa)).unzip();
        println!(
            "  squared up > {thr:.2}: n {:4}  direction {:+5.1}°  launch {:+5.1}°  (launch angle {:.1}°)",
            b.len(),
            pct(&ds, 0.5),
            pct(&dl, 0.5),
            pct(&b.iter().map(|s| s.la).collect::<Vec<_>>(), 0.5)
        );
    }
}

fn share(num: usize, den: usize) -> String {
    if den == 0 { "    —".into() } else { format!("{:5.1}", 100.0 * num as f64 / den as f64) }
}

fn statcast_tables(sws: &[Sw]) {
    let y_mean = mean(&sws.iter().map(|s| s.y).collect::<Vec<_>>());
    let depth_in = |s: &Sw| (s.y - y_mean) / IN;
    let is_contact = |s: &Sw| s.out != Outcome::Whiff;
    let is_foul = |s: &Sw| s.out == Outcome::Foul;
    let n_sw = sws.len();
    println!("\n== Statcast-style measures ({n_sw} competitive swings; MLB from R13) ==");

    square_contact(sws);

    println!("\nF3 by attack direction (pull-positive): share of swings, whiff per swing, foul per contact");
    println!("{:>12} | {:>6} {:>6} | {:>6} {:>6} | {:>6} {:>6}", "AD bin °", "sim", "MLB", "sim", "MLB", "sim", "MLB");
    let bins: [(f64, f64, f64, f64, f64); 9] = [
        (-1e9, -20.0, 13.7, 32.8, 75.8),
        (-20.0, -12.0, 12.3, 17.5, 56.7),
        (-12.0, -6.0, 11.7, 13.4, 49.2),
        (-6.0, 0.0, 12.8, 10.9, 42.7),
        (0.0, 6.0, 12.4, 11.8, 39.4),
        (6.0, 12.0, 11.0, 13.6, 42.4),
        (12.0, 20.0, 11.2, 22.6, 54.0),
        (20.0, 30.0, 8.5, 39.9, 76.7),
        (30.0, 1e9, 6.2, 73.6, 85.9),
    ];
    for (lo, hi, m_sh, m_wh, m_fo) in bins {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.ad >= lo && s.ad < hi).collect();
        let con = b.iter().filter(|s| is_contact(s)).count();
        let label = if lo < -1e8 { format!("< {hi}") } else if hi > 1e8 { format!("> {lo}") } else { format!("{lo} to {hi}") };
        println!(
            "{label:>12} | {} {m_sh:6.1} | {} {m_wh:6.1} | {} {m_fo:6.1}",
            share(b.len(), n_sw),
            share(b.len() - con, b.len()),
            share(b.iter().filter(|s| is_foul(s)).count(), con)
        );
    }
    let near: Vec<&Sw> = sws.iter().filter(|s| s.ad.abs() < 6.0).collect();
    let near_con = near.iter().filter(|s| is_contact(s)).count();
    println!("|AD| < 6°: foul per contact {} (MLB ≈ 40), whiff per swing {} (MLB ≈ 11)", share(near.iter().filter(|s| is_foul(s)).count(), near_con), share(near.len() - near_con, near.len()));

    println!("\nF3 P(foul | contact) by launch angle: all contact, and |AD| < 6°");
    println!("{:>10} | {:>6} {:>6} {:>6} | {:>6} {:>6} {:>6}", "LA bin °", "n", "sim", "MLB", "n", "sim", "MLB");
    let la_bins: [(f64, f64, f64, f64); 9] = [
        (-1e9, -30.0, 57.0, 62.0),
        (-30.0, -10.0, 41.0, 20.0),
        (-10.0, 10.0, 22.0, 5.0),
        (10.0, 25.0, 37.0, 20.0),
        (25.0, 40.0, 47.0, 24.0),
        (40.0, 50.0, 66.0, 46.0),
        (50.0, 60.0, 74.0, 69.0),
        (60.0, 70.0, 78.0, 81.0),
        (70.0, 1e9, 87.0, 88.0),
    ];
    let con: Vec<&Sw> = sws.iter().filter(|s| is_contact(s)).collect();
    for (lo, hi, m_all, m_near) in la_bins {
        let b: Vec<&&Sw> = con.iter().filter(|s| s.la >= lo && s.la < hi).collect();
        let bn: Vec<&&&Sw> = b.iter().filter(|s| s.ad.abs() < 6.0).collect();
        let label = if lo < -1e8 { format!("< {hi}") } else if hi > 1e8 { format!("≥ {lo}") } else { format!("{lo} to {hi}") };
        println!(
            "{label:>10} | {:6} {} {m_all:6.0} | {:6} {} {m_near:6.0}",
            b.len(),
            share(b.iter().filter(|s| is_foul(s)).count(), b.len()),
            bn.len(),
            share(bn.iter().filter(|s| is_foul(s)).count(), bn.len())
        );
    }

    println!("\nF6 by outcome: AD and intercept depth (relative to this batter's mean, + = out front)");
    println!("{:>14} | {:>6} | {:>13} {:>13} | {:>15} {:>15}", "outcome", "n", "AD p50 (MLB)", "AD SD (MLB)", "depth p50 (MLB)", "depth SD (MLB)");
    for (o, name, m_ad, m_adsd, m_d, m_dsd) in [
        (Outcome::FairPull, "fair, pulled", 5.7, 14.0, 3.4, 6.5),
        (Outcome::FairOppo, "fair, opposite", -10.3, 19.0, -5.4, 7.5),
        (Outcome::Foul, "foul", -2.6, 18.0, -2.2, 10.2),
        (Outcome::Whiff, "whiff", 8.0, 26.0, 3.3, 15.6),
    ] {
        let ad: Vec<f64> = sws.iter().filter(|s| s.out == o).map(|s| s.ad).collect();
        let d: Vec<f64> = sws.iter().filter(|s| s.out == o).map(depth_in).collect();
        println!("{name:>14} | {:6} | {:6.1} ({m_ad:5.1}) {:6.1} ({m_adsd:4.0}) | {:7.1} ({m_d:5.1}) {:7.1} ({m_dsd:5.1})", ad.len(), pct(&ad, 0.5), sd(&ad), pct(&d, 0.5), sd(&d));
    }
    let x: Vec<f64> = sws.iter().map(depth_in).collect();
    let y: Vec<f64> = sws.iter().map(|s| s.ad).collect();
    let (b, r) = slope(&x, &y);
    println!("AD against depth: {b:+.2}° per inch out front, corr {r:+.2} (MLB −1.48 per inch deeper = +1.48 out front, corr ≈ 0.87)");
    let aa: Vec<f64> = sws.iter().map(|s| s.aa).collect();
    let (b, r) = slope(&y, &aa);
    println!("AA against AD: {b:+.2}° per degree toward pull, corr {r:+.2} (MLB +0.41, corr 0.71)");

    println!("\nF6 bat kinematics at the intercept (all competitive swings)");
    let q = |name: &str, v: Vec<f64>, mlb: &str| {
        println!("{name:>24}: mean {:6.1}  p10 {:6.1}  p50 {:6.1}  p90 {:6.1}   MLB {mlb}", mean(&v), pct(&v, 0.1), pct(&v, 0.5), pct(&v, 0.9));
    };
    q("bat speed mph", sws.iter().map(|s| s.bat_mph).collect(), "mean 69.9, p10 62.3, p50 71.2, p90 77.5");
    q("attack angle °", aa.clone(), "mean 9.0, p10 −5, p90 23");
    q("attack direction °", y.clone(), "p10 −25, p50 ≈ 0, p90 23");
    q("swing path tilt °", sws.iter().map(|s| s.tilt).collect(), "mean 32, p10 23, p90 41");
    q("swing length ft", sws.iter().map(|s| s.length_ft).collect(), "mean 7.2, p10 6.0, p90 8.4");
    q("vertical bat angle °", sws.iter().map(|s| s.vba).collect(), "−25 to −35 (Blast, vendor)");
    println!("By pitch height (normalized; thirds of the zone): vertical bat angle p50 / swing path tilt p50 / foul per contact");
    for (lo, hi, name, m_tilt, m_foul) in [
        (-1e9, 0.0, "below zone", "", "52.2"),
        (0.0, 1.0 / 3.0, "bottom third", "37", "46.7"),
        (1.0 / 3.0, 2.0 / 3.0, "middle third", "32", "47.3"),
        (2.0 / 3.0, 1.0, "top third", "25", "57.8"),
        (1.0, 1e9, "above zone", "", "69.1"),
    ] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.h >= lo && s.h < hi).collect();
        let vba: Vec<f64> = b.iter().map(|s| s.vba).collect();
        let tilt: Vec<f64> = b.iter().map(|s| s.tilt).collect();
        let con = b.iter().filter(|s| is_contact(s)).count();
        println!(
            "{name:>14}: n {:5}  VBA {:6.1}  tilt {:5.1} (MLB {m_tilt:>2})  foul {} (MLB {m_foul})",
            b.len(),
            pct(&vba, 0.5),
            pct(&tilt, 0.5),
            share(b.iter().filter(|s| is_foul(s)).count(), con)
        );
    }

    // By horizontal location, in the Statcast sample's bins (ft from the plate's center line,
    // + = inside): MLB means from the 2025 Savant sample (docs/calibration/2026-11-14-swing-model.md).
    println!("By horizontal location (competitive swings; fair-ball spray pull-positive by first landing): sim (MLB)");
    let mean = |v: &[f64]| if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 };
    for (lo, hi, name, m_bat, m_ad, m_tilt, m_len, m_spray) in [
        (-1e9, -0.55, "outside", "70.1", "-1.6", "29.7", "7.45", "-1.3"),
        (-0.55, -0.18, "mid-away", "71.4", "-1.4", "31.2", "7.31", "4.5"),
        (-0.18, 0.18, "middle", "72.1", "0.6", "32.3", "7.23", "6.9"),
        (0.18, 0.55, "mid-in", "72.0", "3.6", "33.8", "7.19", "8.4"),
        (0.55, 1e9, "inside", "71.4", "6.5", "35.1", "7.13", "14.3"),
    ] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.x_in / 0.3048 >= lo && s.x_in / 0.3048 < hi).collect();
        let f = |g: &dyn Fn(&Sw) -> f64| mean(&b.iter().map(|s| g(s)).filter(|v| v.is_finite()).collect::<Vec<_>>());
        let spray: Vec<f64> = b.iter().filter(|s| matches!(s.out, Outcome::FairPull | Outcome::FairOppo)).map(|s| s.land_dir).collect();
        println!(
            "{name:>9}: n {:5}  bat {:5.1} ({m_bat})  AD {:+5.1} ({m_ad})  tilt {:4.1} ({m_tilt})  length {:4.2} ({m_len})  fair spray {:+5.1} ({m_spray}, n {})  timing err {:+5.1} ms",
            b.len(), f(&|s| s.bat_mph), f(&|s| s.ad), f(&|s| s.tilt), f(&|s| s.length_ft), mean(&spray), spray.len(), f(&|s| s.t_err_ms)
        );
        // Spray against the sweet spot's path, all fair contact and contact within ±5 ms of on
        // time (recalibration report §2.4: does the batters' timing flatten the location trend?).
        let fair: Vec<&&Sw> = b.iter().filter(|s| matches!(s.out, Outcome::FairPull | Outcome::FairOppo)).collect();
        let on: Vec<&&Sw> = fair.iter().copied().filter(|s| s.t_err_ms.abs() <= 5.0).collect();
        let m = |v: &[&&Sw], g: &dyn Fn(&Sw) -> f64| mean(&v.iter().map(|s| g(s)).collect::<Vec<_>>());
        println!(
            "{:>9}  fair: spray − AD {:+5.1} | on time (±5 ms, n {:4}): spray {:+5.1}, AD {:+5.1}, spray − AD {:+5.1}",
            "", m(&fair, &|s| s.land_dir - s.ad), on.len(), m(&on, &|s| s.land_dir), m(&on, &|s| s.ad), m(&on, &|s| s.land_dir - s.ad)
        );
    }
    // Fair spray by batted-ball type, pull-positive (MLB: 2025 Savant sample, `savant_spray.py`,
    // by Statcast's bb_type; here by launch angle).
    println!("Fair spray by launch angle, pull-positive: sim (MLB by type)");
    for (lo, hi, name, m) in [(-90.0, 10.0, "GB <10°", "+15.3"), (10.0, 25.0, "LD 10–25°", "+6.6"), (25.0, 50.0, "FB 25–50°", "-2.8"), (50.0, 90.0, "PU 50°+", "-21.7")] {
        let b: Vec<&Sw> = sws.iter().filter(|s| matches!(s.out, Outcome::FairPull | Outcome::FairOppo) && s.la >= lo && s.la < hi).collect();
        let on: Vec<&&Sw> = b.iter().filter(|s| s.t_err_ms.abs() <= 5.0).collect();
        println!(
            "  {name:>9}: n {:5}  spray {:+5.1} ({m})  spray − AD {:+5.1} | on time n {:4} spray {:+5.1} spray − AD {:+5.1}",
            b.len(),
            mean(&b.iter().map(|s| s.land_dir).collect::<Vec<_>>()),
            mean(&b.iter().map(|s| s.land_dir - s.ad).collect::<Vec<_>>()),
            on.len(),
            mean(&on.iter().map(|s| s.land_dir).collect::<Vec<_>>()),
            mean(&on.iter().map(|s| s.land_dir - s.ad).collect::<Vec<_>>())
        );
    }
    let fair: Vec<&Sw> = sws.iter().filter(|s| matches!(s.out, Outcome::FairPull | Outcome::FairOppo)).collect();
    println!("  all fair: n {}  spray {:+5.1} (MLB +6.1 to +8.1 by pair)  spray − AD {:+5.1} (MLB +7.2 R/R, +8.9 all)", fair.len(), mean(&fair.iter().map(|s| s.land_dir).collect::<Vec<_>>()), mean(&fair.iter().map(|s| s.land_dir - s.ad).collect::<Vec<_>>()));
    // Sonnet's launch-angle bands (docs/calibration/2026-11-14-collision-targets.md §2, right-handed
    // batters, twelve 2025 dates): spray and spray − AD, pull-positive; MLB in brackets. Here also the
    // launch direction against AD and the in-flight curve (landing − launch), which MLB does not give.
    println!("Fair spray by Sonnet's launch bands (R/R; MLB right-handed batters in brackets): n | spray (MLB) | spray − AD (MLB) | launch dir − AD | curve (land − launch)");
    for (lo, hi, m_sp, m_sad) in [(-90.0, 0.0, "+13.3", "+17.3"), (0.0, 10.0, "+9.2", "+11.3"), (10.0, 25.0, "+5.3", "+5.1"), (25.0, 35.0, "-0.5", "-1.4"), (35.0, 50.0, "-4.7", "-7.7"), (50.0, 90.0, "-18.8", "-17.0")] {
        let b: Vec<&&Sw> = fair.iter().filter(|s| s.la >= lo && s.la < hi).collect();
        let m = |g: &dyn Fn(&Sw) -> f64| mean(&b.iter().map(|s| g(s)).collect::<Vec<_>>());
        println!(
            "  [{lo:+3.0}, {hi:+3.0}): n {:5} | {:+6.1} ({m_sp}) | {:+6.1} ({m_sad}) | {:+6.1} | {:+6.1}",
            b.len(),
            m(&|s| s.land_dir),
            m(&|s| s.land_dir - s.ad),
            m(&|s| s.launch_dir - s.ad),
            m(&|s| s.land_dir - s.launch_dir)
        );
        let d: Vec<f64> = b.iter().map(|s| s.land_dir - s.ad).collect();
        let md = mean(&d);
        println!("      spray − AD SD {:.1} (MLB right-handed SD 27.2 / 22.1 / 21.7 / 16.5 / 21.9 / 22.8 by band, collision-targets §2)", (d.iter().map(|x| (x - md) * (x - md)).sum::<f64>() / d.len().max(1) as f64).sqrt());
    }
    let band: Vec<&&Sw> = fair.iter().filter(|s| s.la >= 0.0 && s.la < 50.0).collect();
    let fit = |g: &dyn Fn(&Sw) -> f64| {
        let n = band.len() as f64;
        let mx = band.iter().map(|s| s.la).sum::<f64>() / n;
        let my = band.iter().map(|s| g(s)).sum::<f64>() / n;
        let b = band.iter().map(|s| (s.la - mx) * (g(s) - my)).sum::<f64>() / band.iter().map(|s| (s.la - mx).powi(2)).sum::<f64>();
        (b, my + b * (5.0 - mx), my + b * (17.5 - mx))
    };
    let (b1, a1, c1) = fit(&|s| s.land_dir);
    let (b2, a2, c2) = fit(&|s| s.land_dir - s.ad);
    let (b3, a3, c3) = fit(&|s| s.launch_dir - s.ad);
    let (b4, a4, c4) = fit(&|s| s.land_dir - s.launch_dir);
    println!("  fits over launch 0–50° (slope per °; value at 5° / 17.5°): spray {b1:+.3} ({a1:+.1} / {c1:+.1}; MLB R −0.386); spray − AD {b2:+.3} ({a2:+.1} / {c2:+.1}); launch dir − AD {b3:+.3} ({a3:+.1} / {c3:+.1}); curve {b4:+.3} ({a4:+.1} / {c4:+.1})");
    // Bat speed by intercept depth relative to the mean (Statcast's depth bins, inches).
    let ym = mean(&sws.iter().map(|s| s.y).collect::<Vec<_>>());
    println!("Bat speed by intercept depth relative to the mean (in, + = out front): sim (MLB)");
    for (lo, hi, m_bat) in [(-99.0, -12.0, "68.3"), (-12.0, -6.0, "70.6"), (-6.0, -2.0, "71.8"), (-2.0, 2.0, "72.9"), (2.0, 6.0, "73.1"), (6.0, 12.0, "73.4"), (12.0, 99.0, "72.6")] {
        let b: Vec<f64> = sws.iter().filter(|s| { let d = (s.y - ym) / 0.0254; d >= lo && d < hi }).map(|s| s.bat_mph).collect();
        println!("  [{lo:+4.0}, {hi:+4.0}): n {:5}  bat {:5.1} ({m_bat})", b.len(), mean(&b));
    }

    println!("\nHow whiffs miss, by attack direction (share of whiffs in the bin), against the bat's axis extended past the tip");
    println!(
        "{:>12} | {:>6} | {:>8} {:>8} {:>8} {:>8} {:>8} | {:>10} {:>10}",
        "AD bin °", "whiffs", "swung un", "swung ov", "longer b", "in knob", "window", "clear p50", "past tip p50"
    );
    for (lo, hi) in [(-1e9, -12.0), (-12.0, 12.0), (12.0, 30.0), (30.0, 1e9)] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.out == Outcome::Whiff && s.ad >= lo && s.ad < hi).collect();
        let k = |m: u8| share(b.iter().filter(|s| s.miss == m).count(), b.len());
        let label = if lo < -1e8 { format!("< {hi}") } else if hi > 1e8 { format!("> {lo}") } else { format!("{lo} to {hi}") };
        let inner: Vec<&&Sw> = b.iter().filter(|s| s.miss != 3).collect();
        let clear: Vec<f64> = inner.iter().map(|s| s.clear_cm).collect();
        let past: Vec<f64> = inner.iter().map(|s| s.past_tip_cm).collect();
        println!(
            "{label:>12} | {:6} | {:>8} {:>8} {:>8} {:>8} {:>8} | {:8.1}cm {:10.1}cm",
            b.len(),
            k(4),
            k(5),
            k(1),
            k(2),
            k(3),
            pct(&clear, 0.5),
            pct(&past, 0.5)
        );
    }
    let dts: Vec<f64> = sws.iter().filter(|s| is_contact(s)).map(|s| s.dt_ms).collect();
    println!("contact time minus nominal, ms: p1 {:.1}  p5 {:.1}  p50 {:.1}  p95 {:.1}  p99 {:.1} (search window ±{:.0})", pct(&dts, 0.01), pct(&dts, 0.05), pct(&dts, 0.5), pct(&dts, 0.95), pct(&dts, 0.99), 1000.0 * bb_physics::contact::WINDOW_S);

    miss_sources(sws);

    println!("\nF4 early / late fouls (attack direction)");
    let fouls: Vec<&Sw> = sws.iter().filter(|s| is_foul(s)).collect();
    let early: Vec<f64> = fouls.iter().filter(|s| s.ad > 10.0).map(|s| s.la).collect();
    let late: Vec<f64> = fouls.iter().filter(|s| s.ad < -10.0).map(|s| s.la).collect();
    println!(
        "fouls with pull-side AD {} % (MLB 45), opposite {} % (MLB 55)",
        share(fouls.iter().filter(|s| s.ad > 0.0).count(), fouls.len()),
        share(fouls.iter().filter(|s| s.ad <= 0.0).count(), fouls.len())
    );
    let below = |v: &[f64]| share(v.iter().filter(|l| **l < -10.0).count(), v.len());
    println!("early fouls (AD > +10): n {}, LA p50 {:.0}° (MLB 0), below −10° {} % (MLB 42)", early.len(), pct(&early, 0.5), below(&early));
    println!("late fouls (AD < −10): n {}, LA p50 {:.0}° (MLB 33), below −10° {} % (MLB 6)", late.len(), pct(&late, 0.5), below(&late));

    println!("\nF2 foul quality");
    let fev: Vec<f64> = fouls.iter().map(|s| s.ev).collect();
    let fla: Vec<f64> = fouls.iter().map(|s| s.la).collect();
    println!("foul EV p25 / p50 / p75: {:.0} / {:.0} / {:.0} mph (MLB 70 / 77 / 84)", pct(&fev, 0.25), pct(&fev, 0.5), pct(&fev, 0.75));
    // The measure of ball–bat friction (physics-spec §8.2.2).
    let high: Vec<f64> = fouls
        .iter()
        .filter(|s| s.la >= 50.0)
        .map(|s| s.ev)
        .collect();
    let q = |p| pct(&high, p);
    println!(
        "  launched at 50° and more, p10 / p25 / p50 / p75 / p90: {:.0} / {:.0} / {:.0} / {:.0} / {:.0} mph (MLB 65 / 71 / 76 / 82 / 86)",
        q(0.1),
        q(0.25),
        q(0.5),
        q(0.75),
        q(0.9)
    );
    println!(
        "foul LA p5 / p25 / p50 / p75 / p95: {:.0} / {:.0} / {:.0} / {:.0} / {:.0}° (MLB −43 / 1 / 30 / 50 / 71)",
        pct(&fla, 0.05),
        pct(&fla, 0.25),
        pct(&fla, 0.5),
        pct(&fla, 0.75),
        pct(&fla, 0.95)
    );
    let fair: Vec<f64> = sws
        .iter()
        .filter(|s| matches!(s.out, Outcome::FairPull | Outcome::FairOppo))
        .map(|s| s.la)
        .collect();
    println!(
        "{:>12} | {:>12} | {:>12}",
        "LA band °", "fouls (MLB)", "fair (MLB)"
    );
    for (lo, hi, m_f, m_fair) in [
        (-1e9, -10.0, 21.6, 21.1),
        (-10.0, 10.0, 7.8, 25.6),
        (10.0, 25.0, 14.2, 22.1),
        (25.0, 50.0, 30.4, 24.0),
        (50.0, 1e9, 26.0, 7.2),
    ] {
        let label = if lo < -1e8 {
            format!("< {hi}")
        } else if hi > 1e8 {
            format!("> {lo}")
        } else {
            format!("{lo} to {hi}")
        };
        let inb = |v: &[f64]| share(v.iter().filter(|l| **l >= lo && **l < hi).count(), v.len());
        println!("{label:>12} | {} ({m_f:4.1}) | {} ({m_fair:4.1})", inb(&fla), inb(&fair));
    }

    println!("\nF1 foul share of contact by pitch type");
    for (ty, mlb) in [(PitchType::FourSeam, "57.2"), (PitchType::Slider, "46–48"), (PitchType::Changeup, "46–48"), (PitchType::Curveball, "46–48")] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.ty == ty && is_contact(s)).collect();
        println!("{:>4}: n {:5}  foul {} (MLB {mlb})", ty.code(), b.len(), share(b.iter().filter(|s| is_foul(s)).count(), b.len()));
    }

    println!("\nF5 foul landing direction (pull-positive, from straightaway; R13 has no MLB split by side)");
    let dirs: Vec<f64> = fouls.iter().map(|s| s.land_dir).collect();
    for (lo, hi) in [(45.0, 60.0), (60.0, 90.0), (90.0, 181.0)] {
        let pull = dirs.iter().filter(|d| **d >= lo && **d < hi).count();
        let oppo = dirs.iter().filter(|d| -**d >= lo && -**d < hi).count();
        println!("|dir| {lo:3.0}–{hi:3.0}°: pull side {} %, opposite {} %", share(pull, dirs.len()), share(oppo, dirs.len()));
    }
}

/// Where whiffs' height misses come from (Fable's decomposition), and the joint distribution
/// of the swings' timing and height errors with the outcome in each cell.
fn miss_sources(sws: &[Sw]) {
    // An accounting of each whiff's height miss, not a causal split: the three heights are
    // measured at different depths and times (the aim at its own depth; nominal at the sweet
    // spot's depth at its contact time; the intercept against the axis extended past the tip
    // at closest approach). "Rest" holds execution offset and reach noise and the ball's drop
    // between the aim's depth and the sweet spot's; "path" holds the sweet spot's movement,
    // the change of station along the bat and the ball's movement after nominal.
    println!("\nWhiffs: the bat's height above the ball (cm, + = over), by attack direction. Accounting terms, means (RMS of the last two)");
    println!("{:>12} | {:>6} | {:>9} = {:>8} + {:>9} | nominal = {:>6} + {:>7} + {:>6} | {:>8} {:>8} | {:>10}", "AD bin °", "whiffs", "intercept", "nominal", "path", "aim", "offset", "rest", "RMS path", "RMS rest", "commit read");
    let row = |label: &str, b: &[&Sw]| {
        let vals = |g: &dyn Fn(&Sw) -> f64| b.iter().map(|s| g(s)).filter(|v| v.is_finite()).collect::<Vec<_>>();
        let f = |g: &dyn Fn(&Sw) -> f64| mean(&vals(g));
        let rms = |v: Vec<f64>| m::sqrt(mean(&v.iter().map(|x| x * x).collect::<Vec<_>>()));
        let (int, nom, aim, off) = (f(&|s| s.h_int_cm), f(&|s| s.h_nom_cm), f(&|s| s.h_aim_cm), f(&|s| s.h_off_cm));
        let path = rms(vals(&|s| s.h_int_cm - s.h_nom_cm));
        let rest = rms(vals(&|s| s.h_nom_cm - s.h_aim_cm - s.h_off_cm));
        println!(
            "{label:>12} | {:6} | {int:9.1} = {nom:8.1} + {:9.1} | nominal = {aim:6.1} + {off:7.1} + {:6.1} | {path:8.1} {rest:8.1} | {:>8} ok",
            b.len(),
            int - nom,
            nom - aim - off,
            share(b.iter().filter(|s| s.read_ok).count(), b.len())
        );
    };
    for (lo, hi) in [(-1e9, -12.0), (-12.0, 12.0), (12.0, 30.0), (30.0, 1e9)] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.out == Outcome::Whiff && s.miss != 3 && s.ad >= lo && s.ad < hi).collect();
        let label = if lo < -1e8 { format!("< {hi}") } else if hi > 1e8 { format!("> {lo}") } else { format!("{lo} to {hi}") };
        row(&label, &b);
    }
    println!("AD 12–30° whiffs by pitch type:");
    for ty in [PitchType::FourSeam, PitchType::Slider, PitchType::Changeup, PitchType::Curveball] {
        let b: Vec<&Sw> = sws.iter().filter(|s| s.out == Outcome::Whiff && s.miss != 3 && s.ad >= 12.0 && s.ad < 30.0 && s.ty == ty).collect();
        row(ty.code(), &b);
    }
    let nomd: Vec<&Sw> = sws.iter().filter(|s| s.h_nom_cm.is_finite()).collect();
    if nomd.len() < sws.len() {
        println!("({} competitive swings have no nominal error: the pitch came down before the sweet spot's depth)", sws.len() - nomd.len());
    }
    let te: Vec<f64> = nomd.iter().map(|s| s.t_err_ms).collect();
    let he: Vec<f64> = nomd.iter().map(|s| s.h_nom_cm).collect();
    let n = nomd.len();
    let grp = |f: &dyn Fn(&Sw) -> bool| {
        let b: Vec<&&Sw> = nomd.iter().filter(|s| f(s)).collect();
        let con = b.iter().filter(|s| s.out != Outcome::Whiff).count();
        format!(
            "{} % of swings, whiff {} %, foul {} % of contact, commit read right {} %",
            share(b.len(), n),
            share(b.len() - con, b.len()),
            share(b.iter().filter(|s| s.out == Outcome::Foul).count(), con),
            share(b.iter().filter(|s| s.read_ok).count(), b.len())
        )
    };
    let sat = |f: &dyn Fn(&Sw) -> bool| {
        let b: Vec<&&Sw> = nomd.iter().filter(|s| f(s) && s.gap_z_cm.is_finite() && s.est_z_cm.is_finite()).collect();
        let gz: Vec<f64> = b.iter().map(|s| s.gap_z_cm).collect();
        let gt: Vec<f64> = b.iter().map(|s| s.gap_t_ms).collect();
        let ez: Vec<f64> = b.iter().map(|s| s.est_z_cm).collect();
        let az: Vec<f64> = b.iter().map(|s| s.h_aim_cm).collect();
        format!(
            "n {:4} | aim error z {:+6.1} | estimate error {:+6.1}, known gap {:+6.1} cm (|gap| > 2 cm: {} %) | known timing gap {:+5.1} ms (|gap| > 3 ms: {} %)",
            b.len(),
            mean(&az),
            mean(&ez),
            mean(&gz),
            share(gz.iter().filter(|g| g.abs() > 2.0).count(), b.len()),
            mean(&gt),
            share(gt.iter().filter(|g| g.abs() > 3.0).count(), b.len())
        )
    };
    println!("Saturation of the mid-swing correction, at its last tick (means; aim error ≈ estimate error − known gap, exactly when aim and estimate share a depth):");
    println!("  early and over by > 6 cm:   {}", sat(&|s| s.t_err_ms < 0.0 && s.h_nom_cm > 6.0));
    println!("  close (±15 ms, ±4 cm):      {}", sat(&|s| s.t_err_ms.abs() <= 15.0 && s.h_nom_cm.abs() <= 4.0));
    println!("  bat under by > 4 cm:        {}", sat(&|s| !(s.t_err_ms < 0.0 && s.h_nom_cm > 6.0) && !(s.t_err_ms.abs() <= 15.0 && s.h_nom_cm.abs() <= 4.0) && s.h_nom_cm < -4.0));
    println!("  AD 12–30° whiffs:           {}", sat(&|s| s.out == Outcome::Whiff && s.ad >= 12.0 && s.ad < 30.0));
    println!("Swing populations by nominal error:");
    println!("  early and over by > 6 cm:            {}", grp(&|s| s.t_err_ms < 0.0 && s.h_nom_cm > 6.0));
    println!("  close (±15 ms, ±4 cm):               {}", grp(&|s| s.t_err_ms.abs() <= 15.0 && s.h_nom_cm.abs() <= 4.0));
    println!("  the rest, bat under by > 4 cm:       {}", grp(&|s| !(s.t_err_ms < 0.0 && s.h_nom_cm > 6.0) && !(s.t_err_ms.abs() <= 15.0 && s.h_nom_cm.abs() <= 4.0) && s.h_nom_cm < -4.0));
    println!("  the rest, otherwise:                 {}", grp(&|s| !(s.t_err_ms < 0.0 && s.h_nom_cm > 6.0) && !(s.t_err_ms.abs() <= 15.0 && s.h_nom_cm.abs() <= 4.0) && s.h_nom_cm >= -4.0));
    println!("All competitive swings: timing error p5/p25/p50/p75/p95 {:.0} / {:.0} / {:.0} / {:.0} / {:.0} ms; height error {:.1} / {:.1} / {:.1} / {:.1} / {:.1} cm", pct(&te, 0.05), pct(&te, 0.25), pct(&te, 0.5), pct(&te, 0.75), pct(&te, 0.95), pct(&he, 0.05), pct(&he, 0.25), pct(&he, 0.5), pct(&he, 0.75), pct(&he, 0.95));
    let (r, _) = slope(&te, &he);
    let (_, corr) = slope(&te, &he);
    println!("height error against timing error: {r:+.3} cm per ms, corr {corr:+.2} (fooled early = aimed high shows as a negative slope)");

    println!("\nJoint timing × height error of competitive swings: share of swings % / whiff % / foul % of contact (cells under 20 swings: share only)");
    let tb = [-1e9, -25.0, -15.0, -5.0, 5.0, 15.0, 25.0, 1e9];
    let hb = [1e9, 6.0, 4.0, 2.0, 0.0, -2.0, -4.0, -6.0, -1e9];
    print!("{:>12}", "height \\ ms");
    for j in 0..7 {
        let l = if j == 0 { "< -25".to_string() } else if j == 6 { "> 25".to_string() } else { format!("{}..{}", tb[j], tb[j + 1]) };
        print!(" | {l:>14}");
    }
    println!();
    for i in 0..8 {
        let (hi, lo) = (hb[i], hb[i + 1]);
        let l = if i == 0 { "> 6 cm".to_string() } else if i == 7 { "< -6 cm".to_string() } else { format!("{lo}..{hi} cm") };
        print!("{l:>12}");
        for j in 0..7 {
            let c: Vec<&&Sw> = nomd.iter().filter(|s| s.h_nom_cm >= lo && s.h_nom_cm < hi && s.t_err_ms >= tb[j] && s.t_err_ms < tb[j + 1]).collect();
            let con = c.iter().filter(|s| s.out != Outcome::Whiff).count();
            let sh = 100.0 * c.len() as f64 / n.max(1) as f64;
            if c.len() < 20 {
                print!(" | {sh:5.1}          ");
            } else {
                print!(" | {sh:4.1}/{:3.0}/{:3.0}  ", 100.0 * (c.len() - con) as f64 / c.len() as f64, 100.0 * c.iter().filter(|s| s.out == Outcome::Foul).count() as f64 / con.max(1) as f64);
            }
        }
        println!();
    }
}
