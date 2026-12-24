//! Interviews. The questions come from what happened to the person; the answers hold the facts of
//! those events, said in one of eight ways of talking (`Person::voice`).

use super::tell::{club, comma, date, number, person, relic, short, year};
use super::*;

/// An interview, ready to read.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Interview {
    pub title: String,
    pub from: String,
    /// Where they met.
    pub scene: String,
    /// Question and answer.
    pub lines: Vec<(String, String)>,
}

/// Country boy, grump, joker, professor, showman, quiet man, gentleman, believer in signs.
type Ways = [&'static str; 8];
/// The same, with more than one thing that each might say.
pub(super) type Many = [&'static [&'static str]; 8];

pub(super) const SCENES: Many = [
    &[
        "We met on his porch in {home}. He was shelling peas and gave us a bowl of our own to do.",
        "We met at a county fair near {home}. He was judging pies and could not be hurried.",
        "We met on the tailgate of his truck. He talked to the dog when he did not like the question.",
    ],
    &[
        "We met in a hotel lobby. He looked at his watch, and then he looked at ours.",
        "We met in the trainer's room. He had ice on one knee and no patience on the other.",
        "We met at a diner. He had finished eating before we sat down, and he had not left us a roll.",
    ],
    &[
        "We met at his locker. There was a rubber snake in the reporter's chair. He says he does not know how it got there.",
        "We met on a bench outside the ballpark. He introduced us to three people as his lawyer.",
        "We met on the telephone. For the first five minutes he pretended to be his own secretary.",
    ],
    &[
        "We met in his study, between two shelves of notebooks. Each notebook had a year on its back.",
        "We met on a train. He had the timetable with him and had marked its mistakes.",
        "We met in the public library. He asks us to say that he returned the book.",
    ],
    &[
        "We met at a restaurant that he chose because it has a balcony. He waved to people. Some of them waved back.",
        "We met in a tailor's shop, where he was being measured for something in yellow.",
        "We met at a parade. It was not for him. He was waving.",
    ],
    &[
        "We met at the ballpark, three hours before the gates opened. He nodded at a seat.",
        "We met in his garden. He weeded while we asked.",
        "We met in a boat. It was a good hour before either of us said anything.",
    ],
    &[
        "We met at his home. He took our coat, poured the coffee and asked about our family before we could ask about his.",
        "We met at the hospital where he reads to the children on Mondays. He asked us not to print that.",
        "We met at church, after the service, when he had helped to put away the chairs.",
    ],
    &[
        "We met at eleven past the hour. He would not start at eleven. He asked us to leave the umbrella outside.",
        "We met at a table in the corner. He had moved the salt, twice, before he would sit.",
        "We met in the dugout. He sat in the same place as always. Nobody else was there, but he checked.",
    ],
];

pub(super) const BEGIN_Q: &[&str] = &[
    "How did you start?",
    "What was it like in {home}?",
    "When did you know that you could play?",
];
pub(super) const BEGIN_A: Many = [
    &[
        "We had a barn in {town} with a knot in one board. I threw at that knot till the board gave up.",
        "Daddy tied a ball to a rope and the rope to a tree. I had to give that tree a rest on Sundays.",
        "I ran away from a bull in {town} one time, and a scout happened to be sitting on the fence.",
    ],
    &[
        "My brother needed somebody to stand in the way of the ball. That was me.",
        "They were short a man. They're always short a man.",
        "I didn't start. I got pushed. Same with everything.",
    ],
    &[
        "In {town} there were two things to do, and the other one closed.",
        "I went to a tryout to meet a girl. I got the contract. Her brother got the girl's sister. It's a long story.",
        "My mother said to go outside. Nobody ever told me to come back in.",
    ],
    &[
        "I read a book about it. It was a poor book, but it had diagrams.",
        "In {town} there was a retired surveyor who taught me to see angles. Everything since has been footnotes.",
        "I wished to know why a ball curves. I am still looking into it.",
    ],
    &[
        "I was nine. I hit one over the church in {town}, and the whole street came out to look. I bowed.",
        "There was a talent show in {town}. The other boys sang. I threw a potato through a window two streets away. First prize!",
        "From the crib! Ask my mother! She'll tell you about the rattle!",
    ],
    &[
        "Threw a ball. Liked it.",
        "My brother played.",
        "Church team.",
    ],
    &[
        "My father played catch with me every evening in {town}, however tired he was. I did not know until later how tired he was.",
        "There was an old coach in {town} who bought my first pair of shoes and told everyone that he had found them. I saw the receipt years later.",
        "I carried the bats for the men's team at the mill. They were kinder to me than they needed to be.",
    ],
    &[
        "I found a ball in the grass in {town}, on a Friday, under a ladder. I went around the ladder.",
        "I was born with the cord around my wrist like a glove strap. The midwife told my mother right then.",
        "The number on my first shirt was the number on our house. I never took another.",
    ],
];

const RIVAL_Q: &[&str] = &[
    "Who gave you the most trouble?",
    "Who was the best you ever faced?",
];
const RIVAL_A: Many = [
    &[
        "{rival}. I'd rather milk an angry cow in the dark.",
        "{rival}. He'd smile at you first, too. Never trust a man who's happy at work.",
        "{rival}. I used to pray for rain, and we're Baptists, so I had to ask permission.",
    ],
    &[
        "{rival}. Don't tell him I said so.",
        "{rival}. I hope his roof leaks.",
        "{rival}. No, I don't want to talk about it. You asked, I said.",
    ],
    &[
        "{rival}. I sent him a birthday card every year and asked him to retire.",
        "{rival}. My children thought that was a swear word.",
        "{rival}. I once had him fooled completely. He told me so after he'd won the game.",
    ],
    &[
        "{rival}. I have eleven pages on him, and the last line of each is a question mark.",
        "{rival}. He had no pattern. I spent four years proving that he had no pattern.",
        "I should say {rival}. My notes on him are mostly drawings of a man falling down.",
    ],
    &[
        "They say {rival}. I say the lights were in my eyes.",
        "{rival}? I MADE {rival}! You're welcome!",
        "{rival}. When the two of us met, they should have charged double.",
    ],
    &["{rival}.", "{rival}. He was good.", "{rival}. Easy."],
    &[
        "{rival}, without question, and a finer man off the field you could not meet.",
        "{rival}. He asked after my mother each time we met, and then he beat me. I could not even be angry.",
        "I admired {rival} very much. I should have liked to admire him from another league.",
    ],
    &[
        "{rival}. I tried everything. I tried a rabbit's foot. The rabbit had better luck.",
        "{rival}. He had the same birthday as my dentist.",
        "{rival}. I changed my shoes, my supper and my hotel. He never changed anything. That was the frightening part.",
    ],
];

const BOSS_Q: &[&str] = &["What was {skip} like to play for?"];
const BOSS_A: Many = [
    &[
        "Fair man. Hollered like a train, but he hollered at everybody the same.",
        "He'd chew on a straw. If the straw went to the left side, somebody was going to get bunted over.",
        "He was all right. He'd been poor, and you can tell with a man.",
    ],
    &[
        "He talked. Lord, he talked.",
        "He never once asked how I was. I liked that about him.",
        "I played for him for years, and I still don't know if he knew my first name.",
    ],
    &[
        "He had three signs: bunt, steal and despair.",
        "He believed in rest. He'd rest in the third, the fifth and the seventh.",
        "He said there were no small roles. Then he gave me one.",
    ],
    &[
        "He managed by feel. I offered him figures. He used them to level a table.",
        "He and I disagreed about the bunt. I have written to him since. He has not replied.",
        "A clear thinker, except in the eighth inning.",
    ],
    &[
        "He told me I was the best he ever had. He told everyone that. In my case it was true.",
        "He told me to calm down once. ONCE.",
        "We were like father and son. He grounded me twice.",
    ],
    &["Good.", "He was fair.", "He let me play."],
    &[
        "He once drove all night to sit with a rookie whose father was ill. He never told anyone, and I hope that he will forgive me for telling you.",
        "He tipped his cap to the other side when they beat us. I have tried to live like that.",
        "He wrote to my parents each winter. My mother kept all the letters.",
    ],
    &[
        "He never changed his hat while we were winning. In a good August you did not want to sit next to him.",
        "He'd never let you say the score out loud. I'd have walked through a wall for him.",
        "He kept a chicken bone in his jacket. I never asked, and I'm glad.",
    ],
];

pub(super) const REGRET_Q: &[&str] = &[
    "Would you do anything differently?",
    "What do you still think about at night?",
];
pub(super) const REGRET_A: Many = [
    &[
        "I'd have written home more.",
        "I'd have bought the farm next to ours when it was cheap.",
        "There was a gal in Duluth. I'll leave it there.",
    ],
    &[
        "This interview.",
        "That umpire. I should've said it louder.",
        "I'd have quit smoking sooner and shouting later.",
    ],
    &[
        "I'd have learned the piano. You never see a piano player slide.",
        "I sold my rookie glove for eight dollars. It's worth nine now.",
        "I once ate eleven eggs on a bet. I think about the eleventh.",
    ],
    &[
        "One pitch. I'll not tell you which. I've told it to myself quite enough.",
        "One time in nine I guessed fastball when I ought to have guessed curve. It has a cost. I have worked it out.",
        "I trusted my knee. It was never a reliable source.",
    ],
    &[
        "I'd have asked for more. More money, more lights, more me.",
        "I should have bowed LONGER.",
        "I turned down a picture once. They gave the part to a horse, and the horse got wonderful notices.",
    ],
    &["A few pitches.", "No.", "A ground ball. A long time ago."],
    &[
        "I was short with a young autograph hunter once. I looked for him for years to say that I was sorry.",
        "I never told my first catcher how much of it was him. I am telling him now, if you will print it: Thank you, Ray.",
        "I missed two birthdays that I cannot get back. The games I missed, I do not remember.",
    ],
    &[
        "I once pitched with a new pair of laces. Never again. I'll take that one with me.",
        "I let a man wear my cap. One inning. You can look up what happened to that season.",
        "I said 'we've got this' out loud. Never say it out loud.",
    ],
];

pub(super) const NOW_Q: &[&str] = &[
    "What would you tell a boy who wants to play?",
    "Any advice for the young ones?",
];
pub(super) const NOW_A: Many = [
    &[
        "Be nice to your mama and hit the ball where it's pitched.",
        "Drink your milk, and don't believe a thing they say about you, good or bad.",
        "If it ain't fun, you're holding it wrong.",
    ],
    &[
        "Learn a trade.",
        "Stop posing.",
        "Show up early. Shut up. Repeat.",
    ],
    &[
        "Marry somebody who thinks you're funny. The rest is only running.",
        "Never slide into anything you haven't been introduced to.",
        "If you can't be good, be early. If you can't be early, bring doughnuts.",
    ],
    &[
        "Keep a notebook. In ten years it will be the only one in the room that tells you the truth.",
        "Ask 'why' until someone throws you out of the room. Then ask through the door.",
        "Fail carefully, and write down how.",
    ],
    &[
        "Practice your swing for an hour and your signature for two!",
        "Smile! They can hear it on the radio!",
        "Get a nickname before they give you one.",
    ],
    &["Play catch.", "Run it out.", "Listen."],
    &[
        "Thank the clubhouse man by his name. You will be a better ballplayer for it, though I cannot say how.",
        "Lose well. You will need it more often than the other thing.",
        "Write to your old coach. He is wondering how you are.",
    ],
    &[
        "Never step on the line. I don't care who tells you it's nonsense. Step over it.",
        "Find one thing that works and never, ever tell anyone what it is.",
        "Be kind to cats.",
    ],
];

/// The last words of an answer about something real, so that the same facts sound different.
const TAILS: Many = [
    &["That's about the size of it.", "Lord willing.", "Anyhow."],
    &["Next.", "There. Happy?", "You can stop writing now."],
    &[
        "You can laugh. I did, about a week later.",
        "I'll be here all week. We've got a home stand.",
        "Don't tell my wife I said that. She was there.",
    ],
    &[
        "Those are the facts, at any rate.",
        "I could show you the page.",
        "I have simplified somewhat.",
    ],
    &[
        "Put that in big letters.",
        "And the crowd goes WILD.",
        "You're welcome.",
    ],
    &["That's all.", "So.", "Yes."],
    &[
        "I hope that answers you.",
        "Thank you for asking it kindly.",
        "But I am going on too long.",
    ],
    &[
        "It was a full moon, by the way. Look it up.",
        "I knocked on wood just now. You didn't hear it.",
        "Same day as my aunt's birthday, too.",
    ],
];

const FAN_Q: [(&str, Ways); 3] = [
    (
        "How long have you had that seat?",
        [
            "Since my daddy brought me. He had it before me, and he's still got the good cushion.",
            "Long enough to see everything get worse.",
            "Longer than the shortstop has had his job. I've made fewer errors, too.",
            "I can give you the date and the attendance.",
            "The seat? Honey, the seat has ME.",
            "A while.",
            "Many years now. The people around me have become my family. I've been to four of their weddings.",
            "Row 13. Nobody else wanted it. That's exactly why.",
        ],
    ),
    (
        "Have you ever thought of giving up on them?",
        [
            "You don't sell the dog because it lost a race.",
            "Every night. Then they play again.",
            "I tried. I took up fishing. The fish were in last place, too.",
            "I have considered it in every season, and each time the evidence was good. I went anyway.",
            "And deprive them of me?",
            "No.",
            "One does not give up on people because they are having a hard time.",
            "I stayed home once and they lost by eleven. It's a responsibility.",
        ],
    ),
    (
        "What do the players say to you?",
        [
            "Mostly they say 'morning.' That suits me.",
            "They ask me to stop. I won't.",
            "One of them asked me to teach him the words I'd used.",
            "The center fielder asks me where to play certain hitters. I'm right about six times in ten.",
            "They ask for MY autograph.",
            "One of them waved. In June.",
            "They are very polite boys. I bake for the infield.",
            "The catcher comes and touches my hat before a big game. I've never told anyone that.",
        ],
    ),
];

/// What this one of the eight says; two people who talk alike seldom say the same.
pub(super) fn one(ways: &Many, voice: u8, who: PersonId) -> &'static str {
    let from = ways[voice as usize % 8];
    from[who as usize / 3 % from.len()]
}

/// A quarrel, told by one of the two.
fn ours(s: &str) -> String {
    s.replace("the other's mother", "my mother")
        .replace("them", "us")
}

struct Asker<'h> {
    h: &'h History,
    t: Talk,
    lines: Vec<(String, String)>,
    tail: bool,
}

impl Asker<'_> {
    fn ask(&mut self, q: impl Into<String>, a: impl Into<String>) {
        self.lines.push((q.into(), a.into()));
    }

    fn man(&self) -> &Person {
        &self.h.people[self.t.who as usize]
    }

    /// Facts, and once in an interview the man's own way to end an answer.
    fn told(&mut self, q: impl Into<String>, a: String) {
        let voice = self.man().voice as usize % 8;
        let a = if self.tail {
            a
        } else {
            format!("{a} {}", one(&TAILS, voice as u8, self.t.who / 5))
        };
        self.tail = true;
        self.ask(q, a);
    }

    /// One of the eight ways, with the names put in.
    fn way(&mut self, q: &str, ways: &Many, rival: &str, skip: &str) {
        let p = self.man();
        let put = |s: &str| {
            s.replace("{home}", &p.home)
                .replace("{town}", p.home.split(',').next().unwrap_or(&p.home))
                .replace("{rival}", rival)
                .replace("{skip}", skip)
        };
        let (q, a) = (put(q), put(one(ways, p.voice, self.t.who)));
        self.ask(q, a);
    }

    fn name(&self, id: PersonId) -> String {
        person(self.h, id)
    }
}

/// Every event before the interview that names him, newest last.
fn past(h: &History, t: Talk) -> Vec<EventId> {
    let until = t.about.map_or(h.events.len(), |e| e as usize);
    (0..until)
        .filter(|i| h.events[*i].y < t.y && h.events[*i].who.contains(&t.who))
        .map(|i| i as EventId)
        .collect()
}

/// The strongest man of the other kind in his years, from another club.
fn rival(h: &History, id: PersonId) -> Option<PersonId> {
    let p = &h.people[id as usize];
    let (from, to, home) = (p.first()?, p.last()?, p.main_club()?);
    let best = |o: &Person| {
        o.lines
            .iter()
            .filter(|l| (from..=to).contains(&l.0) && l.1 != home)
            .map(|l| l.3 as i32)
            .sum::<i32>()
    };
    (0..h.people.len() as PersonId)
        .filter(|o| {
            *o != id
                && !h.people[*o as usize].lines.is_empty()
                && h.people[*o as usize].is_pitcher() != p.is_pitcher()
        })
        .map(|o| (best(&h.people[o as usize]), o))
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|x| x.1)
}

pub(super) fn interview(h: &History, i: usize) -> Option<Interview> {
    let t = *h.talks.get(i)?;
    let p = &h.people[t.who as usize];
    let about = &h.events[t.about? as usize];
    let (city, _) = h.club_name(t.club, t.y);
    let mut on = Asker {
        h,
        t,
        lines: Vec::new(),
        tail: false,
    };
    let title;
    if p.role.is_none() {
        title = fan_or_owner(&mut on, about);
    } else {
        title = opening(&mut on, about);
        let skip = h
            .holder(Job::Manager, p.main_club()?, p.last()?)
            .map_or("the old man".into(), |m| person(h, m));
        let rival = rival(h, t.who).map_or("Everybody".into(), |r| person(h, r));
        let k = i + t.who as usize;
        on.way(BEGIN_Q[k % BEGIN_Q.len()], &BEGIN_A, &rival, &skip);
        for e in past(h, t) {
            follow_up(&mut on, e, about.k);
        }
        if let Some(n) = p.nick {
            let (_, why) = words::NICKNAMES[n as usize];
            on.told(
                format!("Why do they call you {}?", short(p)),
                format!(
                    "They say {why}. {}",
                    [
                        "That's my cousin's version.",
                        "It's true, except for the parts that aren't.",
                        "I've stopped fighting it."
                    ][k % 3]
                ),
            );
        }
        let more: [(&[&str], &Many); 4] = [
            (RIVAL_Q, &RIVAL_A),
            (BOSS_Q, &BOSS_A),
            (REGRET_Q, &REGRET_A),
            (NOW_Q, &NOW_A),
        ];
        // Two of the four, and always one of the last two at the end.
        for j in [k % 2, 2 + (k / 2) % 2] {
            on.way(more[j].0[k % more[j].0.len()], more[j].1, &rival, &skip);
        }
    }
    let scene = if p.role.is_none() {
        format!(
            "We met in {}, in {}, an hour before the first pitch.",
            h.park(t.club, t.y).name,
            city
        )
    } else {
        one(&SCENES, p.voice, t.who / 2).replace("{home}", &p.home)
    };
    // The opening, the end, and at most four in between.
    let n = on.lines.len();
    if n > 8 {
        let cut: Vec<_> = on.lines.drain(4..n - 4).collect();
        drop(cut);
    }
    Some(Interview {
        title,
        from: format!(
            "The {city} {}, {}, {}",
            h.paper(t.club, t.y),
            date(about),
            t.y
        ),
        scene,
        lines: on.lines,
    })
}

fn fan_or_owner(on: &mut Asker, about: &Event) -> String {
    let p = on.man().clone();
    let city = on.h.club_name(on.t.club, on.t.y).0.to_string();
    if about.k == Kind::Fan {
        on.ask(
            format!("You are the fan who {}. Why?", about.s[0]),
            [
                "Somebody ought to.",
                "Why not?",
                "The doctor told me to find a hobby.",
                "It began as an experiment.",
                "Because the people demand it!",
                "I like it.",
                "It seemed a small thing to do for them.",
                "They were winning when I started.",
            ][p.voice as usize % 8],
        );
        for (q, ways) in FAN_Q {
            on.ask(q, ways[p.voice as usize % 8]);
        }
        // The best and the worst that they have seen.
        let (c, y) = (on.t.club, on.t.y);
        if let Some(t) =
            on.h.titles(c)
                .into_iter()
                .rfind(|t| *t <= y && *t >= p.born + 8)
        {
            on.ask(
                "What was the best day?",
                format!("{}. You know why. I still have the ticket.", year(t)),
            );
        } else {
            on.ask(
                "What was the best day?",
                "It has not come yet. I would like to be here for it.",
            );
        }
        let goat =
            on.h.events
                .iter()
                .rfind(|e| e.k == Kind::Goat && e.clubs[0] == c && e.y <= y && e.y >= p.born + 8);
        if let Some(g) = goat {
            on.ask(
                "And the worst?",
                format!(
                    "{}. I do not say his name. My sister says it: {}.",
                    year(g.y),
                    on.name(g.who[0])
                ),
            );
        }
        return format!("The Loudest Seat in {city}: A Talk with {}", p.name());
    }
    on.ask(
        "What happened?",
        "I'll let the lawyers say it. They charge by the word.",
    );
    on.ask(
        "And next year?",
        "We'll win. I say it every year. One year I'll be right.",
    );
    format!("A Talk with {}", p.name())
}

/// The first two questions, on the news of the day, and the title of the piece.
fn opening(on: &mut Asker, e: &Event) -> String {
    use Kind::*;
    let h = on.h;
    let p = on.man().clone();
    let v = p.voice as usize % 8;
    let mine = e.who.first() == Some(&on.t.who);
    let other = e
        .who
        .get(1)
        .copied()
        .map(|o| person(h, o))
        .unwrap_or_default();
    let team = |i: usize| e.clubs.get(i).map_or(String::new(), |c| club(h, *c, e.y));
    let n = |i: usize| e.n.get(i).copied().unwrap_or(0);
    let q = |mood| super::press::quote(mood, p.voice, on.t.who as usize);
    use super::press::Mood;
    match e.k {
        HallClass => {
            on.ask(
                "You are in the Hall of Fame. How does it feel?",
                q(Mood::Honor),
            );
            let ballots = p.hall.map_or(1, |x| x.2);
            if ballots > 2 {
                on.told(format!("It took {} ballots.", number(ballots as i32)), "I had a speech ready the first year. By now I've crossed out most of the names in it.".into());
            } else {
                on.told(
                    "What will the plaque say?",
                    format!(
                        "The numbers, I suppose. {}. It won't say how much my back hurt.",
                        tell::capital(&tell::career_line(&p))
                    ),
                );
            }
            format!(
                "{} on the Long Road to {}",
                p.name(),
                h.hall_town.split(',').next().unwrap_or_default()
            )
        }
        Feud => {
            let who = if mine {
                other.clone()
            } else {
                person(h, e.who[0])
            };
            on.ask(format!("What is it between you and {who}?"), q(Mood::Feud));
            on.told(
                "But what started it?",
                format!(
                    "It was {}. {}",
                    ours(&e.s[0]),
                    [
                        "People say it's a small thing. It was not a small thing.",
                        "That was only the last straw. I could tell you about the other straws.",
                        "You had to be there. I was there. I was right."
                    ][on.t.who as usize % 3]
                ),
            );
            on.ask(
                "Would you shake his hand?",
                [
                    "If he washed it.",
                    "No. Next.",
                    "I'd shake a snake first. I've done it. Nice snake.",
                    "Under what conditions? I would want them written down.",
                    "On a stage. With a band. Yes.",
                    "He'd have to be there.",
                    "If he offered it, of course. He will not.",
                    "Not on a Tuesday.",
                ][v],
            );
            format!("{} Has His Say", p.name())
        }
        MadeUp => {
            on.ask(
                format!(
                    "After {} years, you shook hands with {other}. Why now?",
                    n(0)
                ),
                [
                    "We're old. Being mad takes wind.",
                    "He got tired. I outlasted him.",
                    "I'd forgotten his face, and when I saw it I remembered it wasn't so bad.",
                    "I went over the matter again and found an error. It was mine.",
                    "The crowd was right there! You don't waste a crowd.",
                    "It was time.",
                    "I should have done it thirty years ago. I am ashamed that I did not.",
                    "I dreamed that he waved.",
                ][v],
            );
            on.told(
                "What did he say to you?",
                "He said, 'You got old.' I said, 'You got fat.' It was the best talk we ever had."
                    .into(),
            );
            format!("{}: 'It Was Time'", p.name())
        }
        Goat => {
            let (what, how) = match e.s[0].as_str() {
                "grounder" => (
                    "the ground ball",
                    "It was a routine ground ball. I'd had ten thousand of them. It stayed down.",
                ),
                "fly" => (
                    "the fly ball",
                    "I had it. Then I had the sun. Then I had neither.",
                ),
                "throw" => (
                    "the throw",
                    "It felt good leaving my hand. That's what I can't get past.",
                ),
                "base" => (
                    "second base",
                    "I was looking at the ball, and I was already celebrating. My foot went over the bag. Over it.",
                ),
                "bag" => (
                    "first base",
                    "I stood there and watched, like someone with a ticket.",
                ),
                _ => ("the last pitch", "I wanted it low. It wanted to be famous."),
            };
            on.ask(format!("We have to ask about {what}."), q(Mood::Trouble));
            on.told("Take us through it.", how.into());
            on.ask("What did your teammates say?", format!("Nothing. {} sat down next to me and untied his shoes, very slowly, until everybody else had gone.", teammate(h, on.t.who, e.y).map_or("The catcher".into(), |x| person(h, x))));
            format!("{} Talks About the Play", p.name())
        }
        Redemption => {
            on.ask("They blamed you for years. Now this.", q(Mood::Win));
            let old = e.why.map(|w| h.events[w as usize].y);
            on.told("Did you think about the old mistake?", old.map_or("Every day.".into(), |y| format!("{}? Every day. There was a man who mailed me a photograph of it each Christmas. I hope he bought a paper this morning.", year(y))));
            format!("The Second October of {}", p.name())
        }
        Scandal => {
            on.ask("Did you do it?", if e.s[0] == "gambling" {
                "No. I'll say it slowly, for the ones in the back. No."
            } else {
                ["Define 'do.' I'm from the country.", "Everybody does it. I'm the one who got looked at.", "On the advice of my barber, I say nothing.", "The substance was present. How it came to be present is a separate question.", "Did I do it? I did it BEAUTIFULLY.", "Yes.", "I did, and I am sorry for it.", "Something made me do it. It was a Thursday."][v]
            });
            on.told("What did the commissioner tell you?", match h.events[..].iter().rfind(|x| x.k == Commissioner && x.y <= e.y).map(|x| x.who[0]) {
                Some(c) => format!("{} looked at me for a long time and asked whether my mother knew. She did not. She does now.", person(h, c)),
                None => "He asked if my mother knew. She does now.".into(),
            });
            format!("{} Answers the Charges", p.name())
        }
        Record => {
            let what = world::MARKS[n(0) as usize].3;
            on.ask(
                format!("{} {what}. Nobody has ever had more in a season.", n(1)),
                q(Mood::Feat),
            );
            on.told(format!("You broke the record of {other}."), format!("I grew up on that number. {}. I used to write it on my schoolbooks. I almost felt bad. Almost.", n(2)));
            format!("The Man Who Hit {}", n(1)).replace(
                "Hit",
                if p.is_pitcher() || what == "stolen bases" {
                    "Reached"
                } else {
                    "Hit"
                },
            )
        }
        NoHitter => {
            on.ask(format!("No hits for the {}. When did you know?", team(1)), ["When my catcher quit talking to me. He never quits.", "When it was over. Not before.", "In the sixth I looked up at the board and thought it was broken.", "In the seventh the odds were still five to one against me.", "Before breakfast.", "Ninth.", "When all the fellows moved to the other end of the bench. I thought that I had offended someone.", "When I counted the pigeons on the roof. Nine."][v]);
            on.told(
                "What did you throw them?",
                format!(
                    "{} I struck out {} and walked {}, and {}",
                    [
                        "Everything.",
                        "The same as always. That's what bothers me.",
                        "Fastballs, mostly. My catcher got brave."
                    ][on.t.who as usize % 3],
                    number(n(0)),
                    number(n(1)),
                    [
                        "the other ones all hit it at somebody. You need good friends.",
                        "the center fielder did the rest. I owe him a car.",
                        "I still don't know how that last one stayed in the park."
                    ][on.t.who as usize / 3 % 3]
                ),
            );
            format!("Nine Innings with {}", p.name())
        }
        Hit400 => {
            on.ask(format!("You hit .{}. How?", n(0)), q(Mood::Feat));
            on.told(
                "Your manager offered you the last day off.",
                "I thought about it. Then I thought about explaining it to my grandchildren."
                    .into(),
            );
            format!("{} and the Magic Number", p.name())
        }
        CurseBroken => {
            on.ask(format!("{} is dead. Did you ever believe in it?", tell::capital(&e.s[0])), ["My aunt did, and she's no fool.", "No. And I never said its name in the clubhouse. That's not the same as believing.", "Believe in it? I'd been paying rent to it.", "Of course not. I did keep a list of the incidents.", "Curses need a hero. Here I am.", "A little.", "Not I. But I saw what it did to the older people here, and I am glad for them.", "Believe? I could smell it. It smelled like a wet dog."][v]);
            on.told(
                "What happens in the city tonight?",
                format!("I hope they sleep. They've waited {} years.", number(n(0))),
            );
            format!("The Man Who Buried {}", e.s[0])
        }
        Title => {
            on.ask(
                format!("You beat the {}, and you were the hero.", team(1)),
                q(Mood::Win),
            );
            on.told(
                "What will you do with the winner's share?",
                "Pay for the windows. I live over a shop, and my friends came home with me.".into(),
            );
            format!("The Morning After with {}", p.name())
        }
        Retirement => {
            on.ask(format!("{} seasons. Why now?", tell::capital(&number(n(0)))), ["Got up one morning and my knee had an opinion.", "Because I wanted to stop on a day when nobody asked me to.", "I went to steal second and the ground crew passed me.", "The numbers told me two years ago. I didn't care for their tone.", "Always leave them wanting more!", "I was done.", "There is a boy on the bench who is ready. It would be rude to keep him waiting.", "My lucky shirt fell apart in the wash. I can read a sign."][v]);
            on.told("What will you miss?", "The noise. Not the cheering. The noise before a game, when the seats are empty and somebody is hitting.".into());
            format!("Last Call with {}", p.name())
        }
        Fired => {
            on.ask(format!("The {} let you go.", team(0)), q(Mood::Loss));
            on.told(format!("What did {other} say to you?"), format!("That it was a hard decision. We lost {}. I could have made it for him in June.", n(1)));
            format!("{} Packs His Bag", p.name())
        }
        _ => {
            on.ask("What happened out there?", q(Mood::Odd));
            format!("A Talk with {}", p.name())
        }
    }
}

/// The best other player of his club in that year.
fn teammate(h: &History, id: PersonId, y: u16) -> Option<PersonId> {
    let c = h.people[id as usize].club_in(y)?;
    (0..h.people.len() as PersonId)
        .filter(|o| *o != id)
        .filter_map(|o| {
            h.people[o as usize]
                .lines
                .iter()
                .find(|l| l.0 == y && l.1 == c)
                .map(|l| (l.3, o))
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|x| x.1)
}

/// Something from his past, if a reporter would ask about it.
fn follow_up(on: &mut Asker, id: EventId, news: Kind) {
    use Kind::*;
    let h = on.h;
    let e = &h.events[id as usize];
    if e.k == news || (e.k == Feud && news == MadeUp) {
        return;
    }
    let mine = e.who.first() == Some(&on.t.who);
    let other = |i: usize| person(h, e.who[i]);
    match e.k {
        Feud => {
            let who = other(usize::from(mine));
            on.told(format!("Are you and {who} speaking yet?"), format!("Since {}? You'd have to ask him. I wouldn't know, would I?", year(e.y)));
        }
        Trade if mine => on.told(
            format!("In {} you left the {}.", e.y, club(h, e.clubs[0], e.y)),
            match e.n[0] {
                0 => "One of us had to go. They kept the one with the cheaper contract.".into(),
                1 => "They sold me like a used car. The new roof on the ballpark? That's me.".into(),
                2 => "I asked for a fair wage. They gave me a train ticket.".into(),
                _ => "I had eleven good reasons. Ten of them were dollars.".into(),
            },
        ),
        Goat if mine => on.told(format!("People still ask you about {}.", e.y), "They do. I tell them the sun was in their eyes, too.".into()),
        Title if mine => on.told(format!("Tell us about {}.", year(e.y)), format!("We beat the {}. I've told it so often that I'm better in it every year.", club(h, e.clubs[1], e.y))),
        NoHitter if mine => on.told(format!("Do you remember your no-hitter against the {}?", club(h, e.clubs[1], e.y)), format!("{}. I remember the last out and what I had for supper. Nothing in between.", tell::capital(&date(e)))),
        Injury if mine => on.told(format!("Is it true that you {}?", e.s[0]), "I've asked the club to stop telling people that.".into()),
        Habit if mine => on.told(format!("There is a story that you {}.", e.s[0]), "Did we win? Then leave it alone.".into()),
        RelicMade if mine => {
            let r = e.n[0] as usize;
            on.told(format!("Tell us about {}.", relic(h, r)), format!("It's a {}. I know it's a {}. But I've talked to it for years, and it has never once said anything stupid. Can you say that?", h.relics[r].what, h.relics[r].what));
        }
        RelicLost if mine => on.told(format!("Did you ever find out what became of {}?", relic(h, e.n[0] as usize)), "No. I still look in pawnshop windows.".into()),
        Kin if mine && e.n[0] == 0 => on.told(format!("Your father is {}. Was that hard?", other(1)), "He came to every game and never told me one thing I did wrong. That's how I knew he'd seen it.".into()),
        Kin if mine => on.told(format!("Who is better, you or {}?", other(1)), "He is. Print that. He'll frame it, and then he'll owe me.".into()),
        Scandal if mine => on.told(format!("You sat out {} games in {}.", e.n[0], e.y), "I did. I caught up on my reading.".into()),
        Snub if mine => on.told(format!("The writers turned you down in {}.", e.y), format!("{} percent. I know the number better than my own telephone.", tell::tenths(e.n[0]))),
        Service if mine => on.told("You went to the service in the middle of it all.", format!("In {}. Better men than me went, and some of them are still there. I don't talk about the hits I missed.", year(e.y))),
        Mentor if !mine => on.told("Who helped you when you came up?", format!("{}. He showed me where to stand, what to tip, and when to keep my mouth shut. I learned two of the three.", other(0))),
        CalledShot => {
            let a = if mine { "I had an itchy finger. That's my story, and I've got it notarized." } else { "He was asking for time. I'll say it till I die. He was asking for TIME." };
            on.told(format!("Did {} really point?", if mine { "you".to_string() } else { other(0) }), a.into());
        }
        Milestone if mine => {
            let (_, _, _, what) = world::MILESTONES[e.n[0] as usize];
            on.told(format!("{} career {what}. Did you count?", comma(e.n[1])), format!("Everybody counts. The ones who say they don't are {} off.", number(1 + (id % 3) as i32)));
        }
        Prank if mine => on.told(format!("Is it true that somebody {}?", e.s[0]), format!("Terrible business. {} ought to be ashamed of himself.", other(1))),
        _ => {}
    }
}

/// The interviews that somebody gave.
pub(super) fn talked(h: &History, id: PersonId) -> Vec<usize> {
    h.talks
        .iter()
        .enumerate()
        .filter(|(_, t)| t.who == id)
        .map(|(i, _)| i)
        .collect()
}
