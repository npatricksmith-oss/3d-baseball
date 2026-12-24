//! The words of the newspapers about played seasons. `{a}` is the man of the story, `{A}` his
//! club and `{B}` the other one; the rest of the words in braces are in [`super::desk`]. A
//! text may say only what the results and the box score can prove. What it makes up happens
//! away from the field.

use super::quotes::Talk;
use super::story::Kind::{self, *};

/// Headlines, lines under them, first paragraphs and last words, and what the quote is about.
pub(super) struct Copy {
    pub heads: &'static [&'static str],
    pub decks: &'static [&'static str],
    pub leads: &'static [&'static str],
    pub ends: &'static [&'static str],
    pub talk: Talk,
}

/// Last words that fit any good day.
const GLAD: &[&str] = &[
    "The clubhouse radio was playing something with a trumpet in it, and nobody asked for it to be turned down.",
    "The man who sells pretzels outside Gate 3 says he knew. He always says he knew.",
    "There is another game soon. There is always another game soon. It is the best thing about this sport, and also the worst.",
    "The bus driver waited an extra ten minutes, and he did not complain about it once.",
    "Supper in {A.c} was late tonight. Nobody minded.",
    "The grounds crew had the last word, as usual, and the last word was a hose.",
    "A boy in the front row asked if they could do it again. His father said that it does not work like that. The boy did not look convinced.",
    "On the way out, a woman was explaining the infield fly rule to a stranger. He seemed grateful. It was not raining.",
    "The night watchman says that the ballpark is never really quiet after a win. It ticks, like a car.",
    "Somewhere a scorekeeper sharpened a pencil and thought well of the world.",
];

/// Last words that fit any bad day.
const SORRY: &[&str] = &[
    "The dog does not know that we lost. Go home and look at the dog.",
    "There is another game soon. We mention it as a comfort, and also as a warning.",
    "The peanuts were good. We are told to end on something positive.",
    "The parking lot was empty in eleven minutes. That is close to the record.",
    "A man in section 8 kept his cap on over his face for the last two innings. He says that he saw enough through the little holes.",
    "The organist went home without playing the last song. We respect that.",
    "Our own mothers have asked us to write something nicer tomorrow. We will if they let us.",
    "The usher said good night to each of us by name. It helped more than you would think.",
    "The scoreboard was switched off early, out of kindness.",
    "The clubhouse man folded forty towels without a word. They were very neatly folded.",
];

pub(super) fn copy(kind: Kind) -> Copy {
    match kind {
        Champion => Copy {
            heads: &[
                "{A.n} Are Champions",
                "The Whole Thing: {A.n} Win It All",
                "{A.c} Can Stop Holding Its Breath",
                "Ring the Bells, {A.c}: {A.n} on Top of the World",
            ],
            decks: &[
                "{B.n} Beaten, {series}, as Season {season} Ends",
                "{a.l} Leads the Way in the Last Game, {s}",
            ],
            leads: &[
                "It is over, and {A.c} may now make as much noise as it likes. The {A} beat the {B}, {s}, and took {cup}, {series}.",
                "They will be telling this one in {A.c} when the rest of us are gone. The {A} are champions of Season {season}. They finished the {B}, {s}, and won {cup}, {series}.",
                "In April {clubs} clubs began. One of them is still smiling. The {A} beat the {B}, {s}, to win {cup}, {series}.",
            ],
            ends: &[
                "The parade starts at noon. If you need to ask where, you are not from {A.c}.",
                "Schools in {A.c} will open late. The teachers asked for it first.",
                "Someone has already put a cap on the statue outside City Hall. The mayor says to leave it there.",
            ],
            talk: Talk::Title,
        },
        SeriesWon => Copy {
            heads: &[
                "{A.n} Move On, {B.n} Go Home",
                "One Step Closer: {A.n} Finish {B.n}",
                "{B.n} Pack Their Bags; {A.n} Do Not",
            ],
            decks: &[
                "{sname} Goes to {A.c}, {series}",
                "{A.n} Take the Last One, {s}",
            ],
            leads: &[
                "The {A} are still playing, and the {B} are not. One game can do that at this time of the year. This one ended {s}. {A.c} takes the {sname}, {series}.",
                "Nobody in the {A.c} clubhouse sat down for an hour. The {A} had beaten the {B}, {s}, and won the {sname}, {series}.",
                "The {B} cleaned out their lockers quietly. The {A} beat them, {s}, and that settled the {sname}, {series}.",
            ],
            ends: &[
                "The champagne was cheap, and it was gone in nine minutes.",
                "Tickets for the next round go on sale in the morning. The line has already formed, and it has brought chairs.",
                "The {B} have a whole winter to think about it. We are told that it is a long one.",
            ],
            talk: Talk::Day,
        },
        Playoff => Copy {
            heads: &[
                "{A.n} Beat {B.n} in Game {gno}",
                "Game {gno} Belongs to {A.c}",
                "{a.l} and {A.n} Take Game {gno}",
                "{A.n} Like It Loud",
            ],
            decks: &["{sname} Now Stands {stand}", "{a.l} Leads the Way, {s}"],
            leads: &[
                "Everything is louder now. The {A} beat the {B}, {s}, in Game {gno} of the {sname}. It stands {stand}.",
                "There are no small games in the playoffs, only games that feel small until the seventh inning. This one went to the {A}, {s}, over the {B}, and the {sname} stands {stand}.",
                "Nobody slept much in {A.c} before this one. They may tonight. The {A} beat the {B}, {s}, and the {sname} stands {stand}.",
                "The {B} will want this one back. Game {gno} of the {sname} went to the {A}, {s}. It stands {stand}.",
            ],
            ends: &[
                "Bring a coat to the next one, and somebody to hold on to.",
                "A barber on Main Street has a sign in the window: BACK WHEN IT IS OVER.",
                "Both managers were asked if they were nervous. Both said no. Both had put their caps on backward.",
                "The next one will be harder. The one after that does not bear thinking about.",
            ],
            talk: Talk::Day,
        },
        Perfect => Copy {
            heads: &[
                "Perfect",
                "Twenty-Seven Up, Twenty-Seven Down",
                "{a.l} Lets Nobody On. Nobody.",
            ],
            decks: &[
                "{a.l} Retires Every {B.c} Batter; {k} Strikeouts",
                "{A.n} Win, {s}, and Then Just Stand There",
            ],
            leads: &[
                "Nobody reached first base. Read it again if you like; we had to write it twice. {a} of the {A} faced the {B} and sent every one of them back to the bench. The final score was {s}, and it hardly matters.",
                "They came up one after another, and one after another they went back. {a} pitched a perfect game against the {B}. He struck out {kw}. The {A} won, {s}.",
            ],
            ends: &[
                "The catcher kept the ball for a moment before he gave it back. He said that he only wanted to see if it was warm.",
                "Thousands of people will say that they were there. The ballpark could not hold half of them.",
            ],
            talk: Talk::Feat,
        },
        NoHitter => Copy {
            heads: &[
                "No Hits, No Kidding: {a.l} Blanks the Board",
                "{a.l} Throws a No-Hitter",
                "{B.n} Go Hitless Against {a.l}",
            ],
            decks: &[
                "{k} Strikeouts as {A.n} Win, {s}",
                "Not One Hit for {B.c} All Day",
            ],
            leads: &[
                "You are not supposed to talk about it while it is happening, so for two hours nobody in the ballpark said a word to anybody. Then it was done, and they all spoke at once. {a} had pitched a no-hitter. The {A} beat the {B}, {s}.",
                "The {B} have a very good excuse for having no hits. His name is {a}. He struck out {kw}, and the {A} won, {s}.",
                "In the hit column, beside the name of the {B}, there is a round and beautiful zero. {a} put it there. The {A} won, {s}.",
            ],
            ends: &[
                "In the late innings no one on the bench would sit next to him. Afterward no one would leave him alone.",
                "He has asked for the ball. The Hall of Fame has also asked for the ball. We expect a long letter.",
            ],
            talk: Talk::Feat,
        },
        Together => Copy {
            heads: &["{A.n} Share a No-Hitter", "Many Hands, No Hits"],
            decks: &["{np} Pitchers Hold {B.n} Hitless, {s}"],
            leads: &[
                "It took more than one of them, and they do not mind sharing. {a} began it, his friends from the bullpen finished it, and the {B} went home without a hit. The {A} won, {s}.",
                "A no-hitter usually has one name on it. This one needs a longer line. {a} started, and {np} pitchers of the {A} together held the {B} without a hit. The score was {s}.",
            ],
            ends: &[
                "There is only one ball to keep, and nobody has said yet who gets it. We expect a schedule.",
            ],
            talk: Talk::Feat,
        },
        FourHomers => Copy {
            heads: &["{a.l} Hits {hr}. In One Game.", "Four Times Over the Fence"],
            decks: &["{A.n} {resh} as {a.l} Drives In {rbi}"],
            leads: &[
                "{a} hit {hrw} home runs. Not this month. Not this week. In one game. The {A} {res}, and {a.l} drove in {rbiw} of the runs.",
                "By the last one, even the {B} were watching with their mouths open. {a} of the {A} hit {hrw} home runs in one game. The {A} {res}.",
            ],
            ends: &["The bat has been put in a safe place. The bat boy is sitting on it."],
            talk: Talk::Feat,
        },
        ThreeHomers => Copy {
            heads: &[
                "Three for {a.l}, and None of Them Small",
                "{a.l} Hits Three Home Runs",
                "Third Time Is Charming, Too: {a.l} Homers Again and Again",
            ],
            decks: &["{A.n} {resh}", "Slugger Drives In {rbi} Against {B.n}"],
            leads: &[
                "The first one was nice. The second one was a surprise. When {a} hit the third, people in the seats simply looked at each other. The {A} {res}, and {a.l} drove in {rbiw}.",
                "{a} went to work with a bat and came home with three home runs. The {A} {res}.",
                "Three balls left the ballpark, and {a} of the {A} had hit all of them. He {line}. The {A} {res}.",
            ],
            ends: &[
                "Two of the three balls were given back. The third is now on a kitchen table, between the salt and the bills.",
                "He said good night to the bat boy, who had shaken his hand three times and was thinking about not washing his own.",
            ],
            talk: Talk::Feat,
        },
        Cycle => Copy {
            heads: &[
                "{a.l} Hits for the Cycle",
                "One of Each, Please: {a.l} Hits for the Cycle",
            ],
            decks: &["Single, Double, Triple, Home Run; {A.n} {resh}"],
            leads: &[
                "A single, a double, a triple and a home run. {a} ordered one of everything and got it. He {line}. The {A} {res}.",
                "Some men collect stamps. {a} spent the day on a complete set of hits: one base, two bases, three bases and all of them. The {A} {res}.",
            ],
            ends: &[
                "The triple is always the hard one. A triple is a promise that your legs make and your lungs keep.",
            ],
            talk: Talk::Feat,
        },
        Strikeouts => Copy {
            heads: &[
                "{a.l} Strikes Out {k}",
                "{k} Strikeouts, and {a.l} Would Have Liked More",
                "{a.l} Leaves {B.n} Swinging at Memories",
                "{k} Times the Bat Came Back Clean",
            ],
            decks: &["{A.n} {resh}", "{B.n} Get {hwh} in {iph}"],
            leads: &[
                "{a} struck out {kw} of the {B}. That is {k} men who walked up with an idea and walked back without one. The {A} {res}.",
                "It got so that the people in the seats started to stand up at two strikes. They stood up a great deal. {a} struck out {kw} in {ipw}, and the {A} {res}.",
                "The {B} brought good bats, and most of the time {a} did not let them use them. He struck out {kw}. The {A} {res}.",
            ],
            ends: &[
                "A fan in the upper deck hung up a paper K for each one, ran out of paper, and finished the job on napkins.",
                "The catcher put his hand in a bucket of ice, and he smiled at it.",
            ],
            talk: Talk::Feat,
        },
        Marathon => Copy {
            heads: &[
                "{inn} Innings, One Winner, No Supper",
                "{A.n} Win a Long One in {inn}",
                "They Played Until They Got It Right",
                "Good Morning, {A.c}: {A.n} Win in {inn}",
                "The {inn}-Inning Stretch",
            ],
            decks: &["{A.n} Outlast {B.n}, {s}, in {inn} Innings"],
            leads: &[
                "Nine innings were not enough, and neither were ten. The {A} and the {B} played {inn} before anybody would give in. The {A} won, {s}.",
                "The babies in the stands were asleep by the end of it, and so were some of the fathers. After {inn} innings the {A} beat the {B}, {s}.",
                "It began as a ball game and turned into a way of life. The {A} beat the {B}, {s}, in {inn} innings.",
            ],
            ends: &[
                "The last hot dog was sold in the eleventh inning. There was very nearly an auction.",
                "The scorekeeper had run out of columns and had begun to write on his sleeve.",
                "The last people to leave shook hands with each other, like neighbors after a flood.",
            ],
            talk: Talk::Day,
        },
        Comeback => Copy {
            heads: &[
                "Down by {def}, {A.n} Decline to Lose",
                "{A.n} Come All the Way Back",
                "Those Who Left Early Missed It",
                "{B.n} Led by {def}. Then They Did Not.",
            ],
            decks: &[
                "{B.n} Lose a {def}-Run Lead and the Game, {s}",
                "{a.l} in the Middle of It; Final Is {s}",
            ],
            leads: &[
                "The {A} were behind by {defw} runs, and some of their own people were already looking for their car keys. Put the keys away. The {A} came back and beat the {B}, {s}.",
                "A lead of {defw} runs is supposed to be enough. The {B} had one, and they do not have it now. The {A} won, {s}.",
                "There is a kind of person who leaves when the club is {defw} runs down. That person heard about it on the radio in traffic. The {A} beat the {B}, {s}.",
            ],
            ends: &[
                "The parking lot attendant counted sixty-one people who came back and asked if they could go in again.",
                "Let it be a lesson. We do not know of what, but it felt like one.",
            ],
            talk: Talk::Day,
        },
        Rout => Copy {
            heads: &[
                "{A.n} Score {sa}. Yes, {sa}.",
                "{A.n} Bury {B.n}, {s}",
                "Somebody Stop Them: {A.n} {sa}, {B.n} {sb}",
                "The Scoreboard Man Earns His Pay",
            ],
            decks: &[
                "{a.l} Leads the Parade Around the Bases",
                "{B.n} Would Rather Not Discuss It",
            ],
            leads: &[
                "The {A} beat the {B}, {s}. We have checked it with the league office, and there is no mistake.",
                "At some point it stopped being a ball game and became a kind of weather. The {A} beat the {B}, {s}.",
                "The runs came in like relatives at a holiday, in groups and without calling first. The {A} beat the {B}, {s}.",
            ],
            ends: &[
                "The good news for the {B} is that it counts as only one loss. The bad news is that somebody wrote it down.",
                "The man who changes the numbers on the scoreboard has asked for a glass of water and a chair.",
            ],
            talk: Talk::Day,
        },
        WalkOff => Copy {
            heads: &[
                "{a.l} Ends It in the {inningh}",
                "{A.n} Win It at the Last Moment",
                "Do Not Go Home Yet: {a.l} Wins It for {A.n}",
                "Last Man Up, First Man Mobbed: {a.l} Beats {B.n}",
                "{A.n} Steal One From {B.n} in the {inningh}",
            ],
            decks: &[
                "{B.n} Beaten, {s}, on the Last Play of the Day",
                "{A.c} Wins, {s}, With Nothing to Spare",
            ],
            leads: &[
                "They were still standing on the seats twenty minutes later. In the bottom of the {inning}, {a} {did}, and the {A} beat the {B}, {s}.",
                "One man can end an argument. In the bottom of the {inning}, {a} {did}. The {A} won, {s}, and the {B} walked off without looking back.",
                "It was the bottom of the {inning}, and everybody was up. Then {a} {did}, and nobody sat down again. The {A} beat the {B}, {s}.",
                "The {B} thought that they would play a little longer. {a} thought not. He {did} in the bottom of the {inning}, and the {A} won, {s}.",
                "Some games are won early and some are won late, and this one was won as late as the rules allow. {a} {did} in the bottom of the {inning}. The {A} beat the {B}, {s}.",
            ],
            ends: &[
                "His shirt was found near second base. It has fewer buttons than it did.",
                "The fireworks man had gone to buy a sandwich. He set them off half an hour late, to great applause.",
                "He was still picking gum out of his hair when we left. He thinks that it was the second baseman.",
            ],
            talk: Talk::Day,
        },
        Gem => Copy {
            heads: &[
                "{a.l} Needs No Help",
                "{a.l} Goes All the Way; {B.n} Go Nowhere",
                "Start to Finish, All {a.l}",
                "{a.l} Shuts Out {B.n}",
            ],
            decks: &[
                "{A.n} Win, {s}; {hwh}, No Runs",
                "{k} Strikeouts and Not a Run",
            ],
            leads: &[
                "The bullpen of the {A} had a lovely day of rest. {a} did all of it himself: {ipw}, {hw}, no runs. The {A} beat the {B}, {s}.",
                "They do not make many of these any more. {a} started the game, and {a} finished it, and in between the {B} got {hw} and no runs. The score was {s}.",
                "{a} took the ball at the beginning and did not give it back. He shut out the {B} on {hw} and struck out {kw}. The {A} won, {s}.",
            ],
            ends: &[
                "The relief pitchers played cards. The game was hearts. They say that it was very close.",
                "Somebody offered him a chair afterward. He said that he would stand. Then he took the chair.",
            ],
            talk: Talk::Feat,
        },
        BigBat => Copy {
            heads: &[
                "{a.l} Cannot Be Kept Off the Bases",
                "{a.l} Has the Day of His Life",
                "A Day to Frame for {a.l}",
                "{a.l} Hits Everything but the Lights",
            ],
            decks: &["{A.n} {resh}", "He Drives In {rbi}; {A.n} {resh}"],
            leads: &[
                "{a} {line}. We have written it down so that he can show it to his grandchildren. The {A} {res}.",
                "The {B} tried everything against {a} except asking him politely. He {line}. The {A} {res}.",
                "Every hitter has a day when the ball looks as big as a melon. This was the one that belonged to {a}. He {line}, and the {A} {res}.",
            ],
            ends: &[
                "He has worn the same undershirt for a week. After today, nobody is going to say a word about it.",
                "His mother keeps a scrapbook. She has asked us for three copies.",
            ],
            talk: Talk::Feat,
        },
        Duel => Copy {
            heads: &[
                "{sa} to {sb}, and It Felt Closer",
                "Pitchers Win; {A.n} Are Credited",
                "Hitters Take the Day Off",
                "Runs Hard to Find as {A.n} Edge {B.n}",
            ],
            decks: &[
                "{A.n} Need Only {sa} to Beat {B.n}",
                "{a.l} Gives Up {hwh} in {iph}",
            ],
            leads: &[
                "If you came to see runs, you were in the wrong ballpark. {a} gave the {B} {hw} in {ipw}. The {A} did not do much better, but they won, {s}.",
                "It was a game for people who like chess, and bite their nails. {a} gave the {B} {hw} in {ipw}, and the {A} won, {s}.",
                "The whole game would fit on a postcard. {a} pitched {ipw}, the {A} scraped together what they needed, and it ended {s}.",
            ],
            ends: &[
                "The scoreboard man read a whole book.",
                "Both hitting coaches left by the side door.",
            ],
            talk: Talk::Feat,
        },
        Slugfest => Copy {
            heads: &[
                "{A.n} {sa}, {B.n} {sb}, Pitchers Nothing",
                "Everybody Hits, {A.n} Hit Last",
                "Take Cover: {A.n} and {B.n} Score {all}",
            ],
            decks: &["{a.l} Leads the Way in a Game With {all} Runs"],
            leads: &[
                "Between them they scored {all} runs, and it was not safe to stand up in the bleachers. The {A} beat the {B}, {s}.",
                "The pitchers would like us to talk about something else. The {A} beat the {B}, {s}.",
                "It was the kind of game where no lead was worth writing down. In the end the {A} had {sa} and the {B} had {sb}, and somebody finally thought to stop.",
            ],
            ends: &[
                "The pitching coaches were seen in a diner afterward, moving salt shakers around and shaking their heads.",
            ],
            talk: Talk::Day,
        },
        WinStreak => Copy {
            heads: &[
                "That Makes {n}: {A.n} Win Again",
                "{A.n} Have Forgotten How to Lose",
                "{n} in a Row for {A.n}",
            ],
            decks: &["{B.n} Are the Latest to Find Out, {s}"],
            leads: &[
                "The {A} beat the {B}, {s}. That is {nw} in a row. Nobody in {A.c} is changing his socks.",
                "It is getting hard to remember when the {A} last lost. This time they beat the {B}, {s}, and that makes {nw} in a row.",
                "{nw} games, {nw} wins. The {A} beat the {B}, {s}, and have begun to frighten people.",
            ],
            ends: &[
                "The clubhouse man has been told not to move anything. There is a banana on the shelf that has been there since the first win.",
                "It will end some day. Do not be the one who says so out loud.",
            ],
            talk: Talk::Day,
        },
        LoseStreak => Copy {
            heads: &[
                "{n} and Counting: {A.n} Lose Again",
                "Will Someone Please Help the {A.n}",
                "{A.n} Drop {n} in a Row",
            ],
            decks: &[
                "{B.n} Win It, {t}",
                "Manager Says That the Sun Will Come Up; Does Not Say When",
            ],
            leads: &[
                "The {A} lost to the {B}, {t}. That is {nw} in a row. The players are polite about it. The city is not.",
                "The {A} have now lost {nw} in a row, and they are finding new ways to do it. This time the {B} beat them, {t}.",
                "It cannot go on forever. It only feels that way. The {A} lost to the {B}, {t}, and the string is now {nw}.",
            ],
            ends: &[
                "A priest, a rabbi and a hypnotist have offered to help. It is not a joke. They were in the lobby.",
                "The club shop has put the caps on sale. The paper bags are free.",
            ],
            talk: Talk::Down,
        },
        Clinch => Copy {
            heads: &[
                "{A.n} Win the {divh}",
                "The {divh} Belongs to {A.c}",
                "Nobody Can Catch the {A.n} Now",
            ],
            decks: &[
                "{B.n} Beaten, {s}; Playoffs Next",
                "They Finish the Job at {w} and {l}",
            ],
            leads: &[
                "The arithmetic is finished. The {A} beat the {B}, {s}, and nobody in the {div} can catch them now. They are {w} and {l}, and they are going to the playoffs.",
                "Someone in {A.c} can take the pencil from behind his ear. The {A} have won the {div}. They beat the {B}, {s}, and that settled it.",
            ],
            ends: &[
                "They sprayed the clubhouse carpet with something from a bottle. The carpet has seen worse.",
                "The flag will be raised next April. The flagpole has already been painted.",
            ],
            talk: Talk::Day,
        },
        Opening => Copy {
            heads: &[
                "Opening Day!",
                "Winter Is Over: Season {season} Begins",
                "Play Ball! {A.n} Start With a Win",
            ],
            decks: &[
                "{A.n} Beat {B.n}, {s}, as Season {season} Begins",
                "{games} Games on the First Day; {A.n} Shine",
            ],
            leads: &[
                "Everyone is in first place in the morning, and that is why we love it. By evening it was less crowded up there. The {A} opened Season {season} with a win over the {B}, {s}, and {a} {line}.",
                "The grass was green, the lines were white, and every one of us was nine years old again. The {A} beat the {B}, {s}, to begin Season {season}. {a} {line}.",
                "Offices were strangely empty, and doctors saw a great many sick grandmothers. It was opening day. The {A} beat the {B}, {s}, and {a} {line}.",
            ],
            ends: &["There are plenty more where that one came from. Pace yourselves."],
            talk: Talk::Day,
        },
        Trade => Copy {
            heads: &[
                "{A.n} Send {a.l} to {B.c}",
                "{a.l} Is Traded to {B.n}",
                "{A.n} and {B.n} Make a Deal",
                "Pack a Bag, {a.l}: It Is {B.c}",
            ],
            decks: &[
                "{b.l} Goes the Other Way",
                "Clubs Agree on a Trade; Players Are Told Second",
            ],
            leads: &[
                "The telephones were busy. The {A} traded {gives} to the {B} for {gets}.",
                "{a} has a new address. The {A} sent {gives} to the {B}, and got {gets} in return.",
                "Two general managers talked until the coffee ran out. When it was over, {gives} belonged to the {B}, and {gets} belonged to the {A}.",
            ],
            ends: &[
                "The name on the locker was gone before lunch. They have a man who does that. He says that he does not enjoy it.",
                "Both clubs say that they won the trade. We will ask again in October.",
                "The man at the ticket window has asked what he should do with four hundred bobbleheads.",
            ],
            talk: Talk::Moved,
        },
        Arm => Copy {
            heads: &[
                "{a.l} Shuts the Door on {B.c}",
                "{a.l} Gives {B.n} Almost Nothing",
                "Quiet Day for {B.n}, and {a.l} Is Why",
                "{a.l} Takes Care of Business",
                "{A.n} Hand {a.l} the Ball and Relax",
                "Another Good Day at the Office for {a.l}",
                "{B.n} Are No Trouble for {a.l}",
                "Early to Bed: {a.l} Puts {B.n} to Sleep",
            ],
            decks: &[
                "{A.n} Win, {s}",
                "{hwh} in {iph}; {k} Strikeouts",
                "{A.n} {resh}",
            ],
            leads: &[
                "{a} did not need much help. He gave the {B} {hw} in {ipw} and struck out {kw}, and the {A} won, {s}.",
                "There are easier ways to spend a day than hitting against {a}. The {B} tried it for {ipw} and came away with {hw}. The {A} won, {s}.",
                "If {a} was worried, he kept it to himself. He pitched {ipw}, allowed {rw} and struck out {kw}. The {A} beat the {B}, {s}.",
                "The {B} will see {a} again this year, and they are not looking forward to it. He held them to {hw} in {ipw}, and the {A} won, {s}.",
                "A good pitcher makes a ball game look like a list of chores. {a} went down the list: {ipw}, {hw}, {rw}, {kw} strikeouts. The {A} beat the {B}, {s}.",
                "The {A} beat the {B}, {s}, and the best seat in the house was the one behind {a}. He struck out {kw} and gave up {hw} in {ipw}.",
                "It was a fine day to be a fielder behind {a}: not much came your way. He allowed {hw} in {ipw}. The {A} won, {s}.",
            ],
            ends: GLAD,
            talk: Talk::Feat,
        },
        Bat => Copy {
            heads: &[
                "{a.l} Does the Heavy Lifting for {A.n}",
                "Big Day for {a.l}, Bigger Day for {A.n}",
                "{a.l}'s Bat Does the Talking",
                "{B.n} Have No Answer for {a.l}",
                "{a.l} Leads {A.n} Past {B.n}",
                "Pitch to {a.l}? {B.n} Wish They Had Not",
                "{A.n} Ride {a.l} to a Win",
                "Say It With a Bat: {a.l} Beats {B.n}",
            ],
            decks: &[
                "{A.n} Win, {s}",
                "{A.n} {resh}",
                "He Drives In {rbi}; {A.n} Win, {s}",
            ],
            leads: &[
                "{a} {line}, and the {A} beat the {B}, {s}.",
                "The {B} have seen enough of {a} for one week. He {line}. The {A} won, {s}.",
                "Ask the {B} how their day was, and they will say the name of {a}. He {line}, and the {A} won, {s}.",
                "Good things kept happening when {a} had a bat in his hands. He {line}. The {A} beat the {B}, {s}.",
                "A club needs somebody to be the one. {a} was the one. He {line}, and the {A} beat the {B}, {s}.",
                "{a} came to the ballpark early, had two cups of coffee and then {line}. We suggest the coffee. The {A} beat the {B}, {s}.",
                "The {A} beat the {B}, {s}, and you can thank {a} for a large piece of it. He {line}.",
            ],
            ends: GLAD,
            talk: Talk::Feat,
        },
        Lost => Copy {
            heads: &[
                "{B.n} Beat {A.n}, {t}",
                "Not Today: {A.n} Fall, {t}",
                "{A.n} Lose to {B.n}; City Will Recover",
                "{B.n} Too Much for {A.n}",
                "{A.n} Come Up Short Against {B.n}",
                "A Day to Forget for {A.n}",
                "Better Luck Tomorrow, {A.n}",
            ],
            decks: &[
                "{B.c} Wins, {t}",
                "Final Score {t}; Let Us Not Dwell on It",
                "{x.l} Leads {B.n}",
            ],
            leads: &[
                "The {A} lost to the {B}, {t}. We could dress it up, but you would find out.",
                "Some days the ball bounces your way. This was some other day. The {B} beat the {A}, {t}.",
                "Let us get it over with: {B} {sb}, {A} {sa}.",
                "The {A} would like to talk about tomorrow. We have to talk about today. The {B} beat them, {t}.",
                "It was a good crowd, and it deserved a better ending. The {A} lost to the {B}, {t}.",
                "The {B} came to play. The {A} came, too. The final was {t}.",
            ],
            ends: SORRY,
            talk: Talk::Down,
        },
    }
}

/// How the lead changed hands for good: `{x}` did it, `{W}` won.
pub(super) const TURNS: &[&str] = &[
    "It turned in the {turn}. The score was {before} when {x} {xdid}, and the {W.n} never gave the lead back.",
    "The play to remember came in the {turn}. With the score {before}, {x} {xdid}. The {W.n} were ahead from there to the end.",
    "It was {before} in the {turn} when {x} {xdid}. The {W.n} did not trail again.",
];

/// The same, when that play was the last one of the game.
pub(super) const TURNS_LAST: &[&str] = &[
    "It was {before} in the bottom of the {turn} when {x} {xdid}. There was no more game after that.",
    "The score was still {before} in the bottom of the {turn}. Then {x} {xdid}, and everybody could go home.",
];

/// The same, when the winner was never behind and never tied after it.
pub(super) const TURNS_FIRST: &[&str] = &[
    "The {W.n} went ahead in the {turn}, when {x} {xdid}, and they stayed there.",
    "{x} {xdid} in the {turn}. It was the first score of the game, and the {W.n} never trailed.",
    "The first blow came in the {turn}: {x} {xdid}. The {W.n} led the rest of the way.",
];

/// What the star of a game has behind him in the made-up century.
pub(super) const PASTS: &[&str] = &[
    "Readers with a good memory know the name. In {py}: {pline}",
    "It is not the first time that {a.l} is on this page. From our files for {py}: {pline}",
    "Our archive has a folder with his name on it. It says, for {py}: {pline}",
];
