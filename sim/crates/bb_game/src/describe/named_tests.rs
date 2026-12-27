//! The captions with the scorer's credits: every man by name (issue #275).
use super::*;

fn ended(result: PaResult) -> Event {
    Event::PlateAppearanceEnded {
        batter: COLE,
        result,
    }
}

fn man(position: u8, slot: u8, given: &'static str, family: &'static str) -> crate::roster::Player {
    let mut p = Rosters::generate(1).teams[0].players[0].clone();
    (p.position, p.batting_order, p.given, p.family) = (position, slot, given, family);
    p
}

/// The visitors bat: Adams on second, Baker on first, Cole at the plate. At home Diaz is at
/// short, Ellis at second, Ford at first and Grant in left.
fn named() -> Rosters {
    let mut rosters = Rosters::generate(1);
    for team in &mut rosters.teams {
        for p in team
            .players
            .iter_mut()
            .chain(&mut team.dh)
            .chain(&mut team.extra)
        {
            p.family = "Other";
        }
    }
    for (side, position, player) in [
        (0, 4, man(4, 1, "Al", "Adams")),
        (0, 5, man(5, 2, "Bo", "Baker")),
        (0, 6, man(6, 3, "Cy", "Cole")),
        (1, 6, man(6, 1, "Dan", "Diaz")),
        (1, 4, man(4, 2, "Ed", "Ellis")),
        (1, 3, man(3, 3, "Flo", "Ford")),
        (1, 7, man(7, 4, "Gus", "Grant")),
    ] {
        let team = &mut rosters.teams[side];
        for p in team
            .players
            .iter_mut()
            .filter(|p| p.batting_order == player.batting_order)
        {
            p.batting_order = 90;
        }
        team.players[position - 1] = player;
    }
    rosters
}
const ADAMS: AgentId = 1;
const BAKER: AgentId = 2;
const COLE: AgentId = 3;
const ELLIS: AgentId = 0x184;
const DIAZ: AgentId = 0x186;
const FORD: AgentId = 0x183;
const GRANT: AgentId = 0x187;

fn told(
    outcome: bb_stats::scorer::Outcome,
    base: Option<u8>,
    events: &[Event],
    credits: &PlayCredits,
) -> String {
    let ruling = bb_stats::scorer::PlayRuling {
        batter: COLE,
        outcome,
        choice_base: base,
        sacrifice_fly: false,
        sacrifice_bunt: false,
        rbi: 0,
        ground_double_play: false,
    };
    let mut events = events.to_vec();
    events.push(ended(PaResult::BattedBall));
    let facts = [
        Input::GloveSecured {
            t: 1.0,
            fielder: DIAZ,
            x: 0.0,
            y: 30.0,
        },
        Input::BaseTouched {
            t: 4.2,
            agent: COLE,
            base: 1,
            holding_ball: false,
        },
    ];
    describe_credited(
        Call::InPlay,
        Some(5.0),
        &events,
        &facts,
        Some(&named()),
        Some(ruling),
        Some(credits),
    )
}
fn went(runner: AgentId, from: u8, to: u8) -> Event {
    Event::RunnerAdvanced {
        runner,
        from,
        to,
        cause: bb_rules::AdvanceCause::OnPlay,
    }
}
fn credit(runner: AgentId, assists: &[AgentId], putout: AgentId) -> crate::scorekeeping::OutCredit {
    crate::scorekeeping::OutCredit {
        runner,
        t: 2.0,
        putout,
        assists: assists.to_vec(),
    }
}
fn error(
    fielder: AgentId,
    kind: bb_schema::ev::ErrorKind,
    lost_out: Option<(AgentId, u8)>,
    advanced: &[(AgentId, u8, u8)],
) -> bb_stats::errors::FieldingError {
    bb_stats::errors::FieldingError {
        fielder,
        kind,
        t: 1.5,
        lost_out,
        advanced: advanced.to_vec(),
    }
}

#[test]
fn a_choice_names_the_runner_and_the_men_who_got_him() {
    use bb_stats::scorer::Outcome::FieldersChoice;
    let force = Event::RunnerOut {
        runner: BAKER,
        base: 2,
        kind: OutKind::Force,
    };
    let by_two = PlayCredits {
        outs: vec![credit(BAKER, &[DIAZ], ELLIS)],
        ..Default::default()
    };
    assert_eq!(
        told(
            FieldersChoice,
            None,
            &[force.clone(), went(COLE, 0, 1)],
            &by_two
        ),
        "Cole: Force out at second on a ball hit to short, Baker out, Diaz to Ellis, batter safe at first"
    );
    let alone = PlayCredits {
        outs: vec![credit(BAKER, &[], DIAZ)],
        ..Default::default()
    };
    assert_eq!(
        told(FieldersChoice, None, &[force, went(COLE, 0, 1)], &alone),
        "Cole: Force out at second on a ball hit to short, Baker out, Diaz unassisted, batter safe at first"
    );
    let tag = Event::RunnerOut {
        runner: ADAMS,
        base: 3,
        kind: OutKind::Tag,
    };
    // A rundown: the man who made the tag had thrown the ball before.
    let rundown = PlayCredits {
        outs: vec![credit(ADAMS, &[DIAZ, ELLIS], DIAZ)],
        ..Default::default()
    };
    assert_eq!(
        told(FieldersChoice, None, &[tag, went(COLE, 0, 1)], &rundown),
        "Cole: Ball hit to short, Adams tagged out at third, Ellis to Diaz (fielder's choice)"
    );
    let missed = PlayCredits {
        attempt: Some((1.8, DIAZ, BAKER, 2)),
        ..Default::default()
    };
    assert_eq!(
        told(
            FieldersChoice,
            Some(2),
            &[went(COLE, 0, 1), went(BAKER, 1, 2)],
            &missed
        ),
        "Cole: Ball hit to short, Diaz tries for Baker at second, everyone safe (fielder's choice)"
    );
}

#[test]
fn passing_names_the_runner_ahead() {
    use bb_stats::scorer::Outcome;
    let passed = |runner, ahead, base| {
        [
            Event::RunnerPassed {
                runner,
                passed: ahead,
            },
            Event::RunnerOut {
                runner,
                base,
                kind: OutKind::Tag,
            },
        ]
    };
    let none = PlayCredits::default();
    assert_eq!(
        told(Outcome::Out, None, &passed(COLE, BAKER, 1), &none),
        "Cole: Batter out for passing Baker"
    );
    assert_eq!(
        told(Outcome::Hit(1), None, &passed(COLE, BAKER, 2), &none),
        "Cole: Single to short, batter out for passing Baker"
    );
    assert_eq!(
        told(Outcome::Hit(1), None, &passed(BAKER, ADAMS, 3), &none),
        "Cole: Single to short, Baker out for passing Adams"
    );
}

#[test]
fn an_error_names_the_man_and_what_it_gave() {
    use bb_schema::ev::ErrorKind as Kind;
    const CATCHING: Kind = Kind::Catching;
    const FIELDING: Kind = Kind::Fielding;
    const THROWING: Kind = Kind::Throwing;
    use bb_stats::scorer::Outcome;
    let with = |errors| PlayCredits {
        errors,
        ..Default::default()
    };
    let safe = [went(COLE, 0, 1)];
    let wild = with(vec![error(
        DIAZ,
        THROWING,
        Some((COLE, 1)),
        &[(COLE, 1, 2), (ADAMS, 3, 4)],
    )]);
    assert_eq!(
        told(
            Outcome::ReachedOnError,
            None,
            &[
                went(COLE, 0, 2),
                went(ADAMS, 2, 4),
                Event::RunScored { runner: ADAMS }
            ],
            &wild
        ),
        "Cole: Reached on a throwing error by shortstop Diaz (ball hit to short), batter takes second and Adams scores"
    );
    assert_eq!(
        told(
            Outcome::ReachedOnError,
            None,
            &safe,
            &with(vec![error(DIAZ, FIELDING, Some((COLE, 1)), &[])])
        ),
        "Cole: Reached on a fielding error by shortstop Diaz"
    );
    assert_eq!(
        told(
            Outcome::ReachedOnError,
            None,
            &safe,
            &with(vec![error(FORD, CATCHING, Some((COLE, 1)), &[])])
        ),
        "Cole: Reached on a missed catch error by first baseman Ford (ball hit to short)"
    );
    // The batter is on because the force of another man was lost.
    assert_eq!(
        told(
            Outcome::ReachedOnError,
            None,
            &[went(COLE, 0, 1), went(BAKER, 1, 2)],
            &with(vec![error(DIAZ, THROWING, Some((BAKER, 2)), &[])])
        ),
        "Cole: Reached on a throwing error by shortstop Diaz (ball hit to short), Baker safe at second"
    );
    // On a hit, the base that the error gave is not told of twice.
    assert_eq!(
        told(
            Outcome::Hit(1),
            None,
            &[went(COLE, 0, 2)],
            &with(vec![error(GRANT, FIELDING, None, &[(COLE, 1, 2)])])
        ),
        "Cole: Single to short, batter takes second on a fielding error by left fielder Grant"
    );
    // No ruling and no plate appearance: a foul fly that fell out of his glove.
    let foul = [Event::FairFoulDecided { fair: false }];
    let drop = with(vec![error(FORD, FIELDING, Some((COLE, 0)), &[])]);
    assert_eq!(
        describe_credited(
            Call::Foul,
            Some(60.0),
            &foul,
            &[],
            Some(&named()),
            None,
            Some(&drop)
        ),
        "Foul, error by first baseman Ford"
    );
}

#[test]
fn men_with_the_same_family_name_get_their_initials() {
    let mut rosters = named();
    rosters.teams[1].players[3].family = "Diaz";
    assert_eq!(crate::credits::by(DIAZ, &rosters), " by shortstop D. Diaz");
    assert_eq!(
        crate::credits::by(ELLIS, &rosters),
        " by second baseman E. Diaz"
    );
    assert_eq!(crate::credits::by(FORD, &rosters), " by first baseman Ford");
}
