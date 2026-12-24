# The batter goes to second when the throw to first gets away (2026-12-24, #133)

**In short.** A batter who ran through first base never looked at the ball again until he had walked back to the bag. When the throw got away, he stayed at first. Now he looks for the ball, and runs to second from where he is if he believes that he makes it. This happens about once in 100 games. In 600 games, five more batters took second, one more took third, and nobody was put out for it.

## 1. The issue

#133 is a list of parts of the runners' reads that were left for later. Each part was checked first:

| Part of #133 | State |
| --- | --- |
| A turn before the bag | Built already: the turn at first (2026-12-01) and the look before second and third (2026-12-09), [agent-models §6.2](../agent-models.md) |
| An overrun sent on by an overthrow | **Built here** |
| The coach's advice to a runner who comes to second | Tried here, no effect, not kept (§5) |
| Leaving early on a caught fly | Not needed (§6) |
| Slides round a tag | Has its own issue, #181 |

## 2. How often it happens in the major leagues

`analysis/retrosheet/overthrows_at_first.py` counts ground balls and bunts on which an infielder's throw to first was charged as an error. The data are the [Retrosheet](https://www.retrosheet.org/game.htm) event files, regular season. The information used here was obtained free of charge from and is copyrighted by Retrosheet (www.retrosheet.org).

| Batter ends at | 2023, error only | 2023, hit and error | 2024, error only | 2024, hit and error |
| --- | --- | --- | --- | --- |
| First | 269 | not charged | 273 | not charged |
| Second | 54 | 96 | 74 | 95 |
| Third | 1 | 5 | 4 | 8 |
| Home | 0 | 1 | 0 | 0 |
| Put out later | 3 | 2 | 0 | 2 |

So a batter gets to second or beyond 157 times in 2023 and 181 times in 2024. That is about 19 to 22 times in 300 games. These counts include balls out of play, where the umpire awards the base.

## 3. What coaches teach

The batter runs through the bag, slows down about 15 feet past it, and looks over his right shoulder for an overthrow ([Federal Way National Little League, Base-Running Drills](https://dt5602vnjxv0c.cloudfront.net/portals/13087/docs/sportsconnect-federal%20way%20national%20little%20league-documents/baserunningdrills.pdf)). If the ball is loose, he can take second ([New Diamond Sports, Run through first base drill](https://www.newdiamondsports.com/drills/run-through-first-base-drill)). Both sources are for young players. No source was found for how quickly a major leaguer reacts.

## 4. The change

`live/overthrow.rs`:

- **The look.** Past first, he looks 0.25 s after the ball gets loose, and again as he pulls up. If he is back on the bag and the ball is still loose, he looks once more.
- **The decision.** It is the rule of every other base. The time he needs comes from his own legs: where he is, how fast he goes and which way. No new caution was added.
- **The run.** He turns as tightly as a runner can at his speed, and goes straight to second. He does not go back by way of the bag.
- **If the ball is picked up in time,** he can turn back to first. He has then tried for second, so he can be tagged.

`examples/overthrow_probe.rs` lists each throw to first that gets away. 600 games, seeds 0–299 [1000003000–1000003299]:

| | Before | After |
| --- | --- | --- |
| Batters who get to second or beyond | 24 [17] | 28 [19] |
| Batters who stay at first, though nobody has the ball 3 s after they touch it | 5 [3] | 2 [2] |

Six plays changed. Five batters now take second and one takes third (the ball was loose for 5.5 s, 38 m away). Nobody was put out.

The game now gives about 190 of these a season, and was at about 166. The major leagues had 157 and 181. The samples are too small to tell these apart: a count of 47 is easily 7 more or fewer by chance.

## 5. Tried and not kept: the coach's advice at second

The third-base coach already signals to a runner who goes home. Question 10 (a) left open his advice to a runner who comes to second with the ball behind him. A trial let the runner use the coach's read of the race there, on all balls. 600 games:

| | Without | With the coach | MLB 2024 |
| --- | --- | --- | --- |
| First to third on a single | 28.2% | 27.8% | 31.7% |
| Put out on it | 3.5% | 3.4% | 1.1% |

It changes nothing that can be measured, so the code stays simpler without it. A trial only for balls behind the runner was not finished.

## 6. Leaving early on a caught fly

The same event files show no appeal out on a caught fly in 2023 or 2024. There was one appeal play in the two seasons, on a ground ball. Major leaguers almost never make this mistake, so it is not built.

## 7. Checks

The standard run does not change: 3.84 runs per team-game before and after on one set, and 3.90 before and after on the other ([metrics ledger](../metrics-ledger.md)).

Five tests in `live/tests/overthrow_tests.rs` cover the run to second from past first (not by way of the bag, and not before he can see the ball loose), a loose ball at the first baseman's feet (he stays), the turn back to first when the ball is picked up near second, that the time he expects is the time his legs take, and that a fielder with the ball can tag him once he has turned for second, but not before. They also check that he never runs faster or turns harder than his legs can.

## 8. Not checked

- The batter pulls up 28 feet past the bag, and the drill says about 15 feet. This was not changed.
- The 3 m limit for "got away" is a choice of the probe. The major-league error counts also hold throws that only pulled the first baseman off the bag, so only the batters who got to second can be compared.
- **The box score gives him a double.** The scorer does not charge throwing errors on a live ball yet (#182), so a batter who takes second on the overthrow is credited with a double. In the major leagues he gets at most a single, and the thrower gets an error. Batters who took second on such a throw before this change were scored the same way.
