//! The word lists of the league's history: names by period, places, club names, newspapers,
//! nicknames and objects. Everyone and everything here is invented. [`REAL_NAMES`] keeps a
//! chance pairing from being the name of a real star.

/// Given names of men born before about 1935, then about 1965, then later.
pub const GIVEN: [&[&str]; 3] = [
    &[
        "Walt", "Clarence", "Earl", "Floyd", "Elmer", "Homer", "Chester", "Lloyd", "Virgil", "Alvin", "Hank", "Ollie",
        "Roscoe", "Amos", "Luther", "Woodrow", "Harlan", "Emmett", "Cecil", "Dewey", "Orville", "Wendell", "Milt",
        "Gus", "Otto", "Stan", "Casimir", "Mickey", "Frank", "Leo", "Vince", "Sal", "Angelo", "Dominic", "Pat",
        "Francis", "Martin", "Hugh", "Percy", "Archie", "Rufus", "Silas", "Jasper", "Everett", "Lester", "Norbert",
        "Herschel", "Abe", "Solly", "Clyde", "Ezra", "Theodore", "Augie", "Nels", "Ansel", "Barney", "Lemuel", "Tobias",
    ],
    &[
        "Gary", "Dennis", "Larry", "Wayne", "Dale", "Roger", "Doug", "Terry", "Rick", "Jerry", "Ronnie", "Glenn",
        "Curtis", "Leon", "Willis", "Cleon", "Darnell", "Reuben", "Otis", "Lamar", "Vernon", "Duane", "Skip", "Randy",
        "Bruce", "Craig", "Keith", "Stu", "Marty", "Lonnie", "Clint", "Garth", "Nolan", "Rollie", "Bucky", "Carl",
        "Don", "Phil", "Ray", "Ernie", "Monte", "Gene", "Claude", "Alton", "Grady", "Tommy", "Eddie", "Denny",
    ],
    &[
        "Brandon", "Kyle", "Travis", "Derrick", "Shane", "Corey", "Chad", "Jeremy", "Trent", "Devon", "Marcus",
        "Tyler", "Casey", "Dustin", "Garrett", "Lance", "Mitch", "Brady", "Jarrod", "Terrance", "Malik", "Andre",
        "Colby", "Spencer", "Wes", "Tanner", "Quentin", "Darius", "Zane", "Preston", "Jalen", "Drew", "Reid", "Micah",
    ],
];

/// Family names for the same three periods; the lists overlap less than real life does.
pub const FAMILY: &[&str] = &[
    "Abernathy", "Achterberg", "Albrecht", "Amato", "Appleyard", "Arbogast", "Ashworth", "Babcock", "Bagwill",
    "Barlow", "Bartkowiak", "Baumgart", "Beasley", "Belisle", "Bickford", "Birdsong", "Blackwood", "Blankenship",
    "Boatwright", "Bohannon", "Bonaventura", "Bostwick", "Bracken", "Bramlett", "Brannigan", "Brockway", "Budzynski",
    "Burkhalter", "Buttrey", "Cadwallader", "Callahan", "Calloway", "Cantrell", "Cappelletti", "Carmody", "Castellano",
    "Chadwick", "Cheever", "Clapsaddle", "Clinkscales", "Cobbledick", "Colquitt", "Conklin", "Corrigan", "Cottrell",
    "Crabtree", "Creedle", "Crenshaw", "Culpepper", "Czarnecki", "Dabrowski", "Dalrymple", "Danforth", "DeLuca",
    "Delahunt", "Dinwiddie", "Dolan", "Doubleday", "Drinkwater", "Dugan", "Dunleavy", "Eberhardt", "Eckersall",
    "Ellsworth", "Esposito", "Fairweather", "Farnsworth", "Fetterman", "Finnegan", "Fitzgibbon", "Flanagan",
    "Fogelsong", "Frobisher", "Funderburk", "Gallagher", "Garrity", "Gilhooley", "Goodnight", "Grabowski",
    "Greathouse", "Grimsley", "Gunderson", "Haggerty", "Halvorsen", "Hammersmith", "Hardwick", "Haverkamp",
    "Hawthorne", "Heckendorn", "Higginbotham", "Hockaday", "Hollingsworth", "Honeycutt", "Hornbuckle", "Huckaby",
    "Ingersoll", "Isbell", "Jablonski", "Janssen", "Jessup", "Kaczmarek", "Kavanaugh", "Kettleson", "Killebrough",
    "Kincaid", "Kirkpatrick", "Klapp", "Knudsen", "Kowalczyk", "Kratz", "Lachance", "Lamontagne", "Langhorne",
    "Lattimore", "Leatherwood", "Lindqvist", "Livingood", "Lombardozzi", "Lovelace", "Lukasik", "Lundquist",
    "MacGillivray", "Maldonado", "Mancuso", "Marchetti", "Mayweather", "McAllister", "McGlothlin", "McGonigle",
    "McIlvaine", "McSorley", "Meriwether", "Merriman", "Milligan", "Moffat", "Montague", "Mulcahy", "Muldoon",
    "Nesbitt", "Nightingale", "Novak", "O'Dowd", "O'Shaughnessy", "Oglethorpe", "Olmstead", "Ostrowski", "Overstreet",
    "Paluso", "Pankhurst", "Partridge", "Pendergast", "Pettibone", "Pickering", "Pinckney", "Plunkett", "Poindexter",
    "Popovich", "Prendergast", "Quackenbush", "Quigley", "Quinlan", "Rafferty", "Rasmussen", "Ravenel", "Redfern",
    "Rensselaer", "Ricketts", "Rigby", "Rosenbloom", "Rutledge", "Sandoval", "Satterfield", "Scarborough", "Schmeling",
    "Schoonover", "Shackelford", "Shaughnessy", "Sikorski", "Silvestri", "Singletary", "Slattery", "Snodgrass",
    "Sobczak", "Sorensen", "Spradlin", "Stackhouse", "Starling", "Stubblefield", "Swanson", "Sweeney", "Szymanski",
    "Tarkington", "Tatum", "Thibodeaux", "Thistlewood", "Thorvaldsen", "Tillman", "Tomaszewski", "Treadway",
    "Trombley", "Truesdale", "Turnipseed", "Twombly", "Underhill", "Vandermeer", "Vanterpool", "Venezia", "Vogelsang",
    "Wadlington", "Wainscott", "Waldrop", "Weatherby", "Whitcomb", "Wickersham", "Wigglesworth", "Wojcik", "Wooldridge",
    "Yarborough", "Yastremski", "Yoder", "Zabriskie", "Ziegler", "Zimmerman", "Zwicker",
];

pub const WOMEN: &[&str] = &[
    "Agnes", "Mabel", "Dorothy", "Hazel", "Opal", "Beatrice", "Winifred", "Edna", "Lorraine", "Maxine", "Constance",
    "Ruthie", "Josephine", "Marguerite", "Helen", "Sylvia", "Denise", "Yvonne", "Patrice", "Carla", "Renee", "Monica",
    "Tamika", "Heather", "Alison", "Priya", "Naomi", "Gwen", "Rosalind", "Claire",
];

/// Pairings that are real stars' names. A drawn name that is one of them is drawn again.
/// (The players of the league itself come from other lists; see `names`.)
pub const REAL_NAMES: &[(&str, &str)] = &[
    ("Hank", "Greenberg"), ("Stan", "Musial"), ("Carl", "Yastrzemski"), ("Nolan", "Ryan"), ("Rollie", "Fingers"),
    ("Bucky", "Harris"), ("Goose", "Goslin"), ("Lloyd", "Waner"), ("Floyd", "Bannister"), ("Earl", "Averill"),
    ("Luis", "Castillo"), ("Pedro", "Martinez"), ("Juan", "Marichal"), ("Roberto", "Alomar"), ("Ramon", "Martinez"),
    ("Jose", "Ramirez"), ("Luis", "Garcia"), ("Carlos", "Santana"), ("Francisco", "Rodriguez"), ("Ivan", "Rodriguez"),
    ("Eduardo", "Rodriguez"), ("Julio", "Rodriguez"), ("Carlos", "Gonzalez"), ("Juan", "Gonzalez"), ("Jose", "Cruz"),
    ("Hector", "Santiago"), ("Francisco", "Alvarez"), ("Pedro", "Guerrero"), ("Miguel", "Vargas"), ("Raul", "Mondesi"),
    ("Edgar", "Martinez"), ("Victor", "Martinez"), ("Jose", "Reyes"), ("Mario", "Soto"), ("Juan", "Soto"),
    ("Rafael", "Santana"), ("Johan", "Santana"), ("Ervin", "Santana"), ("Luis", "Tiant"), ("Fernando", "Valenzuela"),
    ("Fernando", "Rodriguez"), ("Fernando", "Cruz"), ("Alejandro", "Pena"), ("Tony", "Pena"), ("Angel", "Hernandez"),
    ("Felix", "Hernandez"), ("Roberto", "Hernandez"), ("Carlos", "Hernandez"), ("Jose", "Hernandez"),
    ("Carlos", "Martinez"), ("Jose", "Martinez"), ("Victor", "Robles"), ("Pedro", "Gonzalez"), ("Jose", "Altuve"),
    ("Kenji", "Johjima"), ("Masato", "Yoshii"), ("Koji", "Uehara"), ("Kazuki", "Yabuta"), ("Makoto", "Suzuki"),
];

/// Home towns: small places first. Many are real towns, chosen for their sound.
pub const TOWNS: &[&str] = &[
    "Bucksnort, Tennessee", "Eighty Eight, Kentucky", "Tupelo, Mississippi", "Dime Box, Texas", "Ottumwa, Iowa",
    "Altoona, Pennsylvania", "Scranton, Pennsylvania", "Chicopee, Massachusetts", "Pawtucket, Rhode Island",
    "Waxahachie, Texas", "Muscle Shoals, Alabama", "Kalamazoo, Michigan", "Sheboygan, Wisconsin", "Hibbing, Minnesota",
    "Kenosha, Wisconsin", "Terre Haute, Indiana", "Paducah, Kentucky", "Cairo, Illinois", "Peoria, Illinois",
    "Moline, Illinois", "Chillicothe, Ohio", "Zanesville, Ohio", "Youngstown, Ohio", "Wheeling, West Virginia",
    "Bluefield, West Virginia", "Roanoke, Virginia", "Kinston, North Carolina", "Gastonia, North Carolina",
    "Spartanburg, South Carolina", "Valdosta, Georgia", "Waycross, Georgia", "Opelika, Alabama", "Yazoo City, Mississippi",
    "Natchitoches, Louisiana", "Shreveport, Louisiana", "Texarkana, Arkansas", "Pine Bluff, Arkansas", "Joplin, Missouri",
    "Sedalia, Missouri", "Dodge City, Kansas", "Salina, Kansas", "Broken Bow, Nebraska", "Enid, Oklahoma",
    "Muskogee, Oklahoma", "Lubbock, Texas", "Truth or Consequences, New Mexico", "Pueblo, Colorado", "Butte, Montana",
    "Walla Walla, Washington", "Yakima, Washington", "Coos Bay, Oregon", "Fresno, California", "Bakersfield, California",
    "Modesto, California", "Stockton, California", "Utica, New York", "Schenectady, New York", "Elmira, New York",
    "Hoboken, New Jersey", "Camden, New Jersey", "Bangor, Maine", "Nashua, New Hampshire", "Brattleboro, Vermont",
    "Moose Jaw, Saskatchewan", "Trois-Rivières, Quebec", "Thunder Bay, Ontario",
];

pub const TOWNS_SPANISH: &[(&str, &str)] = &[
    ("Dominican Republic", "San Pedro de Macorís"), ("Dominican Republic", "La Romana"), ("Dominican Republic", "Baní"),
    ("Dominican Republic", "Santiago de los Caballeros"), ("Venezuela", "Maracaibo"), ("Venezuela", "Barquisimeto"),
    ("Venezuela", "Valencia"), ("Cuba", "Matanzas"), ("Cuba", "Cienfuegos"), ("Cuba", "Camagüey"),
    ("Puerto Rico", "Ponce"), ("Puerto Rico", "Mayagüez"), ("Mexico", "Culiacán"), ("Mexico", "Hermosillo"),
    ("Panama", "Colón"), ("Colombia", "Barranquilla"), ("Colombia", "Cartagena"),
];
pub const PROVINCES: &[&str] = &["Saskatchewan", "Quebec", "Ontario"];
pub const TOWNS_AUSTRALIA: &[&str] = &["Wagga Wagga", "Geelong", "Toowoomba", "Ballarat", "Bunbury"];
pub const TOWNS_JAPAN: &[&str] = &["Sendai, Japan", "Nagoya, Japan", "Hiroshima, Japan", "Sapporo, Japan", "Kobe, Japan", "Fukuoka, Japan"];
pub const TOWNS_KOREA: &[&str] = &["Busan, South Korea", "Daegu, South Korea", "Incheon, South Korea", "Gwangju, South Korea"];

/// Nicknames. The second word says what the nickname came from; `story` in `tell` uses it.
pub const NICKNAMES: &[(&str, &str)] = &[
    ("Moose", "he once ate a whole apple pie standing up"),
    ("Biscuit", "his mother mailed a tin of them to the clubhouse every Friday"),
    ("Deacon", "he said grace before batting practice"),
    ("Pickles", "he soaked his fingers in brine to toughen them"),
    ("Lefty-Right", "he wrote with one hand and threw with the other"),
    ("The Barber", "he liked to pitch close to the chin"),
    ("Sleepy", "he was once found asleep in the bat rack"),
    ("Professor", "he kept a notebook on every man in the league"),
    ("Boxcar", "he rode freight trains to his first tryout"),
    ("Hambone", "he had a hollow leg and the lunch bills to prove it"),
    ("Whispers", "nobody ever heard him raise his voice"),
    ("Thunder", "his bat was louder than the crowd"),
    ("Two-Coat", "he wore two overcoats in the bullpen in April"),
    ("Coal Bin", "he worked the mines every winter until he was thirty"),
    ("The Mayor", "he shook every hand in the ballpark before each game"),
    ("Slats", "he weighed less than his own suitcase as a rookie"),
    ("Bulldog", "he never once walked off the mound without an argument"),
    ("Peaches", "he sold them from a truck in the off-season"),
    ("Radio", "he never stopped talking"),
    ("Doc", "he studied to be a dentist and practiced on teammates"),
    ("Snowshoe", "his feet were size fifteen"),
    ("Mudcat", "he learned to throw by skipping stones at catfish"),
    ("Gator", "he said he had wrestled one and nobody dared to check"),
    ("Preacher", "his father was one and he sounded like one"),
    ("Happy", "he was not"),
    ("Stretch", "he could touch both walls of a hotel corridor"),
    ("Tick-Tock", "he took exactly eleven seconds before every pitch"),
    ("Shoes", "he lost his first pair in the mud rounding third"),
    ("Hatchet", "he chopped at every pitch and somehow it worked"),
    ("Banjo", "he played one badly on every train ride"),
    ("Rooster", "he was up at five and made sure everybody knew"),
    ("Smokey", "you could hear his fastball but not see it"),
    ("Cricket", "he chirped at hitters all day long"),
    ("Sarge", "he ran infield practice like a parade ground"),
    ("Tater", "he grew up on a potato farm and hit them a long way"),
    ("Cookie", "he bribed umpires with them, or tried to"),
    ("Gumshoe", "he chewed forty sticks a game"),
    ("Dutch", "he was from nowhere near Holland"),
    ("Popeye", "his forearms were bigger than his calves"),
    ("Fog Horn", "he called for fly balls and ships answered"),
];

/// Names that today's clubs may have had before, and lost cities a club may have come from.
pub const OLD_NICKNAMES: &[&str] = &[
    "Clamdiggers", "Spinners", "Canalers", "Switchmen", "Ferrymen", "Glassblowers", "Millhands", "Trolleymen",
    "Hatters", "Threshers", "Kettlemen", "Lamplighters", "Coopers", "Thunderbolts", "Boilermen", "Shoemakers",
    "Paperhangers", "Icemen", "Haymakers", "Night Owls", "Button Makers", "Oystermen", "Gaslighters", "Telegraphers",
    "Chimney Swifts", "Bookbinders", "Ragpickers", "Tinsmiths", "Bricklayers", "Plowmen",
];
pub const OLD_CITIES: &[&str] = &[
    "Providence", "Buffalo", "Rochester", "Newark", "Jersey City", "Hartford", "Louisville", "Indianapolis", "Columbus",
    "Toledo", "Memphis", "New Orleans", "Richmond", "Syracuse", "Omaha", "Akron", "Worcester", "Dayton", "Trenton",
    "Nashville", "Birmingham", "Montreal",
];

pub const PAPERS: &[&str] = &[
    "Courier", "Dispatch", "Evening Lantern", "Morning Star", "Ledger-Tribune", "Bugle", "Examiner", "Herald-Post",
    "Intelligencer", "Daily Whistle", "Clarion", "Telegraph", "Beacon", "Sentinel", "Evening Packet", "Register",
    "Plain Speaker", "Argus", "Daily Compass", "Item", "Gazette-Mail", "Almanack", "Observer", "Weathervane",
    "Record-Union", "Daily Mirror-Call", "Evening Bell", "Free Lance", "Standard-Signal", "Morning Kettle",
];

/// Ballparks are a word from the first list and one from the second, or a founder's name.
pub const PARK_A: &[&str] = &[
    "Harbor", "Mill Street", "Union", "Riverside", "Tannery", "Orchard", "Brickyard", "Canal Street", "Prospect",
    "Liberty", "Foundry", "Depot", "Cathedral Hill", "Stockyard", "Lakefront", "Magnolia", "Sycamore", "Gaslight",
    "Exposition", "Ferry Landing", "Quarry", "Bluff Street", "Commerce", "Fairgrounds", "Willow",
];
pub const PARK_B: &[&str] = &["Park", "Grounds", "Field", "Stadium", "Yard", "Bowl"];
pub const PARK_NOTES: &[&str] = &[
    "A creek ran behind the left-field fence, and home runs to left were scored twice: once by the umpire and once by the frogs.",
    "The right-field wall was the back of a pickle factory, and on warm days the whole bleacher section smelled of dill.",
    "A light pole stood in fair ground in deep center field, and three center fielders found it the hard way.",
    "Trains passed behind third base at 3:15 every afternoon, and visiting pitchers learned not to be mid-windup.",
    "The scoreboard was worked by hand by the same family for four generations.",
    "The infield sloped so much that bunts rolled uphill to the visitors and downhill to the home side, or so the visitors said.",
    "An oak tree in left field was in play until a judge ruled otherwise.",
    "The bullpens were side by side with only a chain between them, which the league later called a mistake.",
    "Its upper deck was built for a crowd that took eleven years to arrive.",
    "The wind came off the water and turned sure home runs into outs and sure outs into arguments.",
    "The grounds crew kept goats to trim the outfield, and one of them has a plaque.",
    "The clubhouse roof leaked on the visitors' side only.",
];

pub const BAT_NAMES: &[&str] = &[
    "Old Thunder", "Sweet Clementine", "The Widowmaker", "Black Bess", "Aunt Harriet", "The Judge", "Big Louise",
    "The Church Bell", "Dry Creek", "The Persuader", "Kitchen Table", "Little Trouble", "The Last Word", "Stormy Monday",
    "The Fence Post", "Mercy", "Grandfather", "The Mortgage", "Honest John", "Hickory Sue",
];
pub const BAT_WOOD: &[&str] = &[
    "cut from a church pew", "turned from a railroad tie", "carved from the leg of a kitchen table",
    "made from an ash tree that lightning had hit twice", "shaped from an old fence post",
    "turned by a blind woodworker", "made from a ship's mast", "cut from the last elm on Main Street",
];
pub const OTHER_RELICS: &[(&str, &str)] = &[
    ("glove", "The Pancake"), ("glove", "Old Leather"), ("glove", "The Mailbox"), ("glove", "The Skillet"),
    ("cap", "The Lucky Cap"), ("rosin bag", "The Ghost Bag"), ("pair of spikes", "The Magic Shoes"),
    ("bell", "The Dugout Bell"), ("horseshoe", "The Tunnel Horseshoe"), ("bench", "The Rally Bench"),
];

/// What feuds start over: "... over {}".
pub const FEUD_CAUSES: &[&str] = &[
    "a card game on the night train", "a borrowed glove that came back wet", "the last ham sandwich in the clubhouse",
    "a pop-up that fell between them", "who had the lower berth", "a song one of them would not stop whistling",
    "a missing hat", "an unpaid debt of four dollars", "a remark about the other's mother's cooking",
    "a sign that one of them missed and both of them blamed", "a checkers match that has never been finished",
    "the wrong window seat on the bus", "a newspaper quote that neither admits to", "a birthday that was forgotten",
    "a bat that was used without permission and broken", "which of them was the better bunter",
    "a dog", "a disputed fishing record", "the thermostat in a hotel room", "a photograph in which only one of them was looking at the camera",
];

/// How a player was hurt, for the lighter injuries of the off-season.
pub const ODD_INJURIES: &[&str] = &[
    "fell off a porch while showing his nephew how to slide", "strained his back lifting a prize pumpkin",
    "cut his hand opening a tin of peaches", "slipped on a polished ballroom floor at his own wedding",
    "was bitten by a duck", "burned his fingers on a waffle iron", "dropped a trophy on his foot",
    "sprained his wrist arm-wrestling a tuba player", "slept in a draft and could not turn his neck for a month",
    "caught his hand in a taxi door while waving to a crowd",
];

/// Curses: the insult that made it. {A} is the club.
pub const CURSE_ACTS: &[(&str, &str)] = &[
    ("the Curse of the Goat Cart", "The club threw a peddler and his goat out of the park in the seventh inning. The peddler stood at the gate and said the club would not win again while the goat's bell could be heard."),
    ("the Fiddler's Curse", "The club fired its old ballpark fiddler and put in a loudspeaker. He played one last tune outside the gate, and those who heard it did not hum it again."),
    ("the Curse of the Unpaid Bill", "The club would not pay a tailor for its new uniforms. He sewed something into the last one, and never said which."),
    ("the Black Cat Bargain", "A clerk drove off the black cat that had always lived under the stands. The cat came back every October and sat on the visitors' dugout."),
    ("the Curse of Section Nine", "The club moved a widow from the seat she had kept for thirty years. She put her ticket stub under the step and left without a word."),
    ("the Lamp Man's Curse", "The club sent away the old man who lit the ballpark lamps when the electric lights came. 'You will miss me in October,' he said."),
    ("the Curse of the Broken Bell", "Workmen dropped the ballpark bell while they moved it, and the club sold the pieces for scrap instead of casting it again."),
    ("the Seamstress's Curse", "A seamstress asked for one ticket as payment for a torn flag. The ticket office laughed. She unpicked one stitch and went home."),
];

pub const ODD_GAMES: &[(&str, &str, &str)] = &[
    ("fog", "Fog rolled in during the fourth inning and four fly balls were never seen again.", "Four Fly Balls Still Missing"),
    ("bees", "A swarm of bees settled on second base. The game waited fifty-two minutes for a beekeeper, who asked for the ball afterward.", "Bees 1, Baseball 0"),
    ("dog", "A stray dog took a ground ball at shortstop and carried it to the bullpen. The umpires ruled it a double and the dog safe.", "Dog Takes Extra Base"),
    ("snow", "Snow fell from the second inning on. The grounds crew painted the ball with shoe polish, and the pitchers wore gloves until they were told to stop.", "Snowed Under in April"),
    ("lights", "The lights failed in the eighth. Drivers in the parking lot turned their cars around, and the last six outs were played by headlamp.", "Honk If You Can See the Ball"),
    ("uniforms", "The visitors' uniforms went to the wrong city. They played in the shirts of a local plumbing company and won.", "Plumbers Win a Ball Game"),
    ("umpire", "The plate umpire locked himself in the washroom between innings. The first-base umpire called balls and strikes for two innings before anyone noticed the shouting.", "Umpire Locked In; Calls Improve"),
    ("squirrel", "A squirrel ran the bases in order, touched all four, and got the loudest cheer of the season.", "Squirrel Touches Them All"),
    ("balloon", "A runaway parade balloon in the shape of a pig came down in center field and delayed the game for half an hour.", "Pig Lands in Center Field"),
    ("sprinklers", "The sprinklers came on with the bases loaded. All four runners slid home, in various directions.", "Wettest Double Play on Record"),
    ("cheese", "Free Cheese Day went badly. The wheels were rolled down the aisles, and three of them reached the field.", "Never Again, Says Club, After Free Cheese Day"),
    ("pigeon", "A pigeon caught a line drive. Both clubs claimed it.", "Pigeon Robs Hitter"),
    ("tuba", "The band's tuba player sat on the tarpaulin and was rolled up with it. He kept playing, which is how they found him.", "Tuba Heard Beneath Tarpaulin"),
    ("ladder", "The scoreboard man dropped his ladder and could not get down. For three innings the numbers on the board did not move, although the game did.", "Score Was Wrong for Three Innings; Nobody Noticed"),
    ("twins", "A pair of twins played second base in turns, one shirt between them, until the seventh, when both ran out for the same ground ball.", "Second Baseman in Two Places at Once"),
    ("goat", "The visitors' mascot, a goat, ate the lineup card before it reached the umpire. Both managers wrote new ones from memory, and neither was the same as before.", "Goat Eats Lineup"),
    ("wedding", "A wedding party took the wrong gate and walked down the third-base line. The groom was given a bat and hit a foul ball. The marriage went ahead.", "Groom 0 for 1; Bride Safe at Home"),
    ("hat", "The wind took a straw hat from the upper deck and set it on second base. A runner slid into it and wore it until he was thrown out at the plate.", "Runner Out by a Hat"),
    ("anthem", "The band knew only one song. It played it for the flag, for the stretch, for both rallies and for a man who was ejected.", "Band Plays Same Song Eleven Times"),
    ("barber", "A pitcher was sent off to shave his beard between innings. He came back with half of it and got the next six men out while they stared.", "Half a Beard, Whole Lot of Outs"),
    ("phone", "The bullpen telephone was connected to a pizza parlor by mistake. In the eighth a left-hander did not come in. Four large pies did.", "Manager Calls for Lefty, Gets Four Pizzas"),
    ("owl", "An owl sat down on the center fielder's cap and would not leave. He caught two fly balls with it there. The owl looked at each of them first.", "Owl Sees Two Innings from Center Field"),
    ("chalk", "The grounds crew ran out of chalk and drew the lines with flour. By the third inning every pigeon in the city was playing first base.", "Foul Lines Eaten"),
    ("birthday", "The home club sang for the umpire, who was sixty that day. He wiped his eyes and called the next pitch, a foot outside, a strike.", "Umpire Moved to Tears; Strike Zone Moved, Too"),
    ("fish", "A fish fell on the pitcher's mound. A gull was seen leaving. The pitcher struck out the side and has asked for a fish on Tuesdays.", "Fish Falls from Sky; Pitcher Approves"),
    ("lost", "A boy of four walked out to shortstop and asked for his mother. The game stopped until the shortstop had found her in section 22.", "Shortstop Makes Best Play of the Year"),
    ("tie", "Both clubs batted out of order for the same two innings. Nobody complained, because each side was waiting for the other to stop.", "Everybody Bats Whenever He Likes"),
    ("ice", "The ice-cream freezer failed on the hottest day of the year. The club gave away nine thousand cones in twenty minutes, and nobody saw the fifth inning.", "Fifth Inning Lost to Ice Cream"),
];

pub const PRANKS: &[&str] = &[
    "nailed the manager's shoes to the dugout floor", "put a live lobster in the umpires' dressing room",
    "swapped the rosin bag for one filled with flour", "sold a rookie a ticket to the bullpen",
    "sent the whole infield to the wrong hotel", "painted a baseball on a grapefruit and pitched it in a real game",
    "had a brass band play outside a slumping teammate's window at six in the morning",
    "convinced a rookie that left-handed bats were kept in a separate city",
];

pub const SUPERSTITIONS: &[&str] = &[
    "ate the same supper of liver and onions before every start", "would not step on a chalk line, ever",
    "kept a dried frog in his locker and introduced it to visitors", "changed his socks only after a loss",
    "tapped the dugout roof nine times before each inning", "never let anyone else say the word 'shutout'",
    "slept with his bat during a hot streak and apologized to it during a slump",
    "wrote the name of a different aunt in the dirt before each at-bat",
];

pub const FAN_ACTS: &[&str] = &[
    "rang a cowbell on every third strike", "wore a wedding dress to every opening day",
    "brought a cake to the bullpen on the birthday of each pitcher", "sang the visitors' lineup to the tune of a funeral march",
    "kept score on one roll of wallpaper that grew to two hundred feet", "threw one peanut to the same pigeon after every home run",
    "never sat down while the club was behind", "dressed a tailor's dummy as the shortstop and sat it in the next seat",
];

/// Advertisements by period.
pub const ADS: [&[&str]; 4] = [
    &[
        "DR. PETTIGREW'S LINIMENT. For arms, legs, backs and horses. 35 cents the bottle.",
        "RIDE THE INTERCITY RAIL to the big game. Round trip $1.10. Ladies' car on request.",
        "HOBART'S STRAW HATS. 'Throw one on the field. We will sell you another.'",
        "WANTED: Boy to sell peanuts. Must have loud voice and honest face. Apply Gate 4.",
        "MRS. DELL'S BOARDING HOUSE. Clean rooms. No pitchers.",
        "THE EVERLAST WIRELESS SET. Hear the ball game in your own parlor. $49, or $2 a week.",
        "GOLDEN CROWN COFFEE. The infield drinks it. The outfield could use some.",
        "FENWICK'S SUSPENDERS. They hold in the clutch.",
    ],
    &[
        "THE SKYLARK CONVERTIBLE SEDAN. Room for six and a cooler. See it at the center-field gate.",
        "SEE THE GAME AT HOME on a 17-inch Miravox. A picture so clear you can argue with the umpire.",
        "ZIP SHAVE CREAM. The clean-up man's clean-up.",
        "FROSTY-O CEREAL. A player card in every box. Collect all 400!",
        "TRANS-COASTAL AIR. The champions fly with us. So can you.",
        "HARLAN'S HAIR TONIC. Dry scalp never won a pennant.",
        "BIG DIPPER ROOT BEER. Free with any broken bat returned to the store.",
        "LUCKY HORSESHOE MOTEL. Air-cooled. Vacancy after the seventh inning.",
    ],
    &[
        "COSMO COLA. The taste of extra innings.",
        "DISCO NIGHT CANCELLED. Tickets honored at Polka Night, Thursday.",
        "THE SLUGGER VIDEO CASSETTE: 60 minutes of mighty swings. $19.95.",
        "MR. MATTRESS. We beat the spread.",
        "PIXEL PENNANT for your home computer. Nine players, four colors, endless arguments.",
        "BIG SAL'S STEREO. If we don't have it, it isn't loud enough.",
        "TURF KING. The carpet the pros slide on. Now for your patio.",
        "CALL THE SCORE LINE for up-to-the-minute results. 75 cents a minute.",
    ],
    &[
        "BALLPARK WI-FI by Lumenet. Now reaching section 300, most nights.",
        "THE $19 GARLIC FRY TOWER. Serves four, or one if nobody is looking.",
        "PADDLE & VINE. Get your seat, your snack and your scorecard in one app.",
        "OLD MILL BREWING. Try our new Seventh Inning Sour.",
        "STUBHOUND. Last-minute seats, first-pitch prices.",
        "GRANDSTAND PODCAST. Two old catchers and one opinion, every Tuesday.",
        "SOLARA ELECTRIC TRUCKS. Quiet enough to hear the bat crack.",
        "PET-FRIENDLY SUNDAY. Dogs $5. Cats at their own discretion.",
    ],
];

pub const LETTERS: &[&str] = &[
    "Sir: My husband has not spoken since Tuesday's loss. Please have the club lose again. — A CONTENTED WIFE",
    "To the Editor: The hot dogs are shorter this year. I have measured. — RULER IN HAND",
    "Dear Editor: I am nine and I could have caught that. — BILLY, AGE 9",
    "Sir: If your columnist knows so much, let {them} hit the curve. — FED UP IN SECTION 12",
    "To the Editor: I have come to this park for forty years and the man in front of me has always been tall. Is it the same man? — CURIOUS",
    "Dear Sir: The organist played the wrong song on Friday and we all know why. — A FORMER ORGANIST",
    "To the Editor: Kindly stop printing the score on the front page. Some of us are saving it for supper. — PATIENT",
    "Sir: My grandfather said this club would break my heart. I should have listened. He also said to buy land. — SECOND GENERATION",
    "Dear Editor: The umpire is my brother-in-law and I can confirm it. — ANONYMOUS",
    "To the Editor: I named my son after the left fielder. The left fielder was traded on Monday. Please advise. — A FATHER",
    "Sir: The mascot sat on my hat. — STILL WAITING",
    "To the Editor: Bunt. Just once. Please. — OLD SCHOOL",
    "Dear Editor: I listened to the whole game in the bath. The water got cold in the twelfth inning. I stayed. — LOYAL",
    "Sir: You spelled the catcher's name three ways on one page. I liked the second. — THE CATCHER'S MOTHER",
    "To the Editor: The new scoreboard is too bright. I can read by it, and I live across the river. — AWAKE",
    "Dear Editor: I caught a foul ball after thirty-one years and dropped my ice cream. No regrets. — STICKY BUT HAPPY",
];

pub const HALL_TOWNS: &[&str] = &["Larkspur Falls, New York", "Old Mill Junction, Ohio", "Harmony Corners, Pennsylvania", "Bellwether, Indiana", "Three Oaks Crossing, Massachusetts"];
pub const CUP_WORDS: &[&str] = &["Cup", "Trophy", "Bowl", "Lantern", "Bell"];
