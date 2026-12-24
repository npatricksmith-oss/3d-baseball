//! The newspaper archive. Every event worth a front page has an issue: the page is made from the
//! event, what caused it, the player's numbers and something he said. The loser's city tells the
//! final in its own way.

use super::tell::{
    club, fill, line, number, person, plain, season_line, short, tenths, turn, year,
};
use super::*;
use Kind::*;

/// One front page.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Paper {
    pub name: String,
    pub date: String,
    pub price: String,
    pub weather: String,
    pub head: String,
    pub deck: String,
    pub by: String,
    pub body: Vec<String>,
    /// The final, game by game.
    pub scores: Vec<String>,
    /// Smaller stories: headline and text.
    pub side: Vec<(String, String)>,
    pub ad: String,
    pub letter: String,
}

/// What a story of a kind is made of: headlines, line under it, first paragraphs, second
/// paragraphs, last words, and what the quote is about.
struct Copy {
    heads: &'static [&'static str],
    decks: &'static [&'static str],
    leads: &'static [&'static str],
    more: &'static [&'static str],
    ends: &'static [&'static str],
    talk: Option<Mood>,
}

#[derive(Clone, Copy)]
pub(super) enum Mood {
    Win,
    Loss,
    Feat,
    Feud,
    Trade,
    Trouble,
    Honor,
    Odd,
}

fn copy(e: &Event) -> Option<Copy> {
    let s = e.s.first().map_or("", |s| s.as_str());
    Some(match e.k {
        Founding => Copy {
            heads: &["{w0} Clubs, Two Leagues, One Prize"],
            decks: &["{a.l} Named Commissioner; First Pitch in April"],
            leads: &[
                "After nine hours, four pots of coffee and one broken chair, the owners of {w0} ball clubs signed their names to a single sheet of paper last night. Professional baseball in this country now has two leagues, one schedule and one prize.",
            ],
            more: &[
                "The Liberty League and the Frontier League will each send their best club to a final in October. The winner takes home {cup}. The commissioner paid for it himself and has asked twice for the receipt.",
            ],
            ends: &[
                "Whether anyone will still be talking about it in a hundred years, no man at the table would say.",
            ],
            talk: None,
        },
        Expansion => Copy {
            heads: &[
                "Baseball Comes to {A.c}",
                "{A.c} Gets Its Ball Club",
                "Meet the {A.n}",
            ],
            decks: &[
                "{a.l} Signs the Check; Nine Players Still Wanted",
                "New Club Has a Name, a Ballpark and No Shortstop",
            ],
            leads: &[
                "{A.c} woke up this morning as a big-league city. {a} signed the papers at midnight and slept, {a.he} said, not at all.",
                "It took three votes, two lawsuits and a very large check from {a}, but the {A} will play ball this April.",
            ],
            more: &[
                "The league gave the new club a list of players that the others could spare. One scout read it to the end and asked if there was another page.",
                "Season tickets went on sale at eight. By noon the line went around the block and met itself.",
            ],
            ends: &[
                "Hope is free. Parking is not.",
                "They will lose a great many games. Nobody in {A.c} minded that today.",
            ],
            talk: None,
        },
        Move => Copy {
            heads: &[
                "They Are Gone",
                "{s1} Leave Town in the Night",
                "{s0} Loses Its Ball Club",
            ],
            decks: &[
                "{a.l} Moves Club to {s2}; Will Be Called the {s3}",
                "{s0} Wakes to an Empty Ballpark",
            ],
            leads: &[
                "The trucks came at two in the morning. By sunrise the {s0} {s1} were a memory, and {a} was on a train to {s2} with the bats, the balls and the pennants.",
                "There will be no opening day in {s0} this spring. {a} said yesterday that the club will play in {s2} and will call itself the {s3}.",
            ],
            more: &[
                "A groundskeeper of thirty years stood at the locked gate with his rake. 'I only wanted to do the baselines,' he said.",
                "The mayor promised a lawsuit. A tavern on the corner promised to keep the lights on for anyone who wished to sit down.",
            ],
            ends: &[
                "Somebody left flowers on home plate.",
                "In {s2} they are hanging bunting. In {s0} they are taking down the clock.",
            ],
            talk: None,
        },
        Rename => Copy {
            heads: &["Call Them the {s3}", "The {s1} Are No More"],
            decks: &["Fans Choose New Name by Mail; 'Potatoes' Comes in Second"],
            leads: &[
                "The {s0} {s1} have worn that name since the first pitch of the first game. From today they are the {s3}. {a} chose the name from eleven thousand letters, and says {a.he} read most of them.",
            ],
            more: &[
                "The old shirts will be cut up for dust cloths. A boy who had just sewn the old name on his jacket was given a free pass and a needle.",
            ],
            ends: &[
                "The left fielder asked if the new name would help him hit the curve. It will not.",
            ],
            talk: None,
        },
        NewPark => Copy {
            heads: &[
                "{s0} Opens Its Gates",
                "A New Home for the {A.n}",
                "First Look at {s0}",
            ],
            decks: &["Old {s1} Gets One Last Look", "Band Plays; Paint Still Wet"],
            leads: &[
                "They opened {s0} yesterday with a brass band, a speech that was too long and a hot dog that was not long enough.",
                "The {A} have a new address. {s0} opened its gates at noon, and the first man through them asked for the washroom.",
            ],
            more: &[
                "Some went by way of {s1}, the old park, and stood a while at the fence. You could still make out the batter's box.",
                "The seats all face the infield, which was not true of {s1}.",
            ],
            ends: &[
                "Give it forty years. Somebody will cry when they tear this one down, too.",
                "It needs only one thing now: something worth remembering.",
            ],
            talk: None,
        },
        Fire => Copy {
            heads: &["Flames Take {s0}", "{s0} Burns to the Ground"],
            decks: &["Nobody Hurt; Home Plate Saved by a Catcher"],
            leads: &[
                "{s0}, home of the {A}, burned to the ground last night. The fire was seen for twenty miles. Nobody was hurt.",
            ],
            more: &[
                "The night watchman rang the bell until the rope gave way. Neighbors formed a line with buckets, and a backup catcher ran in and came out with home plate under his arm.",
            ],
            ends: &["The scoreboard fell last. It had the score of the final game still on it."],
            talk: None,
        },
        Rule => Copy {
            heads: &["{rule}"],
            decks: &[
                "Commissioner {a.l}: 'We Must Move with the Times'",
                "Owners Vote; Traditionalists Reach for Their Pens",
            ],
            leads: &["{rulelead}"],
            more: &["{ruletalk}"],
            ends: &[
                "The commissioner, {a}, was asked if this was the last change. {a.He} laughed for some time.",
                "A letter-writing campaign has begun. It had begun before the vote.",
            ],
            talk: None,
        },
        Strike => Copy {
            heads: &["Players Walk Out", "Silence in the Ballparks"],
            decks: &["No Games Today, and None Tomorrow"],
            leads: &[
                "There was no baseball yesterday. The players went home, the owners went to their lawyers, and a hot-dog man in section 12 went to his brother-in-law's roofing business.",
            ],
            more: &["Each side says that the other could end it in an hour. Both are right."],
            ends: &["A boy at Gate 3 waited until dark with his glove on."],
            talk: None,
        },
        War => Copy {
            heads: &["{n0} Players Trade Flannel for Khaki"],
            decks: &["Season Will Go On; Rosters Filled with Boys and Grandfathers"],
            leads: &[
                "The clubs will play this summer, but not with the men you know. {n0} regulars have left for the service, and more will follow.",
            ],
            more: &[
                "In their places will be boys too young to shave and men who had retired to run hardware stores. One club has signed a shortstop with a glass eye. He is said to be the best of them.",
            ],
            ends: &["The scoreboards will show the scores. The front windows will show the stars."],
            talk: None,
        },
        HallOpens => Copy {
            heads: &["A House for the Immortals"],
            decks: &["Hall of Fame Opens in {s0}; Room for Plenty More"],
            leads: &[
                "In the small town of {s0}, between a feed store and a barber, they opened a museum yesterday for men who hit and threw a ball. Four thousand people came. The town has eight hundred.",
            ],
            more: &[
                "To enter, a player needs three votes out of every four from the writers of the league. The writers have asked for a better lunch.",
            ],
            ends: &["The walls are nearly empty. That is the best thing about them."],
            talk: None,
        },
        Commissioner => Copy {
            heads: &["{a.l} Takes the Chair", "New Hand on the Tiller"],
            decks: &["{b.l} Leaves Office with a Handshake and a Fishing Rod"],
            leads: &[
                "{a} is the new commissioner of baseball. {b}, who held the office before, handed over the keys, the cup and a drawer full of angry letters.",
            ],
            more: &[
                "Asked for {a.his} first act, {a.he} said that {a.he} would read the letters. By evening {a.he} was seen buying a fireplace.",
            ],
            ends: &["Every new commissioner promises shorter games. We will time this one."],
            talk: None,
        },
        LastWinter => Copy {
            heads: &[
                "Everybody Into the Hat",
                "One Hundred Years, and Then a Clean Slate",
            ],
            decks: &["Clubs Vote to Put Every Player into One Great Draft"],
            leads: &[
                "After one hundred seasons, the thirty clubs voted last night to tear up every roster and begin again. All players will go into one draft. Every club will choose in turn, and nobody knows where anybody will play in April.",
            ],
            more: &[
                "'We gave them a hundred years to work it out,' said the commissioner, {a}. 'Some of them never did. Now they all start level.'",
            ],
            ends: &[
                "Men who shared a dugout for ten years shook hands in parking lots across the country. Turn the page. Season 1 is next.",
            ],
            talk: None,
        },
        Title if e.n[2] < 0 => Copy {
            heads: &[
                "At Last! {A.n} Win It All",
                "First {cupw} for {A.c}",
                "Champions!",
            ],
            decks: &["{a.l} the Hero as {B.n} Fall in {games} Games"],
            leads: &["{longwait} The {A} are champions of baseball."],
            more: TITLE_MORE,
            ends: TITLE_ENDS,
            talk: Some(Mood::Win),
        },
        Title if e.n[2] > 20 => Copy {
            heads: &[
                "{n2} Years! {n2} Years!",
                "The Long Wait Is Over",
                "Wake Grandfather: {A.n} Win",
            ],
            decks: &[
                "{A.c} Weeps, Sings, Forgets to Go to Work",
                "{a.l} Ends {n2} Years of Sorrow",
            ],
            leads: &[
                "A man in the upper deck held up a photograph of his father last night, so that his father could see. It had been {n2} years. The {A} are champions again.",
            ],
            more: TITLE_MORE,
            ends: TITLE_ENDS,
            talk: Some(Mood::Win),
        },
        Title => Copy {
            heads: &[
                "{A.n} Are Champions",
                "{A.c} on Top of the World",
                "{a.l} Sinks {B.n}; {A.n} Take It All",
                "{A.n} Win {cupcap} in {games}",
                "It's Over! {A.n} Rule Baseball",
            ],
            decks: &[
                "{B.c} Falls, {n0} Games to {n1}",
                "{a.l} Has the Last Word in Game {games}",
                "Church Bells Ring at Midnight",
            ],
            leads: &[
                "They will be sweeping confetti out of {A.c} until spring. The {A} beat the {B} last night and won {cup}, {n0} games to {n1}.",
                "The {A} are champions of baseball. Say it slowly. It took them all summer.",
                "At eleven minutes past ten the last ball came down, a glove went up, and {A.c} belonged to the {A}.",
                "The {B} had come to win. They stayed to shake hands. {cupcap} goes to {A.c}.",
            ],
            more: TITLE_MORE,
            ends: TITLE_ENDS,
            talk: Some(Mood::Win),
        },
        NoTitle => Copy {
            heads: &["No Final. No Champion. No Kidding."],
            decks: &["Season Dies at a Conference Table"],
            leads: &[
                "For the first time since the league began, there will be no champion. The two sides met for eleven minutes yesterday, and the season was over.",
            ],
            more: &["{cup} stays in its case. Somebody has put a sheet over it."],
            ends: &["Wait till next year has never sounded so much like a threat."],
            talk: None,
        },
        Collapse => Copy {
            heads: &[
                "{A.n} Throw It All Away",
                "From First to Worst Feeling",
                "How Do You Lose a {n0}-Game Lead?",
            ],
            decks: &["{B.n} Take the Race on the Last Weekend"],
            leads: &[
                "In August the {A} led by {w0} games, and a man on Main Street began to sell championship hats. He has a great many left.",
                "It can be done. It takes time, care and a bullpen. The {A} have lost a lead of {w0} games, and the {B} are going on without them.",
            ],
            more: &[
                "{skip}, the manager, closed the clubhouse door after the last game. Reporters heard one chair, then another.",
            ],
            ends: &[
                "The hats are half price.",
                "They will talk about this one when everybody in the photograph is gone.",
            ],
            talk: None,
        },
        Doormat => Copy {
            heads: &[
                "{n1} Losses",
                "Could Be Worse. How, We Cannot Say",
                "{A.n} Finish Last in Everything but Heart",
            ],
            decks: &["Season Ends; City Thanked for Its Patience"],
            leads: &[
                "The {A} ended their season yesterday the way they had spent it. They lost. That makes {n1} of them, against {n0} wins, the worst in baseball.",
            ],
            more: &[
                "At the end, the nine hundred people in {park} stood and cheered. The players looked behind them to see who had come in.",
            ],
            ends: &["The team bus did not start. Naturally."],
            talk: None,
        },
        NoHitter if e.n[2] == 1 => Copy {
            heads: &["Perfect", "{a.l} Is Perfect", "27 Up, 27 Down"],
            decks: &["{B.n} Send Nobody to First Base"],
            leads: &[
                "Twenty-seven men came up and twenty-seven men sat down. {a} pitched a perfect game yesterday against the {B}, and there is nothing to add to that, so we will add some.",
            ],
            more: &[
                "From the sixth inning on, nobody on the bench would sit near him or say his name. The batboy was sent to stand in the tunnel because he had smiled.",
            ],
            ends: &["The official scorer had so little to do that he drew a small horse."],
            talk: Some(Mood::Feat),
        },
        NoHitter => Copy {
            heads: &[
                "{a.l} Pitches a No-Hitter",
                "Not a Hit! {a.l} Silences {B.n}",
                "{B.n} Hitless Against {a.l}",
                "Zero",
            ],
            decks: &[
                "{n0} Strikeouts, {n1} Walks and One Very Nervous Bench",
                "Last Out a Pop-Up That Took a Year to Come Down",
            ],
            leads: &[
                "The {B} brought a full rack of bats to the park yesterday and could have left them on the bus. {a} of the {A} gave them no hits.",
                "By the seventh inning strangers were holding hands. By the ninth, nobody was breathing. {a} got the last out and the whole park let go at once.",
                "{a} walked {w1}, struck out {w0} and allowed no hits at all. It was a slow afternoon for the {B.n} and a long one for their batting coach.",
                "For nine innings {a} threw a baseball past the {B} or let them hit it to somebody, and at the end there was a round, fat, beautiful zero on the board.",
                "The {B} have asked to see the bats. {a} of the {A} has asked for the ball. Everyone at {park} has asked their neighbor if it really happened. No hits.",
                "You could have heard a peanut drop. {a} needed one more out, and he took so long over the sign that a priest in section 6 began again from the beginning. Then he got it. No hits for the {B}.",
            ],
            more: &[
                "It was nearly spoiled in the eighth. A line drive headed for the gap, and the center fielder ran it down with his cap off and his eyes, he said later, closed.",
                "The peanut man stopped selling in the seventh and sat down on the steps. He says it was out of respect. His boss says it was forty dollars.",
                "The shortstop went into the hole in the sixth and threw the man out from one knee. He bowed. {a.l} bought him supper.",
                "One of the {B} tried to bunt in the ninth. We will not print his name. He knows it, and so does everyone who was there.",
                "His catcher put down the same sign for the last eleven pitches. After the third he stopped asking.",
            ],
            ends: &[
                "He will pitch again on Friday. So, we are sorry to say, will everybody else.",
                "A man left in the eighth to beat the traffic. He would like us not to use his name.",
                "The ball is on a shelf now. The {B} would like a word with it.",
                "His mother telephoned to ask if he had eaten.",
            ],
            talk: Some(Mood::Feat),
        },
        FourHomers => Copy {
            heads: &["Four! {a.l} Hits Four", "{a.l} 4, {B.n} {n2}"],
            decks: &["Drives In {n0} as {A.n} Win, {n1} to {n2}"],
            leads: &[
                "{a} hit one to left, one to right, one to center and one that has not been found. The {A} beat the {B}, {n1} to {n2}, and he drove in {w0}.",
            ],
            more: &[
                "The last pitcher to face him was asked what he had thrown. 'A birthday present,' he said.",
            ],
            ends: &["A boy caught two of them. He is eight, and it will never be this good again."],
            talk: Some(Mood::Feat),
        },
        Strikeouts => Copy {
            heads: &["{n0} Strikeouts!", "{a.l} Fans {n0}"],
            decks: &["{B.n} Mostly Hit Air"],
            leads: &[
                "The breeze that people felt at {park} last night was the {B}. {a} struck out {w0} of them.",
            ],
            more: &[
                "The scoreboard man ran out of the letter K after the fifteenth and turned an H on its side.",
            ],
            ends: &["One of the {B.n} hit a foul ball and got a hand from the crowd."],
            talk: Some(Mood::Feat),
        },
        Streak => Copy {
            heads: &["{n0} Straight, and Out", "{a.l}'s Streak Ends at {n0}"],
            decks: &["A Whole City Can Exhale"],
            leads: &[
                "For {n0} games in a row, {a} got a hit. Last night he hit the ball hard three times, at somebody each time, and it was over.",
            ],
            more: &[
                "He wore the same shirt for all of it. The clubhouse has asked us to say that this too is over.",
            ],
            ends: &[
                "He tipped his cap to the man who caught the last one. Then he went home and slept for eleven hours.",
            ],
            talk: Some(Mood::Feat),
        },
        LongGame => Copy {
            heads: &[
                "{n0} Innings!",
                "Game Ends; Sun Comes Up",
                "They Played Till the Cows Came Home, and Then Some",
            ],
            decks: &["{a.l} Mercifully Ends It, {n1} to {n2}"],
            leads: &[
                "The {A} beat the {B}, {n1} to {n2}, in {n0} innings. {a} drove in the last run in front of four hundred people, two dogs and a baker on his way to work.",
            ],
            more: &[
                "The hot dogs ran out in the fourteenth. In the seventeenth a man proposed marriage, and by the end the couple had had their first quarrel.",
            ],
            ends: &["The next game begins in five hours. The catchers have been told gently."],
            talk: Some(Mood::Odd),
        },
        TripleCrown => Copy {
            heads: &[
                "All Three! {a.l} Wins the Triple Crown",
                "{a.l} Leads in Everything",
            ],
            decks: &["{t0}, {n1} Homers, {n2} Driven In"],
            leads: &[
                "Average, home runs, runs batted in: pick one, and {a} led the league in it. He finished at {t0} with {n1} home runs and {n2} runs driven in.",
            ],
            more: &[
                "Only a few men have done it. Most of the others were said to have been impossible to live with that winter.",
            ],
            ends: &["He has asked for a raise. The club has asked for a chair."],
            talk: Some(Mood::Feat),
        },
        Hit400 => Copy {
            heads: &[".400!", "{a.l} Finishes at {t0}"],
            decks: &["Refuses to Sit Out the Last Day"],
            leads: &[
                "{a} could have sat down yesterday with a .400 average safe in his pocket. He played, and finished at {t0}.",
            ],
            more: &[
                "'If I have to hide from it, I don't have it,' he had told {skip}, who had offered him the day off.",
            ],
            ends: &["Pitchers across the league have asked when he turns forty."],
            talk: Some(Mood::Feat),
        },
        ThirtyWins => Copy {
            heads: &["Thirty Wins for {a.l}"],
            decks: &["Only {n1} Losses, and He Remembers Each One"],
            leads: &[
                "{a} won his thirtieth game yesterday. He has pitched in heat, in rain and once with a tooth pulled at noon.",
            ],
            more: &[
                "The {A} score a little more on his days. 'We are afraid of him,' said the second baseman.",
            ],
            ends: &["His arm is said to be tired. Nobody has dared to ask it."],
            talk: Some(Mood::Feat),
        },
        Milestone => Copy {
            heads: &["Number {n1}!", "{a.l} Joins the Few"],
            decks: &["{n1} Career {stat} and Still Counting"],
            leads: &[
                "The game stopped for four minutes at {park} while forty thousand people stood up. {a} had just reached {n1} career {stat}.",
            ],
            more: &[
                "He shook every hand on the bench, and then the umpire's, and then, by mistake, the opposing manager's.",
            ],
            ends: &[
                "The ball goes to {hall}. The man goes on.",
                "His first one was seen by six hundred people. At least ten thousand say they were there.",
            ],
            talk: Some(Mood::Feat),
        },
        Record => Copy {
            heads: &[
                "A New King: {n1}",
                "{a.l} Breaks {b.l}'s Record",
                "The Old Mark Falls",
            ],
            decks: &["{n1} {stat}; {b.l}'s {n2} Had Stood Since {oldyear}"],
            leads: &[
                "The number was {n2}, and every boy in the country knew it. Now they must learn a new one. {a} has {n1} {stat}, and nobody has ever had more in a season.",
            ],
            more: &["{b} had held the record for {span}. {bword}"],
            ends: &["Records are borrowed, not owned. This one has a new address."],
            talk: Some(Mood::Feat),
        },
        Rookie => Copy {
            heads: &["Who Is {a.l}?", "The Kid Can Play", "Remember the Name"],
            decks: &["Rookie from {a.home} Has the Whole League Asking"],
            leads: &[
                "Three months ago the clubhouse man asked {a} to show some identification. Yesterday the crowd at {park} sang his name.",
                "Nobody sent a brass band to meet {a} when he came up from the farm. They should have.",
                "{a} went around the league once this year, and pitchers and hitters alike asked for the name again. It is {a.l}. Two of our own editors got it wrong. They have apologized.",
                "The {A} found {a} in {a.home}, where he was playing for a hardware store. The store would like him back.",
            ],
            more: &[
                "He is {a.age} years old and comes from {a.home}. He writes home every day and leaves out the good parts so that his mother will not think he is proud.",
            ],
            ends: &[
                "Pitchers say they have found his weakness. They have been saying so since May.",
                "He still carries his own bags. Give him time.",
            ],
            talk: Some(Mood::Feat),
        },
        CalledShot => Copy {
            heads: &["Did He or Didn't He?", "{a.l} Points, Then Delivers"],
            decks: &["{b.l} Denies It; Forty Thousand Swear to It"],
            leads: &[
                "This much is certain: {a} stepped out, raised one finger toward the fence, stepped in, and hit the next pitch over it. What the finger meant is now a matter for the courts.",
            ],
            more: &[
                "{b}, who threw the pitch, says that {a.l} was only asking for time. The third-base coach says he was pointing at a bird. {a.l} has not said anything, but he has been smiling since Tuesday.",
            ],
            ends: &["We were there. We saw it. We are not sure either."],
            talk: Some(Mood::Feat),
        },
        Feud => Copy {
            heads: &[
                "{a.l} and {b.l} Not Speaking",
                "Trouble in the {A.n} Clubhouse",
                "Two Stars, One Clubhouse, No Words",
            ],
            decks: &["Cause Said to Be {s0cap}"],
            leads: &[
                "{a} and {b} dress four lockers apart. As of Tuesday it might as well be four hundred miles. They no longer speak, and the reason is {s0}.",
                "The {A} have a problem that no hitting coach can fix. {a} will not talk to {b}, {b} will not talk to {a}, and both of them talk to us.",
                "It began with {s0}. It has now reached the lawyers. {a} and {b} of the {A} do not speak, do not nod and do not share a taxi.",
                "Ask {a} of the {A} the time, and he will tell you that {b} is a scoundrel. Ask {b}, and he will tell you that it is half past {a.l}. The matter is {s0}.",
            ],
            more: &[
                "{skip} put them in one room and locked the door. An hour later they came out through different windows.",
                "They play catch before every game, because {skip} makes them. The throws get harder every day.",
                "The rest of the club has taken sides. The catcher, who has to live with both, has taken up reading.",
                "They now pass messages through the batboy, who is eleven and has asked for a raise.",
            ],
            ends: &[
                "{b.l}'s side of it: 'He knows what he did.'",
                "Somebody ought to apologize. Each of them agrees, and has a name in mind.",
            ],
            talk: Some(Mood::Feud),
        },
        Brawl => Copy {
            heads: &[
                "Fists Fly at Second Base",
                "{a.l} and {b.l} Settle Nothing",
                "Old Friends Meet",
            ],
            decks: &["{n0} Men Ejected; One Lost Shoe Still Unclaimed"],
            leads: &[
                "{a} slid into second base yesterday, {b} was standing on it, and for eleven minutes there was no baseball. {w0} men were thrown out.",
            ],
            more: &[
                "The bullpens emptied. So did the hot-dog stand. An umpire was found at the bottom of it, still counting.",
            ],
            ends: &["The game went on. So will this."],
            talk: Some(Mood::Feud),
        },
        FeudFinal => Copy {
            heads: &["The Last Laugh Is {a.l}'s", "They Met in October"],
            decks: &["Old Enemies on Opposite Sides of the Final"],
            leads: &[
                "There were two series going on this week. In one, the {A} beat the {B}. In the other, {a} beat {b}, and it is hard to say which of them meant more.",
            ],
            more: &[
                "When the last out was made, {a.l} looked across the field. {b.l} was already looking back. Neither of them waved.",
            ],
            ends: &[
                "They still have not spoken. But {a.l} said good night to the reporters loudly enough for the other clubhouse to hear.",
            ],
            talk: Some(Mood::Feud),
        },
        MadeUp => Copy {
            heads: &[
                "{a.l} and {b.l} Shake Hands",
                "After {n0} Years, 'Hello'",
                "Peace Breaks Out",
                "{a.l} and {b.l} Seen at Same Table",
            ],
            decks: &[
                "Old-Timers' Day Ends a Long Silence",
                "Who Spoke First Is Already in Dispute",
                "Witnesses Report a Smile",
            ],
            leads: &[
                "{a} walked across the grass on Old-Timers' Day yesterday, stopped in front of {b}, and held out his hand. It took {n0} years. It lasted, by our watch, nine seconds.",
                "Somebody put {a} and {b} in the same elevator at the old-timers' dinner. It stuck between floors for forty minutes. When the doors opened, a silence of {n0} years was over, and both men were eating the same sandwich.",
                "{b} was in the hospital with a bad gallbladder. The door opened, and there stood {a} with a bag of oranges. They had not spoken for {n0} years. 'You look terrible,' said {a.l}, and that was that.",
                "For {n0} years {a} and {b} did not say one word to each other. Yesterday, at the funeral of an old teammate, they found that there was one umbrella between them, and it was raining.",
            ],
            more: &[
                "Both men say that they no longer remember who started it. Both of them do.",
                "They talked for two hours. Somebody who sat near them says that most of it was about knees.",
                "'I was right, you know,' said {b.l}. 'I know,' said {a.l}. 'So was I.'",
            ],
            ends: &[
                "They sat together for the last three innings and complained about the shortstop.",
                "They have a fishing trip planned. We give it a week.",
                "Their wives, it turns out, have been writing to each other all along.",
            ],
            talk: None,
        },
        ToTheGrave => Copy {
            heads: &["They Never Did Make Up"],
            decks: &["{a.l} Is Dead; {b.l} Sends Flowers, No Card"],
            leads: &[
                "{a} died this week, and with {a.him} went one half of the longest quarrel in baseball. {a.He} and {b} had not spoken for {n0} years.",
            ],
            more: &[
                "{b.l} came to the funeral. He stood at the back and left before the end, and somebody saw him in the parking lot, talking to nobody. It looked like an apology. It may have been the last word.",
            ],
            ends: &["If there is someone you have been meaning to telephone, do it tonight."],
            talk: None,
        },
        Trade => match e.n[0] {
            3 => Copy {
                heads: &[
                    "{a.l} Takes the Money and Goes to {B.c}",
                    "{a.l} Leaves the {A.n}",
                    "Goodbye, {a.l}",
                ],
                decks: &[
                    "Free Agent Signs with {B.n}",
                    "{A.c} Left with Memories and a Locker",
                ],
                leads: &[
                    "{a} is a {B.nn}. He signed yesterday, held up the new shirt for the cameras, and said that it was not about the money. It was for a great deal of money.",
                    "The {A} offered {a} a great deal of money. The {B} offered him the same money and one more zero. He can count.",
                    "{a} thanked the fans of the {A} yesterday from the airport in {B.c}, where he now plays.",
                    "It took {a} four months to decide, nine lawyers to write it down and one minute to put on the new cap. He has left the {A} for the {B}.",
                ],
                more: &[
                    "{skip} heard it on the car radio and drove around the block twice.",
                    "The {A} say that they made a fair offer. His agent says that he has framed it.",
                    "In {A.c} they had seen it coming. A boy on Elm Street has already painted out the number on his garage door.",
                ],
                ends: &[
                    "He comes back in May. Bring your voice.",
                    "Loyalty is a fine thing. It does not come with a signing bonus.",
                    "He said that he will always have a place in his heart for {A.c}. He has sold the one on Oak Street.",
                ],
                talk: Some(Mood::Trade),
            },
            _ => Copy {
                heads: &[
                    "{A.n} Trade {a.l}!",
                    "{a.l} Sent to {B.c}",
                    "Say It Isn't So: {a.l} Is Gone",
                ],
                decks: &[
                    "{b.l} Comes the Other Way; Switchboard on Fire",
                    "{boss.l} Calls It 'Good for the Club'",
                ],
                leads: &[
                    "The {A} traded {a} to the {B} last night for {b}. The telephone at this newspaper began to ring at 9:04 and has not stopped.",
                    "{a} learned from a taxi driver that he no longer plays for the {A}. He is a {B.nn} now. The driver would not take a tip.",
                    "They were painting over the name of {a} at {park} before he had cleaned out his locker. The {A} have sent him to the {B} for {b}.",
                    "At supper {a} was still one of ours. By the time the dishes were dry, the {A} had traded him to the {B} for {b}.",
                    "{a} for {b}. Say it twice. It does not get any better. The {A} have made a trade with the {B}, and this city has made up its mind about it.",
                    "The {A} and the {B} have traded headaches. {a} goes, {b} comes, and two sets of children will need new baseball shirts by spring.",
                ],
                more: &[
                    "{boss}, who owns the club, called it a baseball decision. A woman outside {park} had another word for it, and spelled it for our reporter.",
                    "{skip}, the manager, said that he had been told at breakfast. He had ordered eggs. He did not finish them.",
                    "{boss} went in by the side door this morning and out by the window, or so we are told by the man who owns the window.",
                    "A barber on Third Street has taken the picture of {a.l} out of his window and put up a picture of a fish.",
                ],
                ends: &[
                    "{b.l} is a good ballplayer. It is not his fault that he is not {a.l}.",
                    "Somebody will be right about this. We will let you know.",
                    "In {B.c} they are telling the same story with the names the other way round.",
                    "Trades are judged in five years. This one was judged by breakfast.",
                ],
                talk: Some(Mood::Trade),
            },
        },
        Holdout => Copy {
            heads: &["{a.l} Stays Home", "No Pay, No Play, Says {a.l}"],
            decks: &["Star Spends Spring Painting His Barn"],
            leads: &[
                "The {A} are in camp. {a} is on his porch in {a.home}, and he says that the view is fine. He wants more money. {boss} wants him to want less.",
            ],
            more: &[
                "The club mailed him a contract. He mailed it back with the spelling corrected.",
            ],
            ends: &["The barn, we are told, looks very good."],
            talk: Some(Mood::Trade),
        },
        Service => Copy {
            heads: &["{a.l} Puts Down His Bat", "So Long for Now, {a.l}"],
            decks: &["{A.n} Star Reports for Duty"],
            leads: &[
                "{a} cleaned out his locker at {park} yesterday and left for the service. He gave his glove to the clubhouse man and told him to keep it oiled.",
            ],
            more: &["He is {a.age}. These would have been his best summers."],
            ends: &["His name will stay over the locker."],
            talk: None,
        },
        Injury => Copy {
            heads: &[
                "{a.l} Hurt; Don't Ask How",
                "{a.l} Will Miss Time After Mishap",
            ],
            decks: &["Club Doctor 'Has Never Seen One Like It'"],
            leads: &[
                "{a} of the {A} {s0}. He will be out for part of next season, and he would like people to stop asking him to show them.",
            ],
            more: &[
                "{skip} was given the news at supper. He put down his fork and was quiet for some time.",
            ],
            ends: &[
                "Get-well cards may be sent to the club. The humorous ones have already arrived.",
            ],
            talk: Some(Mood::Trouble),
        },
        Comeback => Copy {
            heads: &["Look Who's Back", "{a.l} Returns, and How"],
            decks: &["Doctors Had Told Him to Try Golf"],
            leads: &[
                "They told {a} that he was finished. He nodded, thanked them, and went to work. This spring he is playing as if somebody had made him angry.",
            ],
            more: &[
                "For a year he threw a ball against his barn before sunrise. The barn has retired.",
            ],
            ends: &["He was asked if it still hurts. 'Only when I read the papers,' he said."],
            talk: Some(Mood::Feat),
        },
        Scandal => match s {
            "gambling" => Copy {
                heads: &["Banned for Life", "{a.l} Out of Baseball"],
                decks: &["Commissioner Acts on Betting Charge; {A.c} in Shock"],
                leads: &[
                    "{a} will never play another game. The commissioner banned him for life yesterday for betting on baseball. The hearing took forty minutes.",
                ],
                more: &[
                    "He denies it. He stood on the steps in the rain without a hat and said so, to anyone who would write it down. We wrote it down.",
                ],
                ends: &["At {park} a workman took his name off the wall. It left a clean place."],
                talk: Some(Mood::Trouble),
            },
            _ => Copy {
                heads: &[
                    "Caught! {a.l} Sits Out {n0}",
                    "Something Slippery in {A.c}",
                    "{a.l} Has Some Explaining to Do",
                ],
                decks: &[
                    "Umpires Hold Up the Evidence; Crowd Holds Its Nose",
                    "'I Was Holding It for a Friend'",
                ],
                leads: &["{trick}"],
                more: &[
                    "The league gave him {n0} games. Three rival managers say that they knew it all along. Asked why they had said nothing, all three looked at their own pitchers.",
                ],
                ends: &["Nobody else in baseball does this, of course. We asked them."],
                talk: Some(Mood::Trouble),
            },
        },
        Pardon => Copy {
            heads: &["{a.l} Was Innocent", "The Witness Lied"],
            decks: &["Name Cleared After All These Years"],
            leads: &[
                "The commissioner signed one sheet of paper yesterday and gave {a} his name back. The only witness against him had made it up, and had written so in a letter to be opened after his death.",
            ],
            more: &["{pardon}"],
            ends: &["A clean name is a fine thing. So were the years."],
            talk: None,
        },
        Mentor => return None,
        Goat => Copy {
            heads: &["Oh, {a.g}", "One Play", "{a.l} Will Hear About This"],
            decks: &["A Whole Season Gone in Two Seconds"],
            leads: &["{muff}"],
            more: &[
                "He sat at his locker until every question had been asked. Then he asked if anyone needed a ride. Nobody in this town should forget that part, but they will.",
            ],
            ends: &[
                "He had played a hundred and sixty clean games. We looked it up, because nobody else is going to.",
                "There is a tavern on Fourth Street with his picture on the wall. This morning it is facing the other way.",
            ],
            talk: Some(Mood::Trouble),
        },
        Redemption => Copy {
            heads: &["{a.l} Forgiven", "The Goat Has His Day"],
            decks: &["Man Who Lost It Once Wins It Now"],
            leads: &[
                "Every ballplayer who makes a mistake in October dreams of another October. Most never get one. {a} got his last night.",
            ],
            more: &[
                "When it was over he did not jump or shout. He walked to the exact place where he had stood for the old mistake, scratched a line in the dirt with his shoe, and walked off.",
            ],
            ends: &["Turn the picture around on Fourth Street."],
            talk: Some(Mood::Win),
        },
        Kin if e.n[0] == 0 => Copy {
            heads: &["Another {a.l}", "Like Father", "{a.l} Junior Division"],
            decks: &["Son of {b.g} Plays First Game"],
            leads: &[
                "There is a {a.l} in uniform again. {a}, son of {b}, played his first game for the {A} yesterday, and a man in the third row had to sit down.",
                "The scoreboard at {park} said {a.l}, and for a moment nobody over forty knew what year it was. It is {a} this time, the son of {b}, and he plays for the {A}.",
                "{a} of the {A} has his father's shoulders, his father's walk and, the pitchers hope, his father's trouble with the low pitch. The father is {b}.",
            ],
            more: &[
                "The father was in the park. He kept his hat over his face for the first at-bat and asked his wife what had happened.",
            ],
            ends: &[
                "Somebody asked the son for his father's autograph. He signed it. He has been practicing for years.",
                "The old man said that the boy stood too close to the plate. He has said so since the boy was six.",
                "'He has his mother's eyes,' said the father. 'Thank God. I never saw the curve.'",
            ],
            talk: None,
        },
        Kin => Copy {
            heads: &[
                "{a.l} Brothers Both in the Big Leagues",
                "Now There Are Two",
                "Another {a.l} in the Family Business",
            ],
            decks: &[
                "Mother to Need Two Tickets",
                "Older Brother Offers Advice, Unasked",
            ],
            leads: &[
                "{a} has joined the {A}, which means that both {a.l} brothers are now in the big leagues. The other is {b}, who taught him everything except how to lose gracefully.",
                "For ten years {a} wore the shirts that {b} had grown out of. Yesterday the {A} gave him one of his own. Two brothers are now in the big leagues.",
                "If you hear someone shout '{a.l}!' at a ballpark this summer, ask which. {b} has been in the big leagues for some time. His brother {a} has just joined the {A}.",
            ],
            more: &[
                "They have agreed not to talk about baseball at home. This has made home very quiet.",
                "Their father built one bat for the two of them. He says that he cut it too short for both, to be fair.",
                "Asked which of them is better, their mother said that the third boy, who sells insurance, was the real athlete.",
            ],
            ends: &[
                "Thanksgiving should be interesting.",
                "They meet in June. Their mother will wear a hat with no letter on it.",
                "There is a sister, too. We are told that she has the best arm of the three.",
            ],
            talk: None,
        },
        Prank => Copy {
            heads: &["{A.n} Clubhouse in Uproar", "Not Funny, Says {b.l}"],
            decks: &["{a.l} Denies Everything, Laughs"],
            leads: &[
                "Somebody {s0}. Suspicion fell on {b}. Investigators, meaning everybody, now believe that it was {a}.",
            ],
            more: &[
                "{skip} called a meeting to say that it must never happen again. He was seen going behind a door to laugh.",
            ],
            ends: &["{b.l} is said to be planning something. It is said to involve paint."],
            talk: Some(Mood::Odd),
        },
        Habit => Copy {
            heads: &["The Strange Ways of {a.l}", "Don't Ask {a.l} Why"],
            decks: &["Whatever He Is Doing, It Works"],
            leads: &[
                "Every ballplayer has his habits. {a} of the {A} has one more than most: he {s0}.",
            ],
            more: &["A teammate tried to stop him once. That was the day they lost by nine."],
            ends: &["Science has no explanation. Science does not have to face him on Saturday."],
            talk: Some(Mood::Odd),
        },
        Fired => Copy {
            heads: &["{a.l} Is Out", "{A.n} Fire {a.l}", "Ax Falls in {A.c}"],
            decks: &["{b.l}: 'I Have Complete Faith in the Next Man'"],
            leads: &[
                "{b} fired {a} as manager of the {A} yesterday, a week after calling his job safe. The club won {n0} and lost {n1}.",
            ],
            more: &[
                "{a.l} left by the front gate with a cardboard box and a potted plant. He told the parking attendant that the plant had been the best thing in the bullpen.",
            ],
            ends: &["Managers are hired to be fired. This one took it better than most."],
            talk: Some(Mood::Loss),
        },
        Hired => Copy {
            heads: &["{a.l} Takes Over {A.n}", "Old Star, New Job"],
            decks: &["Will Manage from the Bench; Knees Will Not Allow Otherwise"],
            leads: &[
                "{a} has worn a lot of dirt in this game. Yesterday the {A} gave him a lineup card and a chair. He is their new manager.",
            ],
            more: &[
                "His first rule: be on time. His second: do not ask him about his own statistics. He told us his statistics.",
            ],
            ends: &[
                "Great players seldom make great managers. He says that he has heard that, and would we like to see his arm.",
            ],
            talk: None,
        },
        Owner => Copy {
            heads: &[
                "{A.n} Have a New Owner",
                "{a.l} Buys a Ball Club and a Headache",
            ],
            decks: &["{b.l} Era Ends in {A.c}"],
            leads: &[
                "The {A} belong to {a} this morning. {b}, who owned the club through good years and the other kind, is out of the front office for good.",
            ],
            more: &[
                "The new owner promised a winner, cleaner washrooms and cheaper peanuts. Two of the three, we are told, will take time.",
            ],
            ends: &["We will save this page and read it back to {a.him} in five years."],
            talk: None,
        },
        Retirement => Copy {
            heads: &[
                "{a.l} Calls It a Career",
                "One Last Bow for {a.l}",
                "The Last of {a.l}",
            ],
            decks: &["{n0} Seasons, and Not One He Would Give Back"],
            leads: &[
                "{a} took off his spikes yesterday, knocked them together, and looked at the dirt that fell out. 'That's all of it,' he said. He had played for {n0} seasons.",
                "After {n0} seasons, {a} is going home. He said it in four sentences and then helped the grounds crew with the tarpaulin.",
                "{a} knew that it was time when the bat boy called him 'sir.' He has played {n0} seasons, and there will not be another.",
                "They gave {a} a rocking chair at home plate yesterday. He sat in it, rocked twice, and said that it was not as bad as he had feared. {n0} seasons are enough.",
                "The last time up, {a} looked at the stands for so long that the umpire took off his mask and looked, too. Nobody hurried them. After {n0} seasons, he is done.",
            ],
            more: &["{career}"],
            ends: &[
                "He says that he will fish. He has never fished. He looks forward to being bad at something.",
                "On the way out he turned off the lights in the clubhouse. He had always wanted to.",
                "Asked what he would do in the morning, he said, 'Not run.'",
                "Somebody will wear his number next year. It will look too big.",
                "He asked if he could keep the stool from his locker. They gave him the locker.",
            ],
            talk: Some(Mood::Honor),
        },
        HallClass => Copy {
            heads: &[
                "The Doors Open for {a.l}",
                "{a.l} Voted In",
                "Hall of Fame Calls {a.l}",
                "Make Room on the Wall",
                "{a.l} Goes In",
                "Bronze for {a.l}",
            ],
            decks: &["{classdeck}", "{career1}"],
            leads: &[
                "The telephone rang at the home of {a} yesterday afternoon. {a.He} let it ring three times, {a.he} said, to be sure that it was real. The writers had voted {a.him} into the Hall of Fame.",
                "{a} was up a ladder, cleaning leaves out of a gutter, when his neighbor ran across the lawn with the news. The writers have voted him into the Hall of Fame. He finished the gutter.",
                "They found {a} in the back row of a movie house to tell him. He is in the Hall of Fame. He asked if he could see the end of the picture first.",
                "Nobody in {hall} has to ask how to spell {a.l} any more. It will be on the wall. The writers voted {a} into the Hall of Fame yesterday.",
                "{a} says that he was not waiting for the telephone. His wife says that he had been polishing it since Thursday. It rang at last. He is in the Hall of Fame.",
                "Some boys in this town still bat the way {a} did, and most of them do not know why. They can now go and look at the plaque.",
                "It took an hour to count the votes for the Hall of Fame and one minute to tell {a}. He said thank you, put down the telephone, and went out to stand in the yard for a while.",
            ],
            more: &["{career}"],
            ends: &[
                "The plaque will be bronze. The memories, as always, are getting better every year.",
                "He has asked that the plaque not mention the shoes. We said that we would pass it on.",
                "The ceremony is in July. Bring a chair and a handkerchief.",
                "Pitchers and hitters from three decades have already asked where they will be sitting, and next to whom.",
                "They will ask him what his secret was. He has been telling people for years. It was hitting the ball, or missing the bat, depending on the day.",
            ],
            talk: Some(Mood::Honor),
        },
        Snub => Copy {
            heads: &["{a.l} Kept Waiting", "Not This Year, {a.g}"],
            decks: &["Falls Just Short with {pct}%"],
            leads: &[
                "{a} needed three votes out of four. He got {pct}%. The Hall of Fame will have to do without him for now, and he will have to do without it.",
            ],
            more: &[
                "{writer} of the {paper} did not vote for him and is not sorry. 'He once threw my hat out of a train,' {snub} said.",
            ],
            ends: &["Numbers do not carry grudges. Voters do."],
            talk: Some(Mood::Loss),
        },
        Death => Copy {
            heads: &[
                "{a.l}, {n0}, Is Gone",
                "The Last Out for {a.l}",
                "Farewell to {a.g}",
            ],
            decks: &["{career1}"],
            leads: &[
                "{a} died yesterday at the age of {n0}. He was born in {a.home}, and there was a glove in the room.",
                "{a}, who made a good many summers better, died yesterday. {a.He} was {n0}.",
                "The radio said it between two songs. {a} is dead at {n0}. In a diner on Main Street a man asked for the sound to be turned down, and nobody minded.",
                "{a} has died at {n0}. His daughter says that he had the game on. He was ahead when he fell asleep.",
            ],
            more: &["{career}"],
            ends: &[
                "The flag at {park} was at half staff last night. Somebody had put a ball on home plate.",
                "He asked to be buried on the first-base side.",
                "They will tell his stories at the wake, and by the end of the night he will have hit one or two that he never did. Let him.",
                "He once told us that he did not want a fuss. We are sorry. We are making one.",
            ],
            talk: None,
        },
        Fan => Copy {
            heads: &["The Best Seat in {A.c}", "Everybody Knows {a.l}"],
            decks: &["The {A.n} Have Many Fans. They Have One Like This"],
            leads: &[
                "If you have been to {park}, you have met {a}, or at least heard {a.him}. This is the fan who {s0}.",
            ],
            more: &[
                "{a.He} has missed one home game in six years, for a funeral, and says that the deceased would have understood.",
            ],
            ends: &[
                "The club once offered a better seat. {a.He} asked what was wrong with this one.",
            ],
            talk: None,
        },
        Curse if e.who.is_empty() => Copy {
            heads: &["Bad Luck Moves In", "{s0}?"],
            decks: &["Club Laughs It Off; Older Fans Do Not"],
            leads: &["{s1}"],
            more: &[
                "{boss} called it nonsense. That evening a foul ball broke {bosshis} office window.",
            ],
            ends: &["We do not believe in curses. We are only writing down the date."],
            talk: None,
        },
        Curse => Copy {
            heads: &["{s0}?", "They Will Be Sorry"],
            decks: &["Fans Say Trade Will Haunt the {A.n}"],
            leads: &[
                "It began as a joke on a bedsheet. It hung from a bridge in {A.c} on Christmas Eve, and it said: THE {Acap} WILL NOT WIN AGAIN. By morning people were calling it {s0}.",
            ],
            more: &[
                "{boss}, who sent {a} away, was asked about it at church. The choir stopped to listen.",
            ],
            ends: &["We do not believe in curses. We are only writing down the date."],
            talk: None,
        },
        CurseEcho => Copy {
            heads: &[
                "{s0} Lives",
                "Again! Again!",
                "There Is No Other Explanation",
            ],
            decks: &["{n0} Years and Counting"],
            leads: &[
                "Reasonable people do not believe in {s0}. Reasonable people were hard to find in {A.c} this morning. The {A} have lost the final, {w0} years after it all began.",
            ],
            more: &["{echo}"],
            ends: &[
                "A priest, a rabbi and a plumber have offered to look at the ballpark. The club has accepted all three.",
            ],
            talk: None,
        },
        CurseBroken => Copy {
            heads: &["The Curse Is Dead", "{s0}: Rest in Peace", "{A.c} Is Free"],
            decks: &[
                "{n0} Years End in One Night",
                "Priest, Plumber and Second Baseman All Claim Credit",
            ],
            leads: &[
                "They carried a small coffin down the main street of {A.c} at dawn. It was labeled {s0}, and it was {n0} years old. Six thousand people came to the funeral, and nobody has ever been so happy at one.",
                "When the last out was made, an old man in section 11 did not shout. He took a folded paper from his wallet, read it, and tore it up. It said {s0}, with a date {n0} years ago.",
                "{s0} is over. It lived for {n0} years in {A.c}, ate at every table and was blamed for the weather. The {A} buried it last night.",
            ],
            more: &["{echo}"],
            ends: &[
                "What will they talk about now?",
                "A man on Main Street is already selling pieces of the curse. They look a great deal like pieces of a chair.",
                "Some say that there never was a curse. They did not say so last week.",
            ],
            talk: Some(Mood::Win),
        },
        RelicMade => Copy {
            heads: &["{a.l} Has a New Friend", "Meet {relicplain}"],
            decks: &["{A.n} Star Will Not Play Without It"],
            leads: &["{relicmade}"],
            more: &["He sleeps with it on the road. The hotel charged him for two."],
            ends: &["We asked to touch it. We were told no by three different people."],
            talk: Some(Mood::Odd),
        },
        RelicPassed => return None,
        RelicLost => Copy {
            heads: &[
                "Have You Seen {relicplain}?",
                "Reward Offered for {relicplain}",
            ],
            decks: &["{a.l} Beside Himself; No Questions Asked"],
            leads: &["{relic} is gone. The famous {what} was {s0}, and {a} has not smiled since."],
            more: &[
                "The club has put up a reward of fifty dollars and four box seats. So far it has received eleven {what}s, none of them the right one.",
            ],
            ends: &["If you have it, bring it to Gate 2. Nobody will look at your face."],
            talk: Some(Mood::Trouble),
        },
        RelicFound => Copy {
            heads: &["{relicplain} Found!", "{n1} Years Later, There It Was"],
            decks: &["Missing Treasure Turns Up"],
            leads: &[
                "{a} was not looking for {relic}. Nobody was, any more. It had been gone for {n1} years when it turned up {s0}.",
            ],
            more: &[
                "An expert came from {hall}, looked at it for an hour, took off his glasses, and asked for a glass of water. It belonged to {b}.",
            ],
            ends: &["It goes to the Hall of Fame. {a.l} asked for two tickets and a sandwich."],
            talk: None,
        },
        OddGame => Copy {
            heads: &["{odd}"],
            decks: &[
                "Strange Day at {park}",
                "Umpires Consult Rule Book, Find Nothing",
                "You Had to Be There",
            ],
            leads: &["{oddstory}"],
            more: &[
                "{oddscore} Not one person in the stands could tell you the score without looking it up.",
                "{oddscore} The official scorer has asked for a new pencil and a day off.",
            ],
            ends: &[
                "Baseball has been played for a very long time, and still, now and then, it has a new idea.",
                "The league has promised to look into it. We hope that it does not.",
            ],
            talk: None,
        },
    })
}

const TITLE_MORE: &[&str] = &["{final}"];
const TITLE_ENDS: &[&str] = &[
    "The parade is on Friday. Bring a hat you do not mind losing.",
    "By dawn somebody had put a cap on every statue in the city.",
    "{skip} was asked about next year. He said that he would like to finish this one first.",
    "They will be old men some day, and they will still have this.",
    "In {B.c} they are saying 'next year.' In {A.c}, for one winter, nobody has to.",
];

/// The final as the loser's city read it.
const LOSER_HEADS: &[&str] = &[
    "Next Year",
    "So Close",
    "It Hurts",
    "{B.n} Fall",
    "Well, We Had a Nice Summer",
    "Go Home, It's Over",
];
const LOSER_LEADS: &[&str] = &[
    "The {A} won. If you want to read about it, buy another newspaper.",
    "It was a good season until about ten o'clock last night.",
    "They turned out the lights at the park, and a good many people did not get up.",
    "Somebody has to lose the last game. This newspaper has checked, and it is always somebody. Last night it was the {B}.",
];
const LOSER_ENDS: &[&str] = &[
    "Pitchers and catchers report in one hundred and twenty days. We are counting.",
    "Bring in the porch chairs. Winter is here.",
    "The dog does not know that we lost. Go home and look at the dog.",
];

/// What people say, by what happened and by how they talk: country boy, grump, joker,
/// professor, showman, quiet man, gentleman, believer in signs.
pub(super) fn quote(mood: Mood, voice: u8, k: usize) -> &'static str {
    let all: [&[&str]; 8] = match mood {
        Mood::Win => [
            &[
                "Back home they'll ring the feed-store bell till it cracks.",
                "I just hit it and ran like the bull was loose.",
                "Coach said swing, so I swung.",
                "I'm fixing to sleep till planting time.",
            ],
            &[
                "About time. My feet hurt.",
                "Don't hug me.",
                "Now can I go home?",
                "We should have done it in five.",
            ],
            &[
                "I'd like to thank the other team for coming.",
                "My wife can stop pretending she knew we'd win.",
                "I was aiming for the parking lot. I left the windows down.",
                "The champagne's in my ears. Write bigger.",
            ],
            &[
                "Given enough Octobers, this was bound to happen. I am glad it was ours.",
                "He had shown me that pitch in June. I had written it down.",
                "We were the better club by a margin of about one pitch.",
                "I should like to see it again, slowly, with a pencil.",
            ],
            &[
                "You saw it! Everybody saw it! Tell the ones who didn't!",
                "I was born for a Tuesday night like that one.",
                "Tell the mayor to clear a street! Two streets!",
                "They'll name a sandwich after me by Friday.",
            ],
            &[
                "It's good.",
                "I don't have anything to say. I'm just going to sit here a while.",
                "We won.",
                "My dad was here.",
            ],
            &[
                "The other fellows played beautifully. We played one run better.",
                "I should like to thank the grounds crew. Nobody ever does.",
                "I keep thinking of the fellows who played here before and never had this.",
                "You must excuse me. I have to go and find my mother.",
            ],
            &[
                "I knew when I saw the moon come up over third base.",
                "I put my left shoe on first. That's all I'll tell you.",
                "Same socks since Labor Day. Don't stand too close.",
                "The usher in section 4 winked at me. She never winks.",
            ],
        ],
        Mood::Loss => [
            &[
                "You plant in the spring and some years the hail comes.",
                "I'll go home and fix that fence.",
            ],
            &[
                "Write whatever you want. You will anyway.",
                "I've got nothing to say, and that's on the record.",
            ],
            &[
                "On the bright side, I'm home for supper.",
                "I've been thrown out of better places.",
            ],
            &[
                "The evidence was against me. I would have reached a different finding.",
                "Over a long enough time, everybody is fired.",
            ],
            &[
                "This is not the last act! The curtain's not even down!",
                "They'll miss me by Thursday.",
            ],
            &["That's how it goes.", "I'd rather not."],
            &[
                "I bear nobody any ill will. I had a wonderful seat for a long time.",
                "They were courteous about it, and that is something.",
            ],
            &[
                "There was a crow on my car this morning. I knew.",
                "Should never have changed hotels.",
            ],
        ],
        Mood::Feat => [
            &[
                "Shoot, I was only trying not to embarrass my mama.",
                "Ball looked as big as a pumpkin.",
                "I had a good breakfast. I'd put that first.",
                "My uncle says he taught me that. He taught me to fish.",
            ],
            &[
                "I've had better days. Nobody wrote about them.",
                "It counts for one game. We play again tomorrow.",
                "You want to talk to somebody, talk to the fellow who has to clean it up.",
                "Ask me again when I'm hitting two hundred.",
            ],
            &[
                "I closed my eyes. I recommend it.",
                "I'd like to say it was skill. So I will. It was skill.",
                "I'd like to do it again tomorrow, but I've got a dentist.",
                "I asked for the ball. They told me it was evidence.",
            ],
            &[
                "Statistically it was unlikely. I try not to tell the ball that.",
                "I had noticed something in his wrist. I'll keep it to myself.",
                "One swing proves nothing. I admit that it was a pleasant swing.",
                "I changed one thing on Tuesday. I will not tell you which.",
            ],
            &[
                "Did you get my good side? They're both my good side.",
                "Somewhere a boy will pretend to be me tonight. Lucky boy.",
                "I told my barber this would happen! Ask my barber!",
                "If you missed it, I'll be describing it all winter.",
            ],
            &[
                "It went well.",
                "The catcher did most of it.",
                "Felt right.",
                "I'd like to see my kids now.",
            ],
            &[
                "I had eight other men out there. Kindly print their names, too.",
                "One is grateful, and a little embarrassed.",
                "It would be wrong to enjoy it too much. I am trying not to.",
                "The young man I beat today will have a day like this of his own. I should like to be there.",
            ],
            &[
                "I found a penny on the mound. Heads up.",
                "I'm not washing these socks. You can print that.",
                "I ate chicken. I'll be eating chicken till I die.",
                "My grandmother lit a candle. She won't say what for.",
            ],
        ],
        Mood::Feud => [
            &[
                "My granddad had a mule like him. We sold it.",
                "I got nothing against him that a mile of road wouldn't cure.",
                "I'd pull him out of a river. Then I'd put him back.",
                "He started it. My mama says that don't matter. It matters.",
            ],
            &[
                "Who? Never heard of him.",
                "I'll talk to him when he's dead. Maybe.",
                "I've said hello to lampposts I liked better.",
                "Ask him about it. No, don't. He'll talk.",
            ],
            &[
                "We're very close. I've asked them to move the lockers.",
                "He's got a face like a rain delay.",
                "I sent him a card. It was blank. He understood.",
                "We take turns not talking. It's his turn.",
            ],
            &[
                "We disagree on the facts. I have the facts.",
                "I have prepared a list. It is in order of date.",
                "I have no feelings in the matter. I have only a very good memory.",
                "He has his version. It is wrong in four places.",
            ],
            &[
                "This town isn't big enough! This COUNTRY isn't big enough!",
                "When they make the picture, I get to play me. He can play the horse.",
                "One day they'll put up a statue of me, and I want it facing AWAY from him.",
                "He's jealous. Wouldn't you be?",
            ],
            &[
                "No.",
                "He knows.",
                "We play ball. That's all we do.",
                "I'm not discussing it.",
            ],
            &[
                "I should prefer to say nothing. I should prefer he did likewise.",
                "I wish him well. Elsewhere.",
                "There are two sides to it, and I would ask you to print neither.",
                "I have never raised my voice to him. I shall not begin now. I should like to.",
            ],
            &[
                "He whistled in the clubhouse. You don't whistle in a clubhouse.",
                "There's a bad air around him. My aunt sees these things.",
                "I put salt in front of his locker. He knows why.",
                "Every time he says my name I lose a glove.",
            ],
        ],
        Mood::Trade => [
            &[
                "I'd just got the tomatoes in.",
                "They play ball there too, I guess.",
                "My dog's going to have to learn a whole new mailman.",
                "I never been that far without a cow in the truck.",
            ],
            &[
                "Nineteen road trips with those people. Not a card.",
                "I found out from the radio. The RADIO.",
                "They shook my hand. I counted my fingers.",
                "It's a job. You get sent places.",
            ],
            &[
                "I've been traded for a man who once ran the wrong way. I'm flattered.",
                "I left my good umbrella there. That's the part that hurts.",
                "I went in to ask for a raise and came out with a map.",
                "The good news is I never learned to spell the old city.",
            ],
            &[
                "A club is a business. I had simply hoped to be a better investment.",
                "I've read the contract twice. The commas are against me.",
                "I looked up the city. It has a library.",
                "They valued me at one outfielder and a sum of money. I'd have asked for two outfielders.",
            ],
            &[
                "Tell them I'm bringing my own spotlight!",
                "They've traded away the show and kept the popcorn.",
                "That town has no idea what's about to hit it!",
                "I'll need a bigger hat there. I looked it up.",
            ],
            &[
                "I'll pack.",
                "All right.",
                "It's a ball club. I play ball.",
                "My wife cried. I didn't. Much.",
            ],
            &[
                "I was treated kindly there, and I shall miss the people very much.",
                "I'd like to say goodbye to the fans properly. Would you print that?",
                "I have written to every man on the club. It took most of the night.",
                "The new people have been very kind. They have already sent a fruit basket.",
            ],
            &[
                "I dreamed about a suitcase on Sunday.",
                "Thirteen letters in the new manager's name. I'll have to do something about that.",
                "I've got to find out which foot they step out with over there.",
                "I left my horseshoe over the door for the next man. He'll need it.",
            ],
        ],
        Mood::Trouble => [
            &[
                "I feel about as low as a snake in a wheel rut.",
                "I got no excuse. If I did I'd be ashamed of it.",
            ],
            &[
                "What do you want, tears?",
                "Everybody's done it. Print that. Then print their names.",
            ],
            &[
                "If you find my dignity, it's a size forty-two.",
                "My mother called. She asked if we were related.",
            ],
            &[
                "I have gone over it many times. It does not improve.",
                "The mistake took one second. The explaining will take fifty years.",
            ],
            &[
                "Even the great ones stumble! That's what makes it a STORY!",
                "I'll be back, and I'll have a better hat.",
            ],
            &["It was me. That's all.", "I'm sorry."],
            &[
                "The fault is mine, and I would thank you to leave the others out of it.",
                "I should like to apologize to anyone who paid for a ticket.",
            ],
            &[
                "I stepped on the line. I felt it, and I kept going.",
                "Somebody moved my horseshoe.",
            ],
        ],
        Mood::Honor => [
            &[
                "Not bad for a fella who couldn't milk straight.",
                "I wish my dad could've seen it. He'd have told me to stand up straight.",
                "They're going to put my face in bronze. I told them to do it from far off.",
                "I'd trade it for one more Tuesday in July.",
            ],
            &[
                "Took you long enough.",
                "I'm not crying. It's the carpet.",
                "It's a wall. I've run into better ones.",
                "Is there food?",
            ],
            &[
                "I always knew I'd end up on a wall somewhere. I thought it'd be the post office.",
                "I'd like to thank my knees, who couldn't be here tonight.",
                "I'm told the plaque can't be returned. I kept the box anyway.",
                "My grandson asked if I was famous. I said, 'Only on the wall.'",
            ],
            &[
                "It is an odd thing to be remembered. One should try to deserve it afterward.",
                "I counted once. I failed about ten thousand times. They're giving me a prize for the rest.",
                "Somebody will read that plaque in a hundred years and get the wrong idea. I have written to the engraver.",
                "Memory is generous. I intend to thank it and sit down.",
            ],
            &[
                "Make the statue bigger.",
                "Thank you! Thank you! No, please, keep going!",
                "I wrote four speeches. You'll be hearing all four.",
                "About the lighting on that plaque. I have notes.",
            ],
            &[
                "Thank you.",
                "I liked it. All of it.",
                "It was a good life.",
                "I'd just like to say thanks to my brother.",
            ],
            &[
                "I played with better men than I was. They made me look well.",
                "I hope I left the place tidy.",
                "I shall think tonight of the bus drivers, the cooks and the men who dragged the infield.",
                "It belongs to my wife. She did the difficult part.",
            ],
            &[
                "A luna moth landed on my hat the day I signed. That was the sign.",
                "I still have the first penny. It's in my shoe right now.",
                "I touched the door frame on the way in. Old habit. Somebody ought to.",
                "There are nine steps up to the door. I took it as a good sign.",
            ],
        ],
        Mood::Odd => [
            &[
                "I seen stranger things in the barn, but not many.",
                "My cousin does the same and he's a deputy.",
            ],
            &["Leave me alone about it.", "It works. Next question."],
            &[
                "The secret is not telling anyone. So: I told everyone.",
                "It's not the strangest thing in this clubhouse. Have you met our catcher?",
            ],
            &[
                "There's no evidence it helps. There's no evidence it doesn't, and I've looked.",
                "It is a matter of routine. The routine happens to be peculiar.",
            ],
            &[
                "Wait till you see what I do for the playoffs!",
                "Genius looks funny from the cheap seats.",
            ],
            &["I like it.", "It's nothing."],
            &[
                "I should hate to make a fuss about it.",
                "It harms nobody, and it seems to please the children.",
            ],
            &[
                "Don't laugh. The last man who laughed is in the minor leagues.",
                "I can't explain it to you. It isn't allowed.",
            ],
        ],
    };
    let from = all[voice as usize % 8];
    from[k % from.len()]
}

/// How somebody says it.
fn said(voice: u8, k: usize) -> &'static str {
    const WAYS: [&[&str]; 8] = [
        &[
            "said {}, turning his cap around",
            "said {}, looking for somewhere to put his hands",
        ],
        &["snapped {}", "said {} without looking up"],
        &[
            "said {}, and waited for the laugh",
            "said {}, straight-faced",
        ],
        &[
            "said {}, and looked for his notebook",
            "said {} after some thought",
        ],
        &[
            "shouted {} to nobody in particular",
            "said {}, with both arms out",
        ],
        &[
            "said {}. That was the whole interview",
            "{} said, and then nothing more",
        ],
        &[
            "said {}, who thanked us for coming",
            "said {}, holding the door for our reporter",
        ],
        &[
            "said {}, tapping the wood of the door twice",
            "said {}, and turned his chair around once",
        ],
    ];
    WAYS[voice as usize % 8][k % 2]
}

/// The issues in the archive: every event with a story. The second value is true for the
/// loser's paper after a final.
pub(super) fn issues(h: &History) -> Vec<(EventId, bool)> {
    let mut out = Vec::new();
    for (i, e) in h.events.iter().enumerate() {
        let small = match e.k {
            Retirement | Death => h.people[e.who[0] as usize].score() < 520,
            // A trade that nobody minded has no front page.
            Trade => e.why.is_none() && h.people[e.who[0] as usize].score() < 330,
            Hired => e.n[0] == 0,
            Owner => i % 3 != 0,
            Rookie => i % 2 == 0,
            _ => false,
        };
        if !small && copy(e).is_some() {
            out.push((i as EventId, false));
            if e.k == Title {
                out.push((i as EventId, true));
            }
        }
    }
    out
}

pub(super) fn headline(h: &History, id: EventId, loser: bool) -> String {
    let e = &h.events[id as usize];
    let head = if loser {
        turn(h, id, 1, LOSER_HEADS)
    } else {
        copy(e).map_or("", |c| turn(h, id, 0, c.heads))
    };
    let text = plain(&put(h, id, head));
    // Loud capitals went out of fashion, except for the final.
    if e.y < 1962 || e.k == Title {
        text.to_uppercase()
    } else {
        text
    }
}

/// Which club's city printed it, and the newspaper. League news comes from the city of the last
/// club that had some.
pub(super) fn printed_by(h: &History, id: EventId, loser: bool) -> u8 {
    let e = &h.events[id as usize];
    if loser {
        return e.clubs[1];
    }
    let of_person = || {
        e.who
            .first()
            .and_then(|p| h.people[*p as usize].main_club())
    };
    e.clubs
        .first()
        .copied()
        .or_else(of_person)
        .unwrap_or_else(|| {
            let on = &h.season(e.y).table;
            on[id as usize % on.len()].0
        })
}

/// [`fill`], and the longer pieces that only a newspaper needs.
fn put(h: &History, id: EventId, template: &str) -> String {
    let e = &h.events[id as usize];
    let mut t = template.to_string();
    let person0 = e.who.first().map(|p| &h.people[*p as usize]);
    let mut swap = |key: &str, text: &dyn Fn() -> String| {
        if t.contains(key) {
            t = t.replace(key, &text());
        }
    };
    let bare = |s: &str| s.strip_prefix("the ").unwrap_or(s).to_string();
    swap("{cupcap}", &|| tell::capital(&h.cup));
    swap("{longwait}", &|| {
        match e.y - h.clubs[e.clubs[0] as usize].names[0].0 {
            0..=4 => "{A.c} has hardly learned how to spell the players' names, and already it has a parade to plan.",
            5..=25 => "{A.c} has waited since the club was born for this, and last night it came.",
            _ => "There are grandfathers in {A.c} who had never seen this. Now they have, and so have their grandsons, who were allowed to stay up.",
        }
        .to_string()
    });
    swap("{games}", &|| (e.n[0] + e.n[1]).to_string());
    swap("{Acap}", &|| h.club_name(e.clubs[0], e.y).1.to_uppercase());
    // One man of a club: the nicknames that end in s lose it.
    swap("{B.nn}", &|| {
        let n = h.club_name(e.clubs[1], e.y).1;
        n.strip_suffix("men")
            .map(|x| format!("{x}man"))
            .or_else(|| n.strip_suffix('s').map(str::to_string))
            .unwrap_or_else(|| format!("member of the {n}"))
    });
    swap("{s0cap}", &|| {
        title_case(&format!("- {}", e.s[0]))[2..].to_string()
    });
    swap("{pct}", &|| tenths(e.n[0]));
    swap("{stat}", &|| {
        if e.k == Milestone {
            world::MILESTONES[e.n[0] as usize].3.into()
        } else {
            world::MARKS[e.n[0] as usize].3.into()
        }
    });
    swap("{oldyear}", &|| e.n[3].to_string());
    swap("{span}", &|| match e.y as i32 - e.n[3] {
        1 => "one year".into(),
        n => format!("{} years", number(n)),
    });
    swap("{bword}", &|| {
        let b = &h.people[e.who[1] as usize];
        if b.died.is_some_and(|d| d <= e.y) {
            format!(
                "He died in {}, and did not have to see it.",
                b.died.unwrap_or(e.y)
            )
        } else if b.temper > 25 {
            "Told of the news, he hung up the telephone.".into()
        } else {
            "He sent a telegram: 'Take good care of it.'"
                .replace("telegram", if e.y > 1985 { "message" } else { "telegram" })
        }
    });
    swap("{rulelead}", &|| tell::rule(&e.s[0]).0.to_string());
    swap("{ruletalk}", &|| tell::rule(&e.s[0]).1.to_string());
    swap("{rule}", &|| {
        title_case(&tell::rule(&e.s[0]).2.to_lowercase())
    });
    swap("{trick}", &|| {
        match e.s[0].as_str() {
            "spitball" => "The ball that {a} threw in the third inning did something that no ball should do, and the umpire went out to ask about it. In the glove he found a tin of grease. {a} said that it was for his hair. {a} was wearing a cap.",
            "cork" => "{a} swung hard in the fourth inning, and the bat came apart like a dry biscuit. The ball went to second base. The cork went everywhere. The umpire picked up a piece and asked if anyone had ordered wine.",
            "signs" => "For most of the season the {A} have hit at home as if they knew what was coming. They did. A boy with a mirror sat inside the scoreboard, and the man who had put him there, says the league, was {a}.",
            _ => "The umpire asked {a} to take off his cap in the fifth inning, and the cap would not come off. It was the paste. There was enough of it under the bill, says the league, to hang a door.",
        }
        .to_string()
    });
    swap("{muff}", &|| {
        match e.s[0].as_str() {
            "grounder" => "It was a slow ground ball, the kind that they hit to children. It rolled to {a}, and it rolled under {a}, and it rolled on into the winter. The {B} are champions, and the {A} are not.",
            "fly" => "The ball went up, and everyone in {A.c} began to put on their coats. {a} was under it. Then he was not. The sun had come around the corner of the grandstand, and the {A} had lost the final to the {B}.",
            "throw" => "All that {a} had to do was throw it to first base. He threw it to a dentist in row 11. Two men came home, and the {A} lost the final to the {B}.",
            "base" => "{a} was around second and halfway to glory when an infielder of the {B} called for the ball, walked to the bag and stepped on it. {a} had not. The {A} lost the final by the width of a shoe.",
            "bag" => "The ball went to the first baseman, the first baseman turned to first base, and there was nobody on it. {a} stood on the mound and watched. The {A} lost the final to the {B} with the ball in the right hands and the wrong place.",
            _ => "{skip} had one finger on the telephone. He wanted one more out from {a}. The next pitch was straight and slow and right down the middle, and the {A} lost the final to the {B}.",
        }
        .to_string()
    });
    swap("{pardon}", &|| {
        let p = person0.unwrap();
        match p.died {
            Some(d) if d < e.y => format!(
                "It came {} years too late for him. {} died in {d}. His family asked that the paper be read aloud at the ballpark.",
                e.y - d,
                p.family
            ),
            _ => format!(
                "{} is {} now. He read the paper twice, folded it, and asked what time the game was.",
                p.family,
                e.y - p.born
            ),
        }
    });
    swap("{classdeck}", &|| {
        if e.who.len() == 1 {
            "Writers' Vote Was Never in Doubt, Says Everyone Who Doubted".into()
        } else {
            format!(
                "{} Men Chosen in This Year's Class",
                tell::capital(&number(e.who.len() as i32))
            )
        }
    });
    swap("{snub}", &|| {
        h.holder(Job::Writer, e.clubs[0], e.y)
            .map_or("he", |w| {
                if h.people[w as usize].she {
                    "she"
                } else {
                    "he"
                }
            })
            .into()
    });
    swap("{bosshis}", &|| {
        h.holder(Job::Owner, e.clubs[0], e.y)
            .map_or("the", |w| {
                if h.people[w as usize].she {
                    "her"
                } else {
                    "his"
                }
            })
            .into()
    });
    swap("{boss.l}", &|| {
        h.holder(Job::Owner, e.clubs[0], e.y)
            .map_or("Owner".into(), |w| h.people[w as usize].family.clone())
    });
    swap("{career}", &|| {
        e.who
            .iter()
            .filter(|p| h.people[**p as usize].role.is_some())
            .map(|p| obituary(h, *p, e.y))
            .collect::<Vec<_>>()
            .join(" ")
    });
    swap("{career1}", &|| {
        tell::capital(&tell::career_line(person0.unwrap()))
    });
    swap("{relicplain}", &|| bare(&h.relics[e.n[0] as usize].name));
    swap("{relicmade}", &|| {
        let r = &h.relics[e.n[0] as usize];
        if r.what == "bat" {
            format!(
                "{{a}} of the {{A}} has a new bat, {}. He calls it {{relic}} and says good morning to it.",
                r.made
            )
        } else {
            "{a} of the {A} will tell you that it is only a {what}. Then he will ask you not to touch it. He calls it {relic}.".to_string()
        }
    });
    swap("{odd}", &|| words::ODD_GAMES[e.n[0] as usize].2.to_string());
    swap("{oddstory}", &|| {
        words::ODD_GAMES[e.n[0] as usize].1.to_string()
    });
    swap("{oddscore}", &|| {
        if e.n[1] > e.n[2] {
            "The {A} beat the {B}, {n1} to {n2}."
        } else {
            "The {B} beat the {A}, {n2} to {n1}."
        }
        .to_string()
    });
    swap("{final}", &|| the_last_play(h, id));
    swap("{echo}", &|| {
        let start = e.why.map_or(String::new(), |w| {
            let c = &h.events[w as usize];
            format!(
                "It goes back to {}. {}",
                year(c.y),
                if c.who.is_empty() {
                    c.s[1].clone()
                } else {
                    format!("That winter the club sent {} away.", person(h, c.who[0]))
                }
            )
        });
        let goat = if e.k == CurseEcho && !e.who.is_empty() {
            format!(" This time its instrument was {}.", person(h, e.who[0]))
        } else {
            String::new()
        };
        start + &goat
    });
    fill(h, e, &t)
}

/// How the last game of a final ended.
fn the_last_play(h: &History, id: EventId) -> String {
    let e = &h.events[id as usize];
    let Some(s) = h.season(e.y).series.last() else {
        return String::new();
    };
    let (w, l, innings) = *s.games.last().unwrap();
    let when = if innings > 9 {
        format!("the {}th inning", innings)
    } else {
        [
            "the ninth inning",
            "the eighth inning",
            "the seventh inning",
            "the eighth inning",
        ][id as usize % 4]
            .into()
    };
    let score = format!("{w} to {l}");
    match e.s[0].as_str() {
        "shutout" => format!(
            "The last game was {{a}}'s from the first pitch. He gave the {{B}} nothing and won it, {score}."
        ),
        "relief" => format!(
            "With two men on and the season on his fingertips, {{a}} came out of the bullpen and got the last three outs. The {{A}} won the last game, {score}."
        ),
        "homer" => format!(
            "It was {{a}} who ended it, with a home run in {when} that landed among people who will never buy a drink again. The {{A}} won the last game, {score}."
        ),
        "steal" => format!(
            "{{a}} stole second in {when}, went to third on the throw, and came home on a ground ball that a child could have fielded. The {{A}} won the last game, {score}."
        ),
        "double" => format!(
            "{{a}} hit a double off the wall in {when} and stood on second base with both hands on his head. The {{A}} won the last game, {score}."
        ),
        _ => format!(
            "{{a}} did it with a single in {when}, a small thing that fell in front of the center fielder and brought the house down. The {{A}} won the last game, {score}."
        ),
    }
}

/// A life in a paragraph.
fn obituary(h: &History, id: PersonId, y: u16) -> String {
    let p = &h.people[id as usize];
    let Some(main) = p.main_club() else {
        return String::new();
    };
    let titles = p
        .lines
        .iter()
        .filter(|l| l.0 <= y && h.season(l.0).champion == Some(l.1))
        .count();
    let mvps = h
        .seasons
        .iter()
        .filter(|s| s.awards.iter().any(|a| a.0 == 0 && a.2 == id))
        .count();
    let mut out = format!(
        "{} played from {} to {}, most of all for the {}, and left behind {}.",
        person(h, id),
        p.first().unwrap_or(y),
        p.last().unwrap_or(y),
        club(h, main, p.last().unwrap_or(y)),
        tell::career_line(p)
    );
    match (titles, mvps) {
        (0, 0) => {}
        (0, m) => {
            out += &format!(
                " He was the most valuable player {}, and never a champion.",
                times(m)
            )
        }
        (t, 0) => out += &format!(" He was a champion {}.", times(t)),
        (t, m) => {
            out += &format!(
                " He was a champion {} and the most valuable player {}.",
                times(t),
                times(m)
            )
        }
    }
    if let Some(n) = p.nick {
        out += &format!(
            " They called him {} because {}.",
            short(p),
            words::NICKNAMES[n as usize].1
        );
    }
    out
}

pub(super) fn times(n: usize) -> String {
    match n {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{} times", number(n as i32)),
    }
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .enumerate()
        .map(|(i, w)| {
            if i > 0
                && [
                    "a", "an", "the", "of", "in", "on", "to", "and", "for", "is", "at", "with",
                    "that",
                ]
                .contains(&w)
            {
                w.to_string()
            } else {
                tell::capital(w)
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the numbers say about the man in the story, and what led to it.
fn background(h: &History, id: EventId) -> Vec<String> {
    let e = &h.events[id as usize];
    let mut out = Vec::new();
    // A cause that the story has not told already.
    if let Some(w) = e.why.filter(|_| {
        !matches!(
            e.k,
            Curse | CurseEcho | CurseBroken | Goat | CalledShot | Record
        )
    }) {
        let c = &h.events[w as usize];
        let ago = e.y - c.y;
        let when = match ago {
            0 => "It began earlier this year.".to_string(),
            1 => format!("It goes back to last year, {}.", year(c.y)),
            n => format!("It goes back {} years, to {}.", number(n as i32), year(c.y)),
        };
        out.push(format!("{when} {}", line(h, w)));
    }
    if matches!(
        e.k,
        NoHitter
            | FourHomers
            | Strikeouts
            | Rookie
            | Trade
            | Feud
            | Holdout
            | Scandal
            | Habit
            | Brawl
            | Injury
            | RelicMade
            | CalledShot
    ) {
        let id = e.who[0];
        let p = &h.people[id as usize];
        // Until October the paper only knows last year.
        let (y, when) = if e.m < 10 {
            (e.y - 1, "last season")
        } else {
            (e.y, "this year")
        };
        if let Some(l) = season_line(p, y) {
            out.push(format!("{}, {}, had {l} {when}.", p.family, e.y - p.born));
        }
    }
    out
}

pub(super) fn paper(h: &History, id: EventId, loser: bool) -> Option<Paper> {
    let e = &h.events[id as usize];
    let c = copy(e)?;
    let at = printed_by(h, id, loser);
    // The city that lost its club prints that news.
    let then = if e.k == Move { e.y - 1 } else { e.y };
    let (city, _) = h.club_name(at, then);
    let mut body = Vec::new();
    let mut scores = Vec::new();
    if loser {
        body.push(put(h, id, turn(h, id, 1, LOSER_LEADS)));
        body.push(put(
            h,
            id,
            "The {A} took {cup}, {n0} games to {n1}. {final}",
        ));
        if let Some(w) = h
            .events
            .iter()
            .enumerate()
            .skip(id as usize)
            .take(6)
            .find(|(_, x)| x.y == e.y && matches!(x.k, Goat | CurseEcho))
            .map(|(i, _)| i)
        {
            body.push(line(h, w as EventId));
        }
        if let Some(star) = best_of(h, at, e.y) {
            let p = &h.people[star as usize];
            body.push(format!(
                "“{}” {}.",
                quote(Mood::Loss, p.voice, id as usize),
                said(p.voice, id as usize).replace("{}", &person(h, star))
            ));
        }
        body.push(put(h, id, turn(h, id, 2, LOSER_ENDS)));
    } else {
        body.push(put(h, id, turn(h, id, 0, c.leads)));
        body.push(put(h, id, turn(h, id, 1, c.more)));
        body.extend(background(h, id));
        if let Some(mood) = c.talk
            && let Some(&who) = e.who.first()
        {
            let p = &h.people[who as usize];
            // Two people of one voice do not use the same words in one year.
            let k = (who + id) as usize;
            let mut words = quote(mood, p.voice, k).to_string();
            if words.ends_with('.') {
                words.pop();
                words.push(',');
            }
            body.push(format!(
                "“{words}” {}.",
                said(p.voice, k).replace("{}", &person(h, who))
            ));
        }
        body.push(put(h, id, turn(h, id, 2, c.ends)));
    }
    if e.k == Title {
        let s = h.season(e.y).series.last()?;
        let (w, l) = (h.club_name(s.winner, e.y).1, h.club_name(s.loser, e.y).1);
        for (i, g) in s.games.iter().enumerate() {
            let extra = if g.2 > 9 {
                format!(" ({} innings)", g.2)
            } else {
                String::new()
            };
            scores.push(if g.0 > g.1 {
                format!("Game {}: {w} {}, {l} {}{extra}", i + 1, g.0, g.1)
            } else {
                format!("Game {}: {l} {}, {w} {}{extra}", i + 1, g.1, g.0)
            });
        }
    }
    let writer = h
        .holder(Job::Writer, at, then)
        .map_or("Our Own Reporter".to_string(), |w| person(h, w));
    // The two nearest stories of the year from somewhere else.
    let side = side_stories(h, id);
    let period = match e.y {
        ..1950 => 0,
        1950..1975 => 1,
        1975..2005 => 2,
        _ => 3,
    };
    let k = id as usize + at as usize * 3 + usize::from(loser);
    let ads = words::ADS[period];
    let writer_she = h
        .holder(Job::Writer, at, e.y)
        .is_some_and(|w| h.people[w as usize].she);
    Some(Paper {
        name: format!("The {city} {}", h.paper(at, then)),
        date: format!("{}, {}", tell::date(e), e.y),
        price: price(e.y).into(),
        weather: weather(e.m, k).into(),
        head: headline(h, id, loser),
        deck: if loser {
            put(h, id, "{A.n} Take It in {games}")
        } else {
            plain(&put(h, id, turn(h, id, 0, c.decks)))
        },
        by: writer,
        body: named_once(h, body.into_iter().filter(|p| !p.is_empty()).collect()),
        scores,
        side,
        ad: ads[k % ads.len()].into(),
        letter: words::LETTERS[(k * 5 + e.y as usize) % words::LETTERS.len()]
            .replace("{them}", if writer_she { "her" } else { "him" }),
    })
}

/// A story gives a full name, with its link, only once. After that a man goes by his family
/// name and a club by its nickname.
fn named_once(h: &History, body: Vec<String>) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    let tell = |link: &str, text: &str, seen: &mut Vec<String>| -> String {
        let first = !seen.iter().any(|s| s == link);
        if first {
            seen.push(link.to_string());
            return format!("[[{link}|{text}]]");
        }
        let id = link[1..].parse::<usize>().unwrap_or(0);
        match &link[..1] {
            "p" => {
                let p = &h.people[id];
                // Father and son in one story keep their given names.
                let alone = seen.iter().filter(|s| s.starts_with('p')).all(|s| {
                    s == link || h.people[s[1..].parse::<usize>().unwrap_or(0)].family != p.family
                });
                if alone { p.family.clone() } else { p.name() }
            }
            "c" => {
                let names = &h.clubs[id].names;
                names
                    .iter()
                    .map(|n| (&n.1, &n.2))
                    .find(|(city, nick)| text == format!("{city} {nick}"))
                    .map_or(text.to_string(), |n| n.1.clone())
            }
            _ => text.to_string(),
        }
    };
    body.into_iter()
        .map(|p| {
            let mut out = String::new();
            let mut rest = p.as_str();
            while let Some((before, link, text, after)) =
                rest.split_once("[[").and_then(|(b, r)| {
                    let (link, r) = r.split_once('|')?;
                    let (text, r) = r.split_once("]]")?;
                    Some((b, link, text, r))
                })
            {
                out.push_str(before);
                out.push_str(&tell(link, text, &mut seen));
                rest = after;
            }
            out + rest
        })
        .collect()
}

fn best_of(h: &History, c: u8, y: u16) -> Option<PersonId> {
    (0..h.people.len() as PersonId)
        .filter_map(|i| {
            h.people[i as usize]
                .lines
                .iter()
                .find(|l| l.0 == y && l.1 == c)
                .map(|l| (l.3, i))
        })
        .max_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)))
        .map(|x| x.1)
}

fn side_stories(h: &History, id: EventId) -> Vec<(String, String)> {
    let e = &h.events[id as usize];
    let mut near: Vec<EventId> = (0..h.events.len() as EventId)
        .filter(|i| {
            let x = &h.events[*i as usize];
            // Only what a reader of that day could know.
            *i < id && x.y == e.y && copy(x).is_some() && x.k != e.k && e.why != Some(*i)
        })
        .collect();
    near.reverse();
    near.truncate(2);
    near.into_iter()
        .map(|i| (headline(h, i, false), line(h, i)))
        .collect()
}

fn price(y: u16) -> &'static str {
    match y {
        ..1940 => "Two Cents",
        1940..1952 => "Five Cents",
        1952..1968 => "Ten Cents",
        1968..1980 => "20¢",
        1980..1995 => "35¢",
        1995..2008 => "75¢",
        2008..2018 => "$2.00",
        _ => "$4.00",
    }
}

fn weather(m: u8, k: usize) -> &'static str {
    let from: &[&str] = match m {
        12 | 1 | 2 => &[
            "Snow. Stay in.",
            "Cold, then colder.",
            "Gray. Good soup weather.",
            "Ice on the bridges.",
        ],
        3 | 4 => &[
            "Rain, clearing by the third inning.",
            "Windy. Hold your hat.",
            "Fair and cold.",
            "Mud.",
        ],
        5..=8 => &[
            "Hot. Ice extra.",
            "Fair and warm.",
            "Thunder after supper.",
            "Sunny; sun in left fielder's eyes.",
        ],
        _ => &[
            "Clear and cool.",
            "Leaves falling.",
            "Fog by the river.",
            "Cool; bring a blanket.",
        ],
    };
    from[k % from.len()]
}

/// Something that a template left behind: for the tests.
#[cfg(test)]
pub(super) fn is_unfinished(s: &str) -> bool {
    s.contains('{')
        || s.contains('}')
        || s.contains("  ")
        || s.contains("..")
        || s.contains(" . ")
        || s.contains(",,")
}
