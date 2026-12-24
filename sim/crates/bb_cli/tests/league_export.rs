use std::path::Path;
use std::process::{Command, Output};

fn league(dir: &Path, args: &[&str]) -> Output {
    let sim = Command::new(env!("CARGO_BIN_EXE_sim-cli"))
        .current_dir(dir)
        .arg("league")
        .args(args)
        .output();
    sim.unwrap()
}

/// What a command that must succeed prints.
fn said(dir: &Path, args: &[&str]) -> String {
    let out = league(dir, args);
    let error = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {error}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn a_league_is_exported_and_goes_back_to_a_point() {
    let dir = std::env::temp_dir().join(format!("bb-cli-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let points = dir.join("backups/league");
    std::fs::create_dir_all(&points).unwrap();
    let fixture = include_bytes!("../../bb_league/tests/fixtures/league-v1.bbl.zst");
    let bytes = zstd::decode_all(&fixture[..]).unwrap();
    std::fs::write(dir.join("league.bbl"), &bytes).unwrap();
    let refused = |args: &[&str]| {
        let out = league(&dir, args);
        assert!(!out.status.success() && out.stdout.is_empty(), "{args:?}");
    };

    fn with<'a>(command: &'a str, more: &[&'a str]) -> Vec<&'a str> {
        [&[command, "--file", "league.bbl"], more].concat()
    }
    let games = said(&dir, &with("export", &["--table", "games"]));
    let made = said(
        &dir,
        &with("export", &["--table", "games", "--out", "games.csv"]),
    );
    assert!(made.contains(&format!("{} rows", games.lines().count() - 1)));
    assert_eq!(
        std::fs::read_to_string(dir.join("games.csv")).unwrap(),
        games
    );
    // A file that is there is never written over.
    refused(&with(
        "export",
        &["--table", "players", "--out", "games.csv"],
    ));
    refused(&with("export", &["--table", "games", "--season", "2"]));
    for table in ["batting", "pitching", "transactions", "players"] {
        let text = said(&dir, &with("export", &["--table", table, "--season", "1"]));
        assert!(text.starts_with("season,"), "{table}");
    }

    // The log of the first game of the table is a whole one.
    let id = games.lines().nth(1).unwrap().split(',').nth(1).unwrap();
    let log = |id| with("export-log", &["--game-id", id]);
    said(&dir, &log(id));
    let bytes_out = std::fs::read(dir.join(format!("game-{id}.bbev"))).unwrap();
    bb_stats::box_score(&bytes_out).unwrap();
    refused(&log("1"));

    assert!(said(&dir, &with("restore", &[])).starts_with("no restore points"));
    std::fs::write(points.join("season-1-start.bbl"), &bytes).unwrap();
    assert!(said(&dir, &with("restore", &[])).starts_with("season-1-start "));
    let back = with(
        "restore",
        &["--point", "season-1-start", "--to", "back.bbl"],
    );
    assert!(said(&dir, &back).starts_with("made back.bbl: season 1"));
    refused(&back);
    refused(&with(
        "restore",
        &["--point", "season-1-end", "--to", "other.bbl"],
    ));
    assert!(!dir.join("other.bbl").exists());
    assert!(said(&dir, &["verify", "--file", "back.bbl"]).contains("the save is good"));
    // Nothing here changed the league.
    assert!(std::fs::read(dir.join("league.bbl")).unwrap() == bytes);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_restore_point_that_fails_is_told() {
    let dir = std::env::temp_dir().join(format!("bb-cli-point-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let made = ["new", "--file", "l.bbl", "--teams", "2", "--games", "1"];
    said(&dir, &made);
    // Something stands where the folder must be.
    std::fs::write(dir.join("backups"), "in the way").unwrap();
    let day = said(&dir, &["advance", "--file", "l.bbl", "--days", "1"]);
    assert_eq!(day.matches("no restore point: ").count(), 1, "{day}");
    assert!(day.contains("to season 1 day 1"), "{day}");
    std::fs::remove_dir_all(dir).unwrap();
}
