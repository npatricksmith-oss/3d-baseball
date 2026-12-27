# Clubs draft the men whom they would pay for (2026-12-27, #967)

**In short.** With scouting off, a trader who knows the next draft class gained when he paid with a first-round pick. The cause was not in the trades but in the draft. Computer clubs priced a pick by one list of the prospects, and then drafted from another list, which left some of the best men for the late rounds. Now both use one list. A pick costs what it brings.

## 1. The cause

Two rules said how good a prospect is:

- **A trade** counted what a man is worth in dollars over his rookie deal: his Value above the last man of his role **in the league**.
- **The draft board** counted his Value above the last man of his role **in his own draft class**. A class has few men of each role, so this level jumped from year to year. It also did not see which roles the league was short of.

In the league of seed 2026 (30 clubs, scouting off) the lists look like this:

| Round | Best men by worth, $M each | Men on the old board, $M each |
| --- | ---: | ---: |
| 1 | 23.2 | 8.8 |
| 2 | 5.1 | 8.1 |
| 3 | 1.3 | 5.5 |
| 4 | 0.3 | 1.9 |
| 5 | 0.0 | 2.3 |

The man of the highest worth, $67M, was number 32 on the board. So a club that gave its first-round pick away lost another sum than the price said, more or less. Who knew the class could use that.

A smaller fault was in the price of a pick before the season ends. Each weak club counted on the first turn for itself, so the first-round picks together cost 1 to 10% more than the men they could bring.

## 2. The change

- `offseason::prospect_worth` gives the worth of a prospect. The trades and the draft boards both use it, with the league's prices at the end of the season. The list on the draft screen is still the list that the club drafts from.
- `gm::final_orders` makes 64 draft orders that can still come. A pick counts as their mean, so the clubs together expect each turn once.
- The weekly trade offer to the owner now comes after the other clubs' moves of that morning. Before, a club could make a fair offer, then other clubs signed free agents, the expected draft order moved, and the offer was bad before the owner saw it.

This also holds for the 12 made-up winters before a new league. So **a new league has other players on its clubs than before**. A saved league keeps its players, and its next draft uses the new list. Practice games do not change.

## 3. The result

**A pick costs what it brings.** The test `picks::tests::a_pick_costs_what_it_brings` compares the price of all picks of a round with the men that the clubs draft with them. They are now equal. Before, in 12 leagues, the trader's own first-round pick had a price of $14M to $40M, and he lost $19M to $62M without it. In 3 of the 12 leagues he lost less than the price, by up to $6M: that was the weakness. In the other 9 the price was too low, and a club that sold him a pick lost by it. Now the price and the loss are the same in all 12.

**The greedy trader** (12 leagues of 12 clubs, seeds 1 to 12, three weeks before Season 1; he sees every true skill and the whole class):

| | Trades | He gains, 12 leagues | Of the worth he gets | Most in one league |
| --- | ---: | ---: | ---: | ---: |
| Scouting off, before | 109 | $63M | 6.6% | $22.2M |
| **Scouting off, now** | 111 | **$49M** | 5.3% | **$9.9M** |
| Scouting on, before | 2 | $1.1M | | $0.9M |
| **Scouting on, now** | 0 | **0** | | 0 |

- What is left with scouting off is not from the picks. A club may give up to a tenth of a trade's worth for a man whom it needs more (`plain_floor`), and this trader always finds the best of these trades. With players alone he gains $36M ($48M before).
- With scouting on, the normal game, the trader who uses only his own scouts gains nothing, as before.
- The $37M in #967 is from leagues that began in the old way, before #966, so do not compare it with this table.

**A league stays level.** Four leagues of 12 clubs (seeds 51 to 54, 162 games, made-up results, 20 seasons each):

| | Before | Now |
| --- | ---: | ---: |
| Talent of the active rosters, seasons 1 to 5 | 10.8 | 10.9 |
| Talent, seasons 11 to 20 | 9.2 | 9.2 |
| Middle payroll, $M | 76 | 77 |
| Trades a season (with a pick) | 6.3 (1.5) | 7.0 (1.8) |
| Best club over ten seasons | .596 | .607 |

Every payroll was legal. In six new 30-club leagues (seeds 1 to 5 and 2026) the clubs' strength on paper spreads by 0.44 runs a game before and 0.43 now.

## 4. How to repeat

```
cd sim
cargo test --release -p bb_league --lib picks::
cargo test --release -p bb_league --lib a_greedy_trader -- --nocapture
SEED=51 SEEDS=4 CLUBS=12 SEASONS=20 cargo test --release -p bb_league --lib all_cpu_seasons -- --ignored --nocapture
```

The table of the greedy trader used the test's own trader in more leagues.
