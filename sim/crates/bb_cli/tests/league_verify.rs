use std::process::Command;

#[test]
fn verify_reports_v1_checksum_damage_without_repairing_or_migrating() {
    let dir = std::env::temp_dir().join(format!("bb-cli-verify-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("league.bbl");
    let fixture = include_bytes!("../../bb_league/tests/fixtures/league-v1.bbl.zst");
    std::fs::write(&file, zstd::decode_all(&fixture[..]).unwrap()).unwrap();

    let verify = |expected: &str| {
        let before = std::fs::read(&file).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_sim-cli")).args(["league", "verify", "--file"]).arg(&file).output().unwrap();
        let report = String::from_utf8(output.stdout).unwrap();
        assert!(report.contains(expected) && !report.contains("the save is good"), "{report}");
        assert!(!file.with_extension("pre-v2.bbl").exists());
        assert!(std::fs::read(&file).unwrap() == before, "verify changed the save");
    };
    verify("needs migration");
    let db = rusqlite::Connection::open(&file).unwrap();
    assert_eq!(db.execute("UPDATE cache_stat_sum SET sum = zeroblob(32) WHERE level = 0", []).unwrap(), 1);
    drop(db);
    verify("checksum");
    std::fs::remove_dir_all(dir).unwrap();
}
