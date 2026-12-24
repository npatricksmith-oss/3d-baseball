//! Turns events into sentences. A template names what it needs in braces, and [`fill`] puts in
//! the people, clubs and numbers of the event:
//!
//! - `{a}` `{b}` `{c}`: the event's people, as links; `{a.l}` the family name, `{a.g}` the given
//!   name or nickname, `{a.he}` `{a.him}` `{a.his}` `{a.He}` the pronouns.
//! - `{A}` `{B}`: its clubs, as links; `{A.n}` the nickname, `{A.c}` the city.
//! - `{n0}` a number, `{w0}` the number in words, `{t0}` as an average (.406), `{s0}` a word.
//! - `{y}` the year, `{day}` the date, `{cup}`, `{park}`, `{paper}`, `{writer}`, `{boss}` (the
//!   first club's owner), `{skip}` (its manager).
//!
//! A link is `[[page|text]]`; the client makes it a button. [`plain`] takes links out.

use super::*;

/// How many people, clubs, numbers and words each kind of event must have.
fn needs(k: Kind) -> (usize, usize, usize, usize) {
    use Kind::*;
    match k {
        Founding => (1, 0, 1, 1),
        Expansion => (1, 1, 0, 0),
        Move | Rename => (1, 1, 0, 4),
        NewPark => (0, 1, 0, 2),
        Fire => (0, 1, 0, 1),
        Rule => (1, 0, 0, 1),
        Strike => (0, 0, 2, 0),
        War => (0, 0, 1, 0),
        HallOpens => (0, 0, 0, 1),
        Commissioner => (2, 0, 0, 0),
        LastWinter => (1, 0, 0, 0),
        Title => (1, 2, 3, 1),
        NoTitle => (0, 0, 0, 0),
        Collapse => (0, 2, 2, 0),
        Doormat => (0, 1, 2, 0),
        NoHitter | FourHomers => (1, 2, 3, 0),
        Strikeouts => (1, 2, 1, 0),
        Streak => (1, 1, 2, 0),
        LongGame => (1, 2, 3, 0),
        TripleCrown => (1, 1, 3, 0),
        Hit400 => (1, 1, 1, 0),
        ThirtyWins | Milestone => (1, 1, 2, 0),
        Record => (2, 1, 4, 0),
        Rookie | Pardon | Comeback | Redemption => (1, 1, 0, 0),
        CalledShot => (2, 2, 0, 0),
        Feud => (2, 1, 0, 1),
        Brawl => (2, 2, 1, 0),
        FeudFinal => (2, 2, 0, 0),
        MadeUp | ToTheGrave => (2, 0, 1, 0),
        Trade => (2, 2, 1, 0),
        Holdout | Service => (1, 1, 1, 0),
        Injury | Habit | Fan => (1, 1, 0, 1),
        Scandal => (1, 1, 1, 1),
        Mentor => (2, 1, 0, 0),
        Goat => (1, 2, 0, 1),
        Kin => (2, 1, 1, 0),
        Prank => (2, 1, 0, 1),
        Fired => (2, 1, 2, 0),
        Hired => (1, 1, 1, 0),
        Owner => (2, 1, 1, 0),
        Retirement | Death => (1, 1, 1, 0),
        HallClass => (1, 0, 0, 0),
        Snub => (2, 1, 2, 0),
        Curse => (0, 1, 0, 2),
        CurseEcho => (0, 2, 1, 1),
        CurseBroken => (1, 2, 1, 1),
        RelicMade | RelicPassed => (1, 1, 1, 0),
        RelicLost => (1, 1, 1, 1),
        RelicFound => (2, 0, 2, 1),
        OddGame => (0, 2, 3, 0),
    }
}

/// Does the event hold everything the text about it reads?
pub(super) fn fits(h: &History, e: &Event) -> bool {
    let (who, clubs, n, s) = needs(e.k);
    let index = |i: i32, len: usize| usize::try_from(i).is_ok_and(|i| i < len);
    let enough = e.who.len() >= who && e.clubs.len() >= clubs && e.n.len() >= n && e.s.len() >= s;
    enough
        && match e.k {
            Kind::RelicMade | Kind::RelicPassed | Kind::RelicLost | Kind::RelicFound => {
                index(e.n[0], h.relics.len())
            }
            Kind::OddGame => index(e.n[0], words::ODD_GAMES.len()),
            Kind::Milestone => index(e.n[0], world::MILESTONES.len()),
            Kind::Record => index(e.n[0], world::MARKS.len()),
            _ => true,
        }
}

pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

pub(super) fn number(n: i32) -> String {
    const SMALL: [&str; 21] = [
        "no",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    usize::try_from(n)
        .ok()
        .and_then(|n| SMALL.get(n))
        .map_or_else(|| comma(n), |s| s.to_string())
}

pub(super) fn comma(n: i32) -> String {
    if n.abs() >= 1000 {
        format!("{},{:03}", n / 1000, n.abs() % 1000)
    } else {
        n.to_string()
    }
}

pub(super) fn capital(s: &str) -> String {
    // A link starts with its page: the capital goes on its text.
    if let Some(rest) = s.strip_prefix("[[")
        && let Some((page, text)) = rest.split_once('|')
    {
        return format!("[[{page}|{}", capital(text));
    }
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| {
        f.to_uppercase().collect::<String>() + c.as_str()
    })
}

/// The text without its links.
pub(super) fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("[[") {
        out.push_str(&rest[..i]);
        rest = &rest[i + 2..];
        if let Some((_, tail)) = rest.split_once('|')
            && let Some((text, tail)) = tail.split_once("]]")
        {
            out.push_str(text);
            rest = tail;
        }
    }
    out + rest
}

pub(super) fn person(h: &History, id: PersonId) -> String {
    format!("[[p{id}|{}]]", h.people[id as usize].full())
}

pub(super) fn club(h: &History, c: u8, y: u16) -> String {
    let (city, nick) = h.club_name(c, y);
    format!("[[c{c}|{city} {nick}]]")
}

pub(super) fn year(y: u16) -> String {
    format!("[[y{y}|{y}]]")
}

pub(super) fn relic(h: &History, r: usize) -> String {
    format!("[[r{r}|{}]]", h.relics[r].name)
}

/// What a man is called by friends: his nickname if he has one.
pub(super) fn short(p: &Person) -> String {
    match p.nick {
        Some(n) => {
            let nick = words::NICKNAMES[n as usize].0;
            nick.strip_prefix("The ")
                .map_or(nick.to_string(), |n| format!("the {n}"))
        }
        None => p.given.clone(),
    }
}

pub(super) fn date(e: &Event) -> String {
    format!("{} {}", MONTHS[e.m as usize - 1], e.d)
}

/// Pick one of the ways to say something. Events of a kind take turns through the list, so the
/// same words come back only after all the others.
pub(super) fn turn<'x, T: ?Sized>(h: &History, id: EventId, slot: usize, from: &[&'x T]) -> &'x T {
    let k = h.events[id as usize].k;
    let nth = h.events[..id as usize].iter().filter(|e| e.k == k).count();
    from[(nth + slot * 7 + (h.seed % 97) as usize) % from.len()]
}

pub(super) fn fill(h: &History, e: &Event, template: &str) -> String {
    let mut out = String::with_capacity(template.len() * 2);
    let mut rest = template;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        let Some(end) = rest[i..].find('}') else {
            break;
        };
        let word = &rest[i + 1..i + end];
        rest = &rest[i + end + 1..];
        let start = out.is_empty()
            || out.ends_with(". ")
            || out.ends_with("? ")
            || out.ends_with("! ")
            || out.ends_with('“');
        let text = value(h, e, word);
        out.push_str(&if start { capital(&text) } else { text });
    }
    out + rest
}

fn value(h: &History, e: &Event, word: &str) -> String {
    let (name, part) = word.split_once('.').unwrap_or((word, ""));
    let mut chars = name.chars();
    let first = chars.next().unwrap_or(' ');
    let digit = chars
        .next()
        .and_then(|c| c.to_digit(10))
        .map(|d| d as usize);
    let of_club = |job: Job| {
        let c = e.clubs.first().copied().unwrap_or(0);
        h.holder(job, c, e.y)
            .map_or("the front office".to_string(), |p| person(h, p))
    };
    match (name, digit) {
        ("y", _) => year(e.y),
        ("day", _) => date(e),
        ("cup", _) => h.cup.clone(),
        ("cupw", _) => h.cup.strip_prefix("the ").unwrap_or(&h.cup).to_string(),
        ("hall", _) => h.hall_town.clone(),
        ("park", _) => h
            .park(e.clubs.first().copied().unwrap_or(0), e.y)
            .name
            .clone(),
        ("paper", _) => h
            .paper(e.clubs.first().copied().unwrap_or(0), e.y)
            .to_string(),
        ("writer", _) => of_club(Job::Writer),
        ("boss", _) => of_club(Job::Owner),
        ("skip", _) => of_club(Job::Manager),
        ("relic", _) => e.n.first().map_or(String::new(), |r| relic(h, *r as usize)),
        ("what", _) => {
            e.n.first()
                .map_or(String::new(), |r| h.relics[*r as usize].what.clone())
        }
        ("a" | "b" | "c", _) => {
            let Some(id) = e.who.get((first as u8 - b'a') as usize) else {
                return String::new();
            };
            let p = &h.people[*id as usize];
            let say = |she: &str, he: &str| {
                if p.she {
                    she.to_string()
                } else {
                    he.to_string()
                }
            };
            match part {
                "l" => p.family.clone(),
                "g" => short(p),
                "he" | "He" => say("she", "he"),
                "him" => say("her", "him"),
                "his" => say("her", "his"),
                "home" => p.home.clone(),
                "age" => (e.y - p.born).to_string(),
                _ => person(h, *id),
            }
        }
        ("A" | "B", _) => {
            let Some(c) = e.clubs.get((first as u8 - b'A') as usize) else {
                return String::new();
            };
            let (city, nick) = h.club_name(*c, e.y);
            match part {
                "n" => nick.to_string(),
                "c" => city.to_string(),
                _ => club(h, *c, e.y),
            }
        }
        (_, Some(d)) => match first {
            'n' => e.n.get(d).map_or(String::new(), |n| comma(*n)),
            'w' => e.n.get(d).map_or(String::new(), |n| number(*n)),
            't' => e.n.get(d).map_or(String::new(), |n| format!(".{:03}", n)),
            's' => e.s.get(d).cloned().unwrap_or_default(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

/// The event in one sentence, for the pages of people, clubs and years.
pub(super) fn line(h: &History, id: EventId) -> String {
    use Kind::*;
    let e = &h.events[id as usize];
    let n = |i: usize| e.n.get(i).copied().unwrap_or(0);
    let s = |i: usize| e.s.get(i).map_or("", |s| s.as_str());
    let ways: &[&str] = match e.k {
        Founding => &[
            "{w0} clubs in two leagues agreed to play for {cup}. {a} became the first commissioner.",
        ],
        Expansion => &["The {A} joined the league. {a} paid for the club and the lights."],
        Move => &["{a} moved the {s0} {s1} to {s2}, where they became the {s3}."],
        Rename => &["The {s0} {s1} took a new name: the {s3}."],
        NewPark => &["The {A} left {s1} and opened {s0}."],
        Fire => &["Fire destroyed {s0}, the home of the {A}."],
        Rule => return capital(rule(s(0)).0),
        Strike if n(1) == 0 => &[
            "The players went on strike in June. Each club played {n0} games, and there was no final.",
        ],
        Strike => &["A strike stopped play for seven weeks. Each club played only {n0} games."],
        War => &[
            "The country was at war, and {n0} regular players left for the service before opening day.",
        ],
        HallOpens => &["The Hall of Fame opened its doors in {s0}."],
        Commissioner => &["{a} followed {b} as commissioner."],
        LastWinter => &[
            "The clubs voted to put every player into one draft and begin again. The first hundred years were over.",
        ],
        Title if n(2) < 0 => {
            &["The {A} beat the {B}, {n0} games to {n1}, for their first {cupw}. {a} was the hero."]
        }
        Title if n(2) > 20 => &[
            "The {A} won {cup} for the first time in {n2} years. They beat the {B}, {n0} games to {n1}, behind {a}.",
        ],
        Title => &[
            "The {A} won {cup}. They beat the {B}, {n0} games to {n1}, and {a} was the hero.",
            "The {A} took {cup} from the {B}, {n0} games to {n1}. {a} had the last word.",
        ],
        NoTitle => &["Nobody won {cup}. The strike ended the season before the final."],
        Collapse => &[
            "The {A} led by {w0} games in August and lost the race to the {B} on the last weekend.",
        ],
        Doormat => &["The {A} finished {n0} and {n1}, the worst record in baseball."],
        NoHitter if n(2) == 1 => &["{a} pitched a perfect game for the {A} against the {B}."],
        NoHitter => &["{a} pitched a no-hitter for the {A} against the {B}, with {n0} strikeouts."],
        FourHomers => {
            &["{a} hit four home runs in one game as the {A} beat the {B}, {n1} to {n2}."]
        }
        Strikeouts => &["{a} struck out {n0} of the {B} in one game."],
        Streak if n(0) > n(1) && n(1) > 0 => {
            &["{a} hit safely in {n0} games in a row, the longest streak of all."]
        }
        Streak => &["{a} hit safely in {n0} games in a row."],
        LongGame => {
            &["The {A} beat the {B}, {n1} to {n2}, in {n0} innings. {a} drove in the last run."]
        }
        TripleCrown => {
            &["{a} led the league in average, home runs and runs batted in: {t0}, {n1} and {n2}."]
        }
        Hit400 => &["{a} batted {t0} for the {A}."],
        ThirtyWins => &["{a} won {n0} games and lost {n1} for the {A}."],
        Milestone => {
            return fill(
                h,
                e,
                &format!(
                    "{{a}} reached {{n1}} career {}.",
                    world::MILESTONES[n(0) as usize].3
                ),
            );
        }
        Record => {
            return fill(
                h,
                e,
                &format!(
                    "{{a}} set a season record with {{n1}} {}. {{b}} had held it since {} with {{n2}}.",
                    world::MARKS[n(0) as usize].3,
                    year(n(3) as u16)
                ),
            );
        }
        Rookie => &["{a}, a rookie, took the league by surprise with the {A}."],
        CalledShot => {
            &["{a} is said to have told {b} where the next pitch would land. Then it landed there."]
        }
        Feud => &["{a} and {b} of the {A} stopped speaking over {s0}."],
        Brawl => &["{a} and {b} fought at second base, and {w0} men were thrown out of the game."],
        FeudFinal => &["{a} and {b} met in the final, on opposite sides. {a.l} won it."],
        MadeUp => &["{a} and {b} shook hands after {n0} years of silence."],
        ToTheGrave => &["{a} died. {a.He} and {b} had not spoken for {n0} years."],
        Trade => match n(0) {
            0 => {
                &["The {A} sent {a} to the {B} for {b}. One clubhouse was too small for the feud."]
            }
            1 => &["The {A} traded {a} to the {B} for {b} and cash. The owner needed the cash."],
            2 => &["The {A} traded {a} to the {B} for {b} after a quarrel about his pay."],
            _ => &["{a} left the {A} for the {B} as a free agent. {b} went the other way."],
        },
        Holdout => &["{a} refused to report to the {A} for {w0} weeks and asked for more money."],
        Service if n(0) == 1 => &["{a} left the {A} for the service and missed a season."],
        Service => &["{a} left the {A} for the service and missed {w0} seasons."],
        Injury => &["{a} {s0} in the off-season."],
        Comeback => &["{a} came all the way back for the {A}."],
        Scandal => match s(0) {
            "spitball" => {
                &["{a} was caught with a tin of grease in his glove and sat out {n0} games."]
            }
            "cork" => &["{a} broke his bat, cork flew out, and he sat out {n0} games."],
            "signs" => &[
                "{a} was named as the brains of a sign-stealing plan with a mirror in the scoreboard, and sat out {n0} games.",
            ],
            "paste" => {
                &["{a} was found with paste under the bill of his cap and sat out {n0} games."]
            }
            _ => &["{a} was banned for life for betting on games."],
        },
        Pardon => &["The commissioner cleared the name of {a}. The witness had made it up."],
        Mentor => &["{a} took the rookie {b} under his wing."],
        Goat => match s(0) {
            "grounder" => {
                &["A ground ball went through the legs of {a}, and the {A} lost the final."]
            }
            "fly" => &["{a} lost an easy fly ball in the sun, and the {A} lost the final."],
            "throw" => &["{a} threw the ball into the seats, and the {A} lost the final."],
            "base" => &["{a} forgot to touch second base, and the {A} lost the final."],
            "bag" => &["{a} did not cover first base, and the {A} lost the final."],
            _ => &["{a} threw one pitch too many down the middle, and the {A} lost the final."],
        },
        Redemption => &["{a}, once blamed for losing a final, won one for the {A}."],
        Kin if n(0) == 0 => &["{a} played his first game for the {A}. His father is {b}."],
        Kin => &["{a} joined the {A}. He is the brother of {b}."],
        Prank => &["{a} {s0}. {b} was blamed."],
        Habit => &["{a} {s0}. Nobody on the {A} dared to laugh."],
        Fired => &["{b} fired {a} as manager of the {A} after {n0} wins and {n1} losses."],
        Hired if n(0) == 1 => &["{a} came home to manage the {A}, his old club."],
        Hired => &["{a}, once a star himself, became manager of the {A}."],
        Owner if n(0) == 1 => &["{a} inherited the {A} from {b}."],
        Owner => &["{a} bought the {A} from {b}."],
        Retirement => &["{a} retired after {n0} seasons."],
        HallClass => {
            let names: Vec<String> = e.who.iter().map(|p| person(h, *p)).collect();
            return format!("{} entered the Hall of Fame.", list(&names));
        }
        Snub => {
            return fill(
                h,
                e,
                &format!(
                    "{{a}} missed the Hall of Fame with {}% of the vote.",
                    tenths(n(0))
                ),
            );
        }
        Death => &["{a} died at the age of {n0}."],
        Fan => &["{a}, who {s0}, became a part of every {A.c} home game."],
        Curse if e.who.is_empty() => &["{s0} fell on the {A}. {s1}"],
        Curse => &["People in {A.c} began to speak of {s0}."],
        CurseEcho => &["{s0} held: the {A} lost the final to the {B}, {n0} years after it began."],
        CurseBroken => &["{s0} ended after {n0} years. The {A} were champions."],
        RelicMade if h.relics[n(0) as usize].what == "bat" => {
            let r = &h.relics[n(0) as usize];
            return fill(
                h,
                e,
                &format!("{{a}} began to use {{relic}}, a bat {}.", r.made),
            );
        }
        RelicMade => &["{a} began to carry {relic}, a {what} that he would not play without."],
        RelicPassed => &["{a} gave {relic} to {b}."],
        RelicLost => &["{relic} was {s0}. {a} was not himself for weeks."],
        RelicFound => &[
            "{a} found {relic} {s0}. It had been missing for {n1} years. The Hall of Fame has it now.",
        ],
        OddGame => {
            let (_, story, _) = words::ODD_GAMES[n(0) as usize];
            let result = if n(1) > n(2) {
                "The {A} beat the {B}, {n1} to {n2}."
            } else {
                "The {B} beat the {A}, {n2} to {n1}."
            };
            return fill(h, e, &format!("{story} {result}"));
        }
    };
    fill(h, e, turn(h, id, 0, ways))
}

pub(super) fn tenths(n: i32) -> String {
    format!("{}.{}", n / 10, n % 10)
}

pub(super) fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// A change of the game: what happened, and what people said about it.
pub(super) fn rule(code: &str) -> (&'static str, &'static str, &'static str) {
    match code {
        "radio" => (
            "The first games went out over the radio.",
            "Owners feared that nobody would buy a ticket for something they could hear for nothing. The turnstiles say otherwise: people hear a game, and then they want to see who was shouting.",
            "BASEBALL TAKES TO THE AIR",
        ),
        "night" => (
            "The first night game was played under electric lights.",
            "A left fielder said that he could see the ball better than his mortgage. The moths had good seats.",
            "BALL GAME PLAYED AFTER SUPPER",
        ),
        "tv" => (
            "Games came to television.",
            "The camera stands behind home plate and sees everything, including two men asleep in the bullpen. They have been spoken to.",
            "PLAYERS TOLD TO SHAVE: TELEVISION IS COMING",
        ),
        "helmets" => (
            "Batting helmets became the rule.",
            "Older players call them soup pots. Their wives have asked the league for one more rule: that they be worn on the way home.",
            "HARD HATS FOR HARD HEADS",
        ),
        "divisions" => (
            "Each league split into two divisions, and a playoff came before the final.",
            "A club can now finish first and still go home sad. The commissioner calls this progress.",
            "LEAGUES CUT IN TWO; OCTOBER GROWS",
        ),
        "mound" => (
            "The league lowered the pitcher's mound.",
            "After years in which a run was an event, hitters sent flowers to the league office. Pitchers sent something else.",
            "PITCHERS BROUGHT DOWN TO EARTH",
        ),
        "dh" => (
            "The designated hitter came in, and pitchers put their bats away.",
            "Pitchers who hit .090 for a living called it an insult. Everyone who had watched them do it called it mercy.",
            "PITCHERS EXCUSED FROM BATTING, EFFECTIVE AT ONCE",
        ),
        "freedom" => (
            "Players won the right to change clubs when a contract ends.",
            "Owners said it would end baseball. Players said it would end hamburger for dinner. Only one side has been right so far.",
            "PLAYERS FREE TO GO; OWNERS FREE TO WORRY",
        ),
        "wildcard" => (
            "Three divisions and a wild card brought eight clubs to the playoffs.",
            "It is now possible to be champion without being first. Old men on park benches have written to their congressmen.",
            "SECOND PLACE IS THE NEW FIRST",
        ),
        "interleague" => (
            "Clubs of the two leagues met in the regular season for the first time.",
            "Neighbors who had argued for seventy years about which club was better now have to watch and find out. Some preferred the argument.",
            "THE LEAGUES FINALLY SPEAK TO EACH OTHER",
        ),
        "video" => (
            "Umpires began to check close plays on video.",
            "Managers no longer kick dirt on the plate. The grounds crew is grateful. The crowd misses it.",
            "THE UMPIRE WILL SEE THAT AGAIN",
        ),
        _ => (
            "A clock began to run between pitches.",
            "Games are half an hour shorter. One relief pitcher, used to a prayer, a sigh and a walk around the mound, had to choose one.",
            "TICK, TOCK: PITCHERS TOLD TO GET ON WITH IT",
        ),
    }
}

/// One man's season in words, as a paper would put it.
pub(super) fn season_line(p: &Person, y: u16) -> Option<String> {
    let l = p.lines.iter().find(|l| l.0 == y)?;
    let v = &l.2;
    Some(if p.is_pitcher() {
        let era = v[7] as f64 * 27.0 / v[4].max(1) as f64;
        if v[3] > 9 {
            format!("{} saves and a {era:.2} ERA", v[3])
        } else {
            format!("{} wins, {} losses and a {era:.2} ERA", v[1], v[2])
        }
    } else {
        let avg = (v[3] as f64 * 1000.0 / v[1].max(1) as f64).round() as i32;
        format!(
            "a .{avg:03} average, {} home runs and {} runs batted in",
            v[6], v[7]
        )
    })
}

/// His whole career in words.
pub(super) fn career_line(p: &Person) -> String {
    if p.is_pitcher() {
        let era = p.total(7) as f64 * 27.0 / p.total(4).max(1) as f64;
        if p.role == Some(1) {
            format!("{} saves and a {era:.2} ERA", comma(p.total(3) as i32))
        } else {
            format!(
                "{} wins, {} strikeouts and a {era:.2} ERA",
                comma(p.total(1) as i32),
                comma(p.total(10) as i32)
            )
        }
    } else {
        let avg = (p.total(3) as f64 * 1000.0 / p.total(1).max(1) as f64).round() as i32;
        format!(
            "{} hits, {} home runs and a .{avg:03} average",
            comma(p.total(3) as i32),
            comma(p.total(6) as i32)
        )
    }
}

pub(super) const PLACES: [&str; 10] = [
    "starting pitcher",
    "relief pitcher",
    "catcher",
    "first baseman",
    "second baseman",
    "third baseman",
    "shortstop",
    "left fielder",
    "center fielder",
    "right fielder",
];
