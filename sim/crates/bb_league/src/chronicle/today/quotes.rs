//! What men say to a reporter after a game of a played season, by how they talk: country boy,
//! grump, joker, professor, showman, quiet man, gentleman, believer in signs. A quote may not
//! claim anything about the game, the month or the table: nobody checks a joke, but everybody
//! checks a score.

use super::super::press::{self, Mood};
use super::super::talk::Many;

/// What a quote is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Talk {
    /// A good day for the man who speaks: with the bat, or as a pitcher.
    Feat,
    /// A good day for his club.
    Day,
    /// The last game of the year, and he won it.
    Title,
    Down,
    Moved,
    /// An award of the season.
    Prize,
    /// The Hall of Fame.
    Hall,
}

const BAT: Many = [
    &[
        "I had a good breakfast. I'd put that first.",
        "Ball looked as big as a pumpkin.",
        "Shoot, I was only trying not to embarrass my mama.",
        "My uncle says he taught me that. He taught me to fish.",
        "I swung like I was late for supper.",
        "I don't aim it. I just get out of its way once it's going.",
    ],
    &[
        "I've had better days. Nobody wrote about them.",
        "It counts for one game. We play again tomorrow.",
        "Nobody asks me anything when I strike out. I miss that.",
        "I hit the ball. That's the job. Next question.",
        "The bat's fine. My back isn't.",
        "Write down whatever you like. You've got a pencil.",
    ],
    &[
        "I closed my eyes. I recommend it.",
        "I'd like to say it was skill. So I will. It was skill.",
        "I'd like to do it again tomorrow, but I've got a dentist.",
        "I asked for the ball. They told me it was evidence.",
        "I borrowed the bat. Please don't tell the fellow I borrowed it from.",
        "My mother-in-law was watching. Fear is a wonderful coach.",
    ],
    &[
        "One good day proves nothing. I admit that it was a pleasant one.",
        "Statistically it was unlikely. I try not to tell the ball that.",
        "I changed one thing last week. I will not tell you which.",
        "The bat is round and the ball is round. It is a wonder that it ever works.",
        "I had a theory about him. It is a little less of a theory now.",
        "I shall write it down tonight, before I begin to improve it.",
    ],
    &[
        "Did you get my good side? They're both my good side.",
        "Somewhere a boy will pretend to be me tonight. Lucky boy.",
        "I told my barber this would happen! Ask my barber!",
        "If you missed it, don't worry. I'll be describing it all year.",
        "The people paid for a show, and I am a generous man!",
        "Put me on the front page! Put me on the back page, too!",
    ],
    &[
        "It went well.",
        "Felt right.",
        "I'd like to see my kids now.",
        "Good bat.",
        "I got a pitch. That's all.",
        "Yes.",
    ],
    &[
        "I had eight other men out there. Kindly print their names, too.",
        "One is grateful, and a little embarrassed.",
        "It would be wrong to enjoy it too much. I am trying not to.",
        "He is a fine pitcher. I expect that he will have his turn.",
        "Our bat boy picked that one out for me. The credit is his.",
        "My old coach will read this. Good evening, Coach.",
    ],
    &[
        "I'm not washing these socks. You can print that.",
        "I ate chicken. I'll be eating chicken till I die.",
        "My grandmother lit a candle. She won't say what for.",
        "The bat talked to me this morning. I don't mean that in a funny way.",
        "I found a nickel by the on-deck circle. Heads up.",
        "I sat in the same chair, on the same side. You see how it works.",
    ],
];

const ARM: Many = [
    &[
        "I just reared back and let the good Lord sort it out.",
        "My arm felt like a gate that somebody finally oiled.",
        "It beats baling hay. Not by much, on some days. By a lot today.",
        "I threw rocks at a fence post for ten years. The post never swung.",
        "I had a good breakfast. I'd put that first.",
        "Mama says I looked skinny out there. She says it every time.",
    ],
    &[
        "My shoulder hurts. Put that in.",
        "They swung. I didn't make them.",
        "It counts for one game. We play again tomorrow.",
        "You want to talk to somebody, talk to the catcher. He likes it.",
        "I threw the ball. They paid me to. We're even.",
        "I've been good before. You were at lunch.",
    ],
    &[
        "I told the ball where to go. It's the only thing in my life that listens.",
        "The secret is to look as if you know what you're doing. I practice in the mirror.",
        "I'd like to say it was skill. So I will. It was skill.",
        "I kept hoping they'd get tired of it. They're very polite.",
        "I asked for a day off tomorrow. They said pitchers already have four.",
        "My slider's been taking night classes.",
    ],
    &[
        "A pitch is a question. One tries not to ask the same one twice.",
        "I had noticed something in their feet. I'll keep it to myself.",
        "Statistically it was unlikely. I try not to tell the ball that.",
        "I made two mistakes. I shall be thinking about both of them until Friday.",
        "The hitter guesses, and I guess what he guesses. It is a very quiet argument.",
        "I would throw the same game again, with one comma in a different place.",
    ],
    &[
        "I was a painting! They should hang me in a museum!",
        "Did you hear them? They were saying my name! Some of them were!",
        "I could have gone twenty! Bring me the next club!",
        "Somewhere a boy is throwing a ball at a wall and calling himself me. Lucky wall.",
        "I told my barber this would happen! Ask my barber!",
        "They don't pay to see the mound! They pay to see who's on it!",
    ],
    &[
        "The catcher did most of it.",
        "It went well.",
        "Low. Mostly low.",
        "I'd like some ice now.",
        "They're a good club.",
        "Threw strikes.",
    ],
    &[
        "The fielders did the running. I only stood in the middle.",
        "I should like to thank the man who takes care of the mound. It was a lovely mound.",
        "One is grateful, and a little embarrassed.",
        "Those are fine hitters. I was glad to be done with them.",
        "The catcher asked for the right thing all day. I only had to do as I was told.",
        "It would be wrong to enjoy it too much. I am trying not to.",
    ],
    &[
        "I found a penny on the mound. Heads up.",
        "I never step on the line. You'd be surprised how many people just step on it.",
        "I ate chicken. I'll be eating chicken till I die.",
        "I talked to the ball. It was in a good mood.",
        "I'm not washing this cap. You can print that.",
        "There was a cat behind home plate before the game. A gray one. Gray is good.",
    ],
];

const DAY: Many = [
    &[
        "It's a good bunch. I'd let any one of them drive my truck.",
        "We just kept after it, like a dog with a screen door.",
        "Sure beats losing. I've tried both.",
        "I'm fixing to eat a whole pie.",
        "You keep the porch light on, and sooner or later somebody comes home.",
        "Coach said go get them, so we went and got them.",
    ],
    &[
        "About time. My feet hurt.",
        "Don't hug me.",
        "Now can I go home?",
        "It took too long. It always takes too long.",
        "One. We won one. Sit down.",
        "Somebody in there is singing. Make him stop.",
    ],
    &[
        "I'd like to thank the other team for coming.",
        "My wife can stop pretending that she watched.",
        "We had a plan. Then we lost it, and things picked up.",
        "I played my best position today: near somebody better.",
        "They've promised us dessert. It may be a trick.",
        "I'd shake your hand, but there's pine tar on mine, and then we'd be engaged.",
    ],
    &[
        "We were the better club by a margin of about one pitch.",
        "I should like to see it again, slowly, with a pencil.",
        "It looks simple afterward. That is what afterward is for.",
        "Nine men had nine different plans, and for once they were the same plan.",
        "I have a chart. It does not explain it either.",
        "A ball game is a long sentence. We happened to have the last word.",
    ],
    &[
        "You saw it! Everybody saw it! Tell the ones who didn't!",
        "They'll name a sandwich after me by Friday!",
        "This club has a star! Several! I am being kind to the others!",
        "Play the music! Whose job is the music?",
        "Tell the people that I waved to each of them personally!",
        "What a day to be me!",
    ],
    &[
        "It's good.",
        "I'm just going to sit here a while.",
        "We won.",
        "My dad was here.",
        "Good club.",
        "Long day. Nice one.",
    ],
    &[
        "The other fellows played very well. I hope that you will say so.",
        "I should like to thank the grounds crew. Nobody ever does.",
        "You must excuse me. I have to go and telephone my mother.",
        "It was a pleasure to be there, and I had a very good view.",
        "Every man on the bench helped. Some of them helped by sitting still, which is hard.",
        "Please don't make too much of my part. My wife will read it aloud.",
    ],
    &[
        "I put my left shoe on first. That's all I'll tell you.",
        "Same socks since we started winning. Don't stand too close.",
        "The usher in section 4 winked at me. She never winks.",
        "The clock in there stopped at seven. We are leaving it at seven.",
        "I knew it on the bus. Every light was green.",
        "Nobody touched the bat rack. That was the whole trick.",
    ],
];

const TITLE: Many = [
    &[
        "Back home they'll ring the feed-store bell till it cracks.",
        "I'm fixing to sleep till planting time.",
        "I called my dad. Neither one of us could think of a word, so we just stayed on the line.",
    ],
    &[
        "About time. My feet hurt.",
        "Don't hug me. All right. One.",
        "Now can I go home?",
    ],
    &[
        "The champagne's in my ears. Write bigger.",
        "I promised to shave my head. I have never been so happy about a bad idea.",
        "I'd like to thank the other team for coming.",
    ],
    &[
        "Given enough years, this was bound to happen. I am glad that it was ours.",
        "I have read about this feeling. The books are not very good.",
        "Somebody has to be last to play. I had not expected to like it so much.",
    ],
    &[
        "Tell the mayor to clear a street! Two streets!",
        "You saw it! Everybody saw it! Tell the ones who didn't!",
        "I shall need a taller hat!",
    ],
    &[
        "I don't have anything to say. I'm just going to sit here a while.",
        "We won.",
        "My dad was here.",
    ],
    &[
        "I keep thinking of the fellows who played here before and never had this.",
        "You must excuse me. I have to go and find my mother.",
        "Please print the names of the clubhouse men. I have written them down for you.",
    ],
    &[
        "I knew when I saw the moon come up over third base.",
        "I can finally wash these socks. I may not.",
        "I did everything in the same order all year. Everything. My wife is a patient woman.",
    ],
];

const DOWN: Many = [
    &[
        "You plant in the spring, and some years the hail comes.",
        "Some days you're the rooster, and some days you're the fence.",
        "Well, nobody fell down the steps.",
        "I'm going to go look at a field for a while.",
        "We'll get back up on the mule.",
    ],
    &[
        "Write whatever you want. You will anyway.",
        "I've got nothing to say, and that's on the record.",
        "You were there. You saw it. Why ask?",
        "We lost. It's in the paper. It's YOUR paper.",
        "Close the door. From the other side.",
    ],
    &[
        "On the bright side, the bus is air-conditioned.",
        "We're saving our runs for a rainy day.",
        "I thought we looked very good in the warm-ups.",
        "They found a loophole in our plan. It was the ball.",
        "I'd like to report a robbery.",
    ],
    &[
        "The evidence was against us. I would have reached a different finding.",
        "I have six reasons. They all happened after the first pitch.",
        "One learns more from a loss. By now I should be a professor.",
        "I will look at the film. I do not expect that it will change.",
        "It was a sound idea, badly attended.",
    ],
    &[
        "This is not the last act! The curtain's not even down!",
        "They were lucky! I was magnificent! Print both!",
        "Even the great ones have a Tuesday!",
        "I have decided that this one does not count!",
        "The hero always loses a scene in the middle!",
    ],
    &[
        "That's how it goes.",
        "I'd rather not.",
        "They were better.",
        "Tomorrow.",
        "No.",
    ],
    &[
        "They were courteous about it, and that is something.",
        "The other side played a lovely game. I only wish that it had been against somebody else.",
        "I should like to apologize to the lady in the front row. She brought a sign.",
        "I bear nobody any ill will. Ask me again after supper.",
        "We were beaten fairly, and they held the door for us afterward.",
    ],
    &[
        "There was a crow on my car this morning. I knew.",
        "Should never have changed hotels.",
        "Somebody whistled in the clubhouse. I'm not going to say who.",
        "I had to take the other elevator. There you have it.",
        "The number on my key was thirteen. I asked for another key. It was twenty-six.",
    ],
];

const PRIZE: Many = [
    &[
        "Not bad for a fella who couldn't milk straight.",
        "I'll put it on the shelf by the good plates. Mama will move it twice a day.",
        "They mailed me a letter. I thought it was the electric company.",
    ],
    &[
        "Took you long enough.",
        "Is there food?",
        "Where do I put it? I live in an apartment.",
    ],
    &[
        "I've told my wife that she has to call me by the full title.",
        "I'd like to thank my knees, who couldn't be here tonight.",
        "I'm told that it can't be returned. I kept the box anyway.",
    ],
    &[
        "It is an odd thing to be voted for. One should try to deserve it afterward.",
        "I have looked at the numbers. I might have voted for somebody else. I am glad that nobody asked me.",
        "I failed several hundred times this year. They are giving me a prize for the rest.",
    ],
    &[
        "Thank you! Thank you! No, please, keep going!",
        "I wrote four speeches. You'll be hearing all four.",
        "One prize! There must be others! Look again!",
    ],
    &[
        "Thank you.",
        "It was a good year.",
        "I'd just like to say thanks to my brother.",
    ],
    &[
        "I played with fine men this year. They made me look well.",
        "There are ten fellows who could sit in this chair. I should like to name them, if you have time.",
        "It belongs to my wife. She did the difficult part.",
    ],
    &[
        "I still have the first penny. It's in my shoe right now.",
        "I knew when the letter came on the ninth. Nine is good.",
        "I touched the door frame on the way in. Old habit. Somebody ought to.",
    ],
];

/// What he says.
pub(super) fn quote(talk: Talk, voice: u8, pitcher: bool, k: usize) -> &'static str {
    let ways = match talk {
        Talk::Moved => return press::quote(Mood::Trade, voice, k),
        Talk::Hall => return press::quote(Mood::Honor, voice, k),
        Talk::Feat if pitcher => &ARM,
        Talk::Feat => &BAT,
        Talk::Day => &DAY,
        Talk::Title => &TITLE,
        Talk::Down => &DOWN,
        Talk::Prize => &PRIZE,
    };
    let mine = ways[voice as usize % 8];
    mine[k % mine.len()]
}

/// How he says it.
pub(super) fn said(voice: u8, k: usize) -> &'static str {
    const WAYS: Many = [
        &[
            "said {}, turning his cap around",
            "said {}, looking for somewhere to put his hands",
            "said {} around a toothpick",
            "said {}, and offered our reporter a peach",
        ],
        &[
            "snapped {}",
            "said {} without looking up",
            "said {}, already in his coat",
            "{} told the wall behind our reporter",
        ],
        &[
            "said {}, and waited for the laugh",
            "said {}, straight-faced",
            "said {}, wearing somebody else's cap",
            "said {}, who had put our reporter's hat in the sink",
        ],
        &[
            "said {}, and looked for his notebook",
            "said {} after some thought",
            "said {}, cleaning his glasses",
            "said {}, and then corrected our spelling",
        ],
        &[
            "shouted {} to nobody in particular",
            "said {}, with both arms out",
            "announced {} from the top of a chair",
            "said {} to the nearest camera",
        ],
        &[
            "said {}. That was the whole interview",
            "{} said, and then nothing more",
            "said {}, and tied his shoes",
            "said {} to the floor",
        ],
        &[
            "said {}, who thanked us for coming",
            "said {}, holding the door for our reporter",
            "said {}, and asked after our reporter's family",
            "said {}, who had stood up to say it",
        ],
        &[
            "said {}, tapping the wood of the door twice",
            "said {}, and turned his chair around once",
            "said {}, with his fingers crossed",
            "said {}, and threw some salt over his shoulder",
        ],
    ];
    let mine = WAYS[voice as usize % 8];
    mine[k % mine.len()]
}
