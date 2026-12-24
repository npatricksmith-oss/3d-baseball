//! Interviews with the men of the league: one each week for the league and one for my club, and
//! in the winter with the best players and the new members of the Hall of Fame.

use super::super::talk::{
    BEGIN_A, BEGIN_Q, Interview, Many, NOW_A, NOW_Q, REGRET_A, REGRET_Q, SCENES, one,
};
use super::desk::{Desk, Guest, season_in_words};
use super::game::Game;
use super::quotes::{Talk, quote};
use super::story::{Kind, Story};
use super::{Block, Page, date, is_feat, year};
use crate::honors::AwardKind;
use crate::player::{PlayerId, TeamId};
use std::collections::BTreeMap;

/// Where they met during the season. The ways of talking are in the order of [`Many`]: country
/// boy, grump, joker, professor, showman, quiet man, gentleman, believer in signs.
const PLACES: Many = [
    &[
        "We met on the dugout steps. He was eating sunflower seeds and offered us the bag.",
        "We met in the bullpen, on an upturned bucket each. He gave us the good bucket.",
        "We met by the batting cage. He had a letter from home in his back pocket and read us a piece of it.",
    ],
    &[
        "We met at his locker. He was tying his shoes and did not see a reason to stop.",
        "We met in the hallway outside the trainer's room. He gave us four minutes and set a timer.",
        "We met on the team bus. He had put his bag on the seat beside him, so we stood.",
    ],
    &[
        "We met at his locker, or so he said. It was the third baseman's locker, and he had filled it with popcorn.",
        "We met in the dugout. He answered the first question in the voice of the manager, who was standing behind him.",
        "We met in the players' lunch room. He had told the cook that we were a health inspector.",
    ],
    &[
        "We met in the video room. He stopped the picture, went back, and stopped it again before he said hello.",
        "We met in the outfield before practice. He was walking off the distance to the wall and asked us to hold the tape.",
        "We met at his locker, where the bats stood in order of weight.",
    ],
    &[
        "We met on the field, because he likes the light there. He turned so that the cameras had him from the left.",
        "We met by the front row, where he had already signed forty caps and one baby.",
        "We met at his locker. There are two mirrors in it. The club gave him one.",
    ],
    &[
        "We met in the empty dugout. He moved over to make room. That was hello.",
        "We met in the parking lot. He was the last to leave, as always.",
        "We met at his locker. He was reading the back of a cereal box and seemed sorry to put it down.",
    ],
    &[
        "We met in the clubhouse. He stood up, shook hands with everyone and found us chairs.",
        "We met on the dugout steps. He asked the grounds crew first if we would be in the way.",
        "We met in the lobby of the club's hotel. He was carrying a stranger's suitcase to the elevator.",
    ],
    &[
        "We met in the dugout, at the far end. He asked us not to cross the bats.",
        "We met at his locker. He would not talk until the clock had passed the half hour.",
        "We met by the bullpen gate. He goes in with the left foot, and he waited until we had done it, too.",
    ],
];

const BAT_Q: &[&str] = &[
    "You {line}. What did you see up there?",
    "You {line}. Is the ball bigger these days?",
    "You {line}. Did you change something?",
];
const BAT_A: Many = [
    &[
        "It looked about like a cantaloupe, and I like cantaloupe.",
        "I quit thinking. It was an easy thing to give up.",
        "Shorter swing. My daddy told me that when I was seven. It took a while to get here.",
    ],
    &[
        "A ball. I hit it. You need more?",
        "The ball's the same. The pitchers are talking too much.",
        "I got up earlier. I don't recommend it.",
    ],
    &[
        "I saw three balls. I hit the one in the middle.",
        "I've started bringing my own ball. Don't print that.",
        "I changed my shampoo. Everything else is the same.",
    ],
    &[
        "He likes to begin away and finish in. I waited for the end of the sentence.",
        "The ball is the same size. I have measured. My patience is longer.",
        "I moved my hands by the width of a pencil. I will not say in which direction.",
    ],
    &[
        "I saw my name in the papers! And here you are!",
        "The ball is tiny. I am just very, very good.",
        "I changed nothing. You do not repaint a masterpiece!",
    ],
    &["Good pitches.", "No. Same ball.", "I waited longer."],
    &[
        "The men in front of me did the hard work. By the time I came up, the pitcher was tired of all of us.",
        "I would not say bigger. I have been fortunate, and I know it.",
        "Our hitting coach stayed late with me on Monday. It was his anniversary. Please mention him.",
    ],
    &[
        "I saw a white butterfly on the plate. I let it go first.",
        "The ball knows who respects it.",
        "I turned my cap around once on Tuesday. I can't stop now.",
    ],
];

const ARM_Q: &[&str] = &[
    "You {line}. What was working?",
    "You {line}. When did you know that it was your day?",
    "You {line}. What did you say to your catcher?",
];
const ARM_A: Many = [
    &[
        "Everything went where I threw it. That don't happen every day, so I kept quiet and kept throwing.",
        "Second inning. My arm felt like a gate that somebody finally oiled.",
        "I said, 'You point, I'll throw.' It's a good system.",
    ],
    &[
        "My arm. That's what it's for.",
        "When it was over. No, sooner. Go away.",
        "Nothing. He talks enough for both of us.",
    ],
    &[
        "Mostly gravity. I give the ball a little push and gravity does the rest.",
        "When their best hitter asked me about my family.",
        "I asked what he wanted for dinner. We decided on fish in the fourth.",
    ],
    &[
        "I kept the ball at two heights and three speeds. After that it is only arithmetic.",
        "One does not know. One gathers evidence, inning after inning.",
        "We have a list of forty words. I used nine of them. It was an efficient day.",
    ],
    &[
        "What WASN'T working? Even my hair was working!",
        "In the parking lot! I got out of the car and the car looked impressed!",
        "I said, 'Hold the glove still, and try to look surprised!'",
    ],
    &["The low one.", "Late.", "Thank you."],
    &[
        "The fielders were working. I put the ball in the air, and they were kind about it.",
        "I never did know. I was grateful after each inning and went out for the next.",
        "I told him that whatever he put down, I would throw. He has never been wrong on purpose.",
    ],
    &[
        "There were eleven pigeons on the scoreboard. When there are eleven I can't lose.",
        "I woke up before the alarm. That settled it.",
        "We don't speak on the day. We nod twice. If he nods three times, we start again.",
    ],
];

const LATE_Q: &[&str] = &[
    "You {did} to end it. What were you thinking when you walked up?",
    "You {did}, and it was over. What do you remember?",
];
const LATE_A: Many = [
    &[
        "I was thinking about pie. It relaxes me.",
        "Somebody poured a bucket of ice down my back. I remember that better than the pitch.",
    ],
    &[
        "That I wanted to go home.",
        "Forty grown men jumping on my bad foot.",
    ],
    &[
        "That I'd left the oven on. I had to end it quickly.",
        "I remember that I'd told everybody I'd do it. I tell them every night. You only have to be right once.",
    ],
    &[
        "That he had thrown me the same pitch in the same count before. People repeat themselves. It is the basis of history.",
        "The sound. It arrives a moment before the feeling does. I would like to study that.",
    ],
    &[
        "That it was about time I got a scene with good lighting!",
        "ALL of it! Sit down! I'll do the voices!",
    ],
    &["Nothing. That's the trick.", "It got loud."],
    &[
        "That the fellow on deck was tired and I ought to save him the trouble.",
        "The pitcher's face. He is a good man, and I was sorry for him. For about a second.",
    ],
    &[
        "I counted the steps to the plate. It has to come out even.",
        "I remember that my left shoe was untied. I didn't touch it. I'm not a fool.",
    ],
];

const UP_Q: &[&str] = &[
    "{place} What is the talk in the clubhouse?",
    "{place} Is it time to think about October?",
];
const UP_A: Many = [
    &[
        "We don't count the eggs. We feed the chickens.",
        "October's a long way off, and there's a lot of fence to mend first.",
    ],
    &[
        "There's no talk. I asked them to stop.",
        "It's time to think about tomorrow. Then you can bother me about the next day.",
    ],
    &[
        "Mostly about who took my sandwich.",
        "I've already told my wife I'm busy. She asked if she could have it in writing.",
    ],
    &[
        "A season is long, and a table in the newspaper is only a photograph of something that is moving.",
        "I have worked out the chances. I am not going to tell the others. They are happier this way.",
    ],
    &[
        "Parades! We are discussing parades! I want the first car!",
        "I have been thinking about October since I was born!",
    ],
    &["We play cards.", "No."],
    &[
        "It is a good group. They would be good company in last place, too, though I prefer this.",
        "I would not like to tempt anybody. Let us say that we are enjoying the summer.",
    ],
    &[
        "Nobody talks about it. If you say it, you break it. You nearly said it just now.",
        "Knock on that. No, with the other hand.",
    ],
];

const DOWN_Q: &[&str] = &[
    "{place} What is the mood like?",
    "{place} What has to change?",
];
const DOWN_A: Many = [
    &[
        "It's like a wet spring. You put your boots on and go out anyhow.",
        "We need to hit it where they ain't, and stand where it is. That's about all of it.",
    ],
    &["What do you think it's like?", "The questions."],
    &[
        "Wonderful. We've got a whole table to ourselves at every restaurant.",
        "We tried losing. It's not for us. We'd like to exchange it.",
    ],
    &[
        "We are better than the table says. The table has been told.",
        "Three things. I have put them in a letter to the manager. He has not answered the first letter yet.",
    ],
    &[
        "Every great story has a low point! This is a very good low point!",
        "The music in the clubhouse! It is all wrong for winning!",
    ],
    &["Quiet.", "Us."],
    &[
        "Everyone is being very polite to each other. I look forward to somebody shouting.",
        "I would begin with myself. A man ought to.",
    ],
    &[
        "Somebody brought a two-dollar bill into the clubhouse in April. We're looking for him.",
        "We've changed the hotel, the bus and the order of the bats. Now we wait.",
    ],
];

const MEMORY_Q: &[&str] = &[
    "Our archive says, for {y}: {line} Is that how it was?",
    "We looked you up. In {y}: {line} Do people still ask you about it?",
];
const MEMORY_A: Many = [
    &[
        "Near enough. It gets a little better each time my uncle tells it.",
        "At the feed store they do. At the feed store they ask about nothing else.",
    ],
    &["Who wrote that? No, don't tell me.", "You just did."],
    &[
        "That's how I told it. How it was is another matter.",
        "Only the police.",
    ],
    &[
        "The year is right. I have my own notes, and they are longer.",
        "They do, and each time they have a new detail. I have started to write those down, too.",
    ],
    &[
        "It was BIGGER! Who edits that archive?",
        "I should hope so! I bring it up myself if they forget!",
    ],
    &["Yes.", "Sometimes."],
    &[
        "It is kinder to me than I remember. I will not ask you to correct it.",
        "They do, and I try to answer as if it were the first time. It is the first time for them.",
    ],
    &[
        "I'd rather not say it out loud. It was a strange year. The moon was wrong.",
        "They do. I always touch something wooden first. Excuse me.",
    ],
];

const MATE_Q: &[&str] = &[
    "Who is the funniest man on the club?",
    "Who would you trust with your car?",
    "Who should we be watching?",
];
const MATE_A: Many = [
    &[
        "{mate}. He doesn't mean to be. That's what makes it good.",
        "{mate}. He grew up with tractors. He'd bring it back cleaner.",
        "{mate}. He's like a good dog. He just gets better the more you leave him outside.",
    ],
    &[
        "{mate}. I've never laughed, but I've seen others do it.",
        "Nobody. {mate}, if somebody had a gun to the car.",
        "{mate}. Then you wouldn't be watching me.",
    ],
    &[
        "Me. After me, me. Then {mate}, but only because of the hat.",
        "{mate}. He's had it since Sunday. If you see it, call me.",
        "{mate}. Watch him very closely. I'm missing two gloves.",
    ],
    &[
        "{mate}, though he does not know it, and it would be a mistake to tell him.",
        "{mate}. He reads the manual of everything. I respect that.",
        "{mate}. Look at his feet, not his hands. Everybody looks at the hands.",
    ],
    &[
        "{mate} is funny. I am HILARIOUS.",
        "{mate} may WASH it.",
        "Besides me? You have time to watch somebody besides me? All right. {mate}.",
    ],
    &["{mate}.", "{mate}. He's careful.", "{mate}. Watch him."],
    &[
        "{mate}. He has never once been funny at another man's expense, and that is the hard way to do it.",
        "Any of them. {mate} would fill the tank and leave a note.",
        "{mate}. He carries the young ones, and he thinks that nobody has noticed.",
    ],
    &[
        "{mate}. He sneezed during the song once, and we won nine of the next ten. Now we all wait for it.",
        "{mate}. He never drives over a crack.",
        "{mate}. His number adds up to mine. That's not nothing.",
    ],
];

const LIFE: [(&str, Many); 4] = [
    (
        "What do you eat before a game?",
        [
            &["Biscuits. If there's no biscuits, I think about biscuits."],
            &["Food."],
            &["Whatever {mate} has put down and turned his back on."],
            &["Oatmeal, at a quarter past eleven. There is a study. I wrote it."],
            &["Steak! And I send one to the next table, so that they talk about me!"],
            &["Toast."],
            &["Whatever the cook has made. She gets up at five for us. One finishes the plate."],
            &[
                "The same thing as the last time we won. It has been cold spaghetti for a while now.",
            ],
        ],
    ),
    (
        "What do you do on a day off?",
        [
            &["Fish. I don't always bring a hook."],
            &["I don't answer the telephone. You called, remember?"],
            &[
                "I go to the zoo and tell the monkeys about the infield. They think I'm making it up.",
            ],
            &[
                "I visit the public library of whatever city we are in. I have cards for eleven of them.",
            ],
            &["What is a day off? The PUBLIC does not have a day off from ME!"],
            &["Laundry. I like it."],
            &["I write to my mother, and then to my mother-in-law, in the same number of pages."],
            &["Nothing with a ladder in it."],
        ],
    ),
    (
        "How is life on the road?",
        [
            &["The beds are too soft and the coffee's too small. I miss the rooster."],
            &["The pillows are a crime. I've written letters."],
            &["I collect the little soaps. I've got enough to wash {city}."],
            &[
                "Educational. Every hotel puts the light switch in a different place. There is no theory that explains it.",
            ],
            &[
                "They put my name on the big sign outside one hotel! It was a different man with my name, but STILL!",
            ],
            &["Fine. There's a window."],
            &[
                "One misses home. But the drivers and the night clerks are very good people, and nobody writes about them.",
            ],
            &["I sleep with my head to the north. In {city} that means in the bathtub."],
        ],
    ),
    (
        "What do you hear from the seats?",
        [
            &["Mostly 'Down in front.' And I'm on the field."],
            &["Advice."],
            &[
                "A man in the third row has yelled the wrong name at me all year. I wave. I feel I know him.",
            ],
            &[
                "There is a woman behind first base who calls the pitches out loud. She is right more often than I am comfortable with.",
            ],
            &["MY NAME! Over and over! I hear it at home, too, but at home I have a recording!"],
            &["Not much. Wind."],
            &["A small boy said 'Good try, mister.' I have thought about it every day since."],
            &["Somebody whistles. Three notes. When it's four, I don't swing."],
        ],
    ),
];

const FANS_Q: &[&str] = &[
    "What would you like to say to the people in {city}?",
    "A last word for {city}?",
];
const FANS_A: Many = [
    &[
        "Come on out. Bring a hat. Bring your grandmother. She'll like the shortstop.",
        "Thank you for the pies. You can stop now. No, don't stop.",
    ],
    &[
        "Sit down. The people behind you paid, too.",
        "I'm trying. All right? I'm trying.",
    ],
    &[
        "If anybody finds a set of car keys in left field, they're mine. It's a long story.",
        "You've been a lovely crowd. I'm told we do this again tomorrow.",
    ],
    &[
        "That patience is not the same as doing nothing.",
        "Bring a pencil. You see more when you write it down.",
    ],
    &[
        "You're WELCOME!",
        "Get there early! I look wonderful in batting practice!",
    ],
    &["Thanks.", "See you there."],
    &[
        "Thank you for coming out when it rained. We saw every one of you.",
        "Be kind to the ushers. They have to stand up for all nine innings.",
    ],
    &[
        "Wear the same shirt. You know who you are. Row 13. It's working.",
        "Don't change seats in the seventh. Please. We can feel it.",
    ],
];

const PRIZE_Q: &str = "You are the {prize}. How does it sound?";
const NUMBERS_Q: &str = "You had {numbers}. Which number do you like best?";
const NUMBERS_A: Many = [
    &["The one on the paycheck, and then the one on the bus that goes home."],
    &["The number of questions left."],
    &["Two. It's how many of them I can remember."],
    &[
        "The ones that are not there. I made a list of the days when I did nothing. It is a very useful list.",
    ],
    &["ONE! Number ONE! Did I say it loud enough?"],
    &["Games."],
    &["The number of men who helped. It does not fit on the back of a card."],
    &["I don't look at them. I've got a friend who looks and then nods or doesn't."],
];
const NEXT_Q: &str = "What will you do this winter?";
const NEXT_A: Many = [
    &["Sit on the porch till the porch gets tired of it."],
    &["Not this."],
    &["Teach the dog the hit-and-run. He's got the run."],
    &[
        "Read what the pitchers have written. They all write books now. It is very generous of them.",
    ],
    &["Dinners! Speeches! I have a cape!"],
    &["Chop wood."],
    &[
        "I have promised to paint the church hall. I am a poor painter, but they are short of tall men.",
    ],
    &[
        "Keep the bat in the closet, facing the wall. It needs its rest, and it mustn't see the snow.",
    ],
];

/// The biggest news of a week that has a man to ask, for the league or for a club. The club's
/// paper does not talk to the man whom everybody talks to.
pub(super) fn choice(
    week: u16,
    news: &BTreeMap<u16, Vec<Story>>,
    club: Option<TeamId>,
) -> Option<(u16, Story)> {
    let days = (week - 1) * super::WEEK + 1..=week * super::WEEK;
    // Another man's turn comes in another week, so that a star does not talk every time.
    let turn = |id: PlayerId| (super::mix(&[week.into(), id.into()]) % 120) as i32;
    let best = |club: Option<TeamId>, not: PlayerId| {
        news.range(days.clone())
            .flat_map(|(day, all)| all.iter().map(|s| (*day, *s)))
            .filter(|(_, s)| is_feat(s.kind) && s.star != not)
            .filter(|(_, s)| club.is_none_or(|c| s.a == c))
            .max_by_key(|(day, s)| (s.weight + turn(s.star), std::cmp::Reverse(*day)))
    };
    let first = best(None, 0)?;
    match club {
        None => Some(first),
        Some(_) => best(club, first.1.star),
    }
}

pub(super) fn title(d: &Desk, s: &Story, who: &str, week: u16, club: Option<TeamId>) -> String {
    // The two interviews of a week do not have the same kind of title.
    let k = d.chance(&[8, week.into()]) % 5 + if club.is_some() { 2 } else { 0 };
    let city = d.city(s.a);
    match k % 5 {
        0 => format!("Ten Minutes With {who}"),
        1 => format!("{who}, in His Own Words"),
        2 => format!("A Chair, a Bucket and {who}"),
        3 => format!("{who} Talks, Mostly on Purpose"),
        _ => format!("The Man of the Week in {city}: {who}"),
    }
}

/// The interview, with the way back to the paper.
pub(super) fn page(
    key: String,
    talk: Interview,
    player: PlayerId,
    near: Vec<(String, String)>,
) -> Page {
    Page {
        key,
        kicker: "Interview".into(),
        title: talk.title.clone(),
        player: Some(player),
        blocks: vec![
            Block::Interview {
                talk: Box::new(talk),
            },
            Block::Row { items: near },
        ],
    }
}

/// The questions and answers so far, and what goes into their braces.
struct Pad<'d> {
    d: &'d Desk<'d>,
    voice: u8,
    words: Vec<(&'static str, String)>,
    lines: Vec<(String, String)>,
}

impl Pad<'_> {
    fn put(&self, text: &str) -> String {
        let words = self.words.iter();
        words.fold(text.to_string(), |t, (key, word)| {
            t.replace(&format!("{{{key}}}"), word)
        })
    }

    fn ask(&mut self, q: &str, a: &str) {
        let line = (self.put(q), self.put(a));
        self.lines.push(line);
    }

    /// One of the questions, and one of the answers of a man who talks like that. When there
    /// are as many answers as questions, each answers its own.
    fn way(&mut self, qs: &[&str], ways: &Many, k: usize) {
        let answers = ways[self.voice as usize % 8];
        self.ask(qs[k % qs.len()], answers[k % answers.len()]);
    }

    fn done(self, title: String, from: String, scene: &str) -> Interview {
        let scene = self.put(scene);
        let whole = self
            .lines
            .iter()
            .flat_map(|(q, a)| [q.clone(), a.clone()])
            .collect();
        // An empty answer would shift the pairs. There is none: each comes from a list above.
        let once = self.d.named_once(whole);
        let lines = once
            .chunks(2)
            .map(|x| (x[0].clone(), x[1].clone()))
            .collect();
        Interview {
            title,
            from,
            scene,
            lines,
        }
    }
}

/// A talk with the man of the week. `last` is the day that it is printed.
pub(super) fn after_game(
    d: &Desk,
    (day, last): (u16, u16),
    games: &[Game],
    s: &Story,
    week: u16,
    club: Option<TeamId>,
) -> Interview {
    use Kind::*;
    let g = &games[s.at];
    let side = usize::from(g.row.home == s.a);
    let voice = d.voice(s.star);
    let k = d.chance(&[9, s.star.into(), week.into(), d.season.number as u64]);
    let who = d.league.name_of(s.star);
    // His best comrade of that day.
    let mates = g.book.batting[side]
        .iter()
        .filter(|b| b.player_id != s.star);
    let mate = mates
        .max_by_key(|b| (super::game::worth(b), b.player_id))
        .map(|b| b.player_id);
    let home = d.home(s.star);
    let mut on = Pad {
        d,
        voice,
        words: vec![
            ("line", d.line(g, s.star).unwrap_or_default()),
            ("city", d.city(s.a).to_string()),
            ("mate", mate.map_or("Nobody".into(), |m| d.man(m))),
            ("town", home.split(',').next().unwrap_or(&home).to_string()),
            ("home", home.clone()),
        ],
        lines: Vec::new(),
    };
    let result = {
        let (w, l) = g.runs();
        let verb = if side == g.winner { "beat" } else { "lost to" };
        format!(
            "On {} you {verb} the {}, {w} to {l}.",
            date(day),
            d.club(s.b)
        )
    };
    let ask = match s.kind {
        Champion => "You are the champions. Say something.",
        SeriesWon => "You are going on, and they are going home. How does it feel?",
        Playoff => "It is louder in the playoffs. Do you like it?",
        Perfect => "A perfect game. Has it reached you yet?",
        NoHitter | Together => "A no-hitter. When did you look at the scoreboard?",
        FourHomers | ThreeHomers => "The ball kept leaving the park. How?",
        Cycle => "You hit for the cycle. Did you know?",
        Strikeouts => "All those strikeouts. Is it as easy as it looks?",
        Marathon => "That was a long one. Are you awake?",
        Comeback => "You were far behind. Did you think that it was over?",
        Clinch => "The race is won. Now what?",
        WinStreak => "You keep winning. How long can it go on?",
        Rout => "That was a lot of runs. Did you feel sorry for them?",
        _ => "A good day. How do you explain it?",
    };
    let mood = match s.kind {
        Champion => Talk::Title,
        SeriesWon | Playoff | Comeback | Clinch | WinStreak | Rout | Marathon => Talk::Day,
        _ => Talk::Feat,
    };
    let pitched = g.pitched(s.star);
    // Not the words that he gave to the newspaper of the day.
    on.ask(
        &format!("{result} {ask}"),
        quote(mood, voice, pitched, s.star as usize + day as usize + 1),
    );
    match g.walk_off().filter(|x| x.by == s.star) {
        Some(x) => {
            on.words.push(("did", super::desk::did(x)));
            on.way(LATE_Q, &LATE_A, k);
        }
        None if pitched => on.way(ARM_Q, &ARM_A, k),
        None => on.way(BAT_Q, &BAT_A, k),
    }
    if let Some(place) = d.place(last, s.a).filter(|_| !g.row.playoff) {
        let t = d.season.table(last);
        let good = t.won[s.a as usize] >= t.lost[s.a as usize];
        on.words.push(("place", place));
        if good {
            on.way(UP_Q, &UP_A, k / 3);
        } else {
            on.way(DOWN_Q, &DOWN_A, k / 3);
        }
    }
    match d.memory(s.star, k / 5) {
        Some((i, line)) => {
            let y = d.past.map_or(0, |h| h.events[i as usize].y);
            on.words.push(("y", format!("[[y{y}|{y}]]")));
            // The facts of the past are not the line of the game.
            on.words[0].1 = line;
            on.way(MEMORY_Q, &MEMORY_A, k / 7);
        }
        None => on.way(BEGIN_Q, &BEGIN_A, k / 7),
    }
    if mate.is_some() {
        on.way(MATE_Q, &MATE_A, k / 11);
    }
    let (q, ways) = &LIFE[k / 13 % LIFE.len()];
    on.ask(q, one(ways, voice, 0));
    on.way(FANS_Q, &FANS_A, k / 17);
    let places = PLACES[voice as usize % 8];
    let from = format!(
        "{}, {}, {}",
        d.paper_name(s.a),
        date(last),
        year(d.season.number)
    );
    on.done(
        title(d, s, &who, week, club),
        from,
        places[k / 19 % places.len()],
    )
}

/// An interview of the winter edition.
pub(super) fn guest(d: &Desk, i: usize) -> Option<Page> {
    if !d.season.closed {
        return None;
    }
    let guests = d.guests();
    let g = guests.get(i)?;
    let id = g.player();
    let voice = d.voice(id);
    let n = d.season.number;
    let k = d.chance(&[10, id.into(), n as u64]);
    let who = d.league.name_of(id);
    let home = d.home(id);
    let team = d
        .season_line(id)
        .map(|l| l.team)
        .filter(|t| (*t as usize) < d.season.teams.len());
    let mut on = Pad {
        d,
        voice,
        words: vec![
            ("town", home.split(',').next().unwrap_or(&home).to_string()),
            ("home", home),
        ],
        lines: Vec::new(),
    };
    let about = match g {
        Guest::Winner(_) => Talk::Prize,
        Guest::Hall(..) => Talk::Hall,
    };
    let honor = quote(about, voice, false, id as usize + n as usize + 1);
    let title = match g {
        Guest::Winner(a) => {
            on.words.push(("prize", a.kind.name().to_string()));
            on.ask(PRIZE_Q, honor);
            if let Some(l) = d.season_line(id) {
                on.words.push(("numbers", season_in_words(l)));
                on.way(&[NUMBERS_Q], &NUMBERS_A, 0);
            }
            on.way(BEGIN_Q, &BEGIN_A, k / 3);
            if a.kind == AwardKind::Rookie {
                format!("The New Man: {who}")
            } else {
                format!("The Best of the Year: {who}")
            }
        }
        Guest::Hall(_, seasons) => {
            on.ask("They want to put you on a wall. What do you say?", honor);
            on.words.push(("n", super::desk::count(*seasons, "season")));
            on.way(BEGIN_Q, &BEGIN_A, k / 3);
            on.ask(
                "You played {n} in this league. Was it long enough?",
                [
                    "It went by like a train past a cow.",
                    "It was plenty.",
                    "I'd have stayed, but they asked for the locker.",
                    "It was exactly long enough. I had hoped for longer.",
                    "The PUBLIC says no!",
                    "No.",
                    "It was more than I had any right to.",
                    "It came out to a good number. I stopped there on purpose.",
                ][voice as usize % 8],
            );
            format!("The Long Way to the Wall: {who}")
        }
    };
    if let Some((e, line)) = d.memory(id, k / 5) {
        let y = d.past.map_or(0, |h| h.events[e as usize].y);
        on.words.push(("y", format!("[[y{y}|{y}]]")));
        on.words.push(("line", line));
        on.way(MEMORY_Q, &MEMORY_A, k / 7);
    }
    if k.is_multiple_of(2) || matches!(g, Guest::Hall(..)) {
        on.way(REGRET_Q, &REGRET_A, k / 11);
    }
    match g {
        Guest::Winner(_) => on.way(&[NEXT_Q], &NEXT_A, 0),
        Guest::Hall(..) => on.way(NOW_Q, &NOW_A, k / 13),
    }
    let scenes = SCENES[voice as usize % 8];
    let from = format!("{}, December, {}", d.paper_name(team.unwrap_or(0)), year(n));
    let talk = on.done(title, from, scenes[k / 17 % scenes.len()]);
    let near = vec![(format!("winter{n}"), "The winter edition".to_string())];
    Some(page(format!("guest{n}-{i}"), talk, id, near))
}
