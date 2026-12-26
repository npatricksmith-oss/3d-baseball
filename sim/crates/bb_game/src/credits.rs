//! Who did what on a play, in words: the outs with the men who made them, and the errors the
//! scorer charged. Read back from the play's own log, so a caption says what the box score says.

use bb_rules::{AgentId, Event, OutKind};
use bb_schema::ev::{self, ErrorKind};
use bb_stats::errors::FieldingError;

use crate::roster::{Player, Rosters};
use crate::scorekeeping::OutCredit;

const POSITION_NAME: [&str; 9] = [
    "pitcher",
    "catcher",
    "first baseman",
    "second baseman",
    "third baseman",
    "shortstop",
    "left fielder",
    "center fielder",
    "right fielder",
];

/// What the scorer read from the play's log. Presentation only.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayCredits {
    /// Every out, in the order they were made.
    pub outs: Vec<OutCredit>,
    pub errors: Vec<FieldingError>,
    /// The first play on a runner: (when, the fielder, the runner, the base).
    pub attempt: Option<(f64, AgentId, AgentId, u8)>,
}

impl PlayCredits {
    pub(crate) fn read(play: ev::PlayRecord<'_>, outs: &[OutCredit]) -> PlayCredits {
        let evidence = play
            .events()
            .into_iter()
            .flat_map(|events| events.iter())
            .find_map(|e| e.body_as_scorer_evidence());
        let throws = evidence
            .and_then(|e| e.throws())
            .into_iter()
            .flat_map(|rows| rows.iter())
            .filter(|t| t.attempted_out())
            .map(|t| (t.t_release(), t.thrower(), t.runner(), t.base()));
        let carries = evidence
            .and_then(|e| e.carries())
            .into_iter()
            .flat_map(|rows| rows.iter())
            .map(|c| (c.t(), c.fielder(), c.runner(), c.base()));
        PlayCredits {
            outs: outs.to_vec(),
            errors: bb_stats::errors::fielding_errors(play),
            attempt: throws.chain(carries).min_by(|a, b| a.0.total_cmp(&b.0)),
        }
    }
}

pub(crate) fn base_name(base: u8) -> &'static str {
    match base {
        1 => "first",
        2 => "second",
        3 => "third",
        4 => "home",
        _ => "a base",
    }
}

/// "a throwing error by shortstop Diaz".
fn an_error(kind: ErrorKind, fielder: AgentId, rosters: &Rosters) -> String {
    let what = match kind {
        ErrorKind::Throwing => "a throwing error",
        ErrorKind::Catching => "a missed catch error",
        ErrorKind::Fielding => "a fielding error",
        _ => "an error",
    };
    format!("{what}{}", by(fielder, rosters))
}

/// His family name, with his first initial if another man in the game has it too: "J. Carter".
fn short_name(man: &Player, rosters: &Rosters) -> String {
    let same = rosters
        .teams
        .iter()
        .flat_map(|t| t.all().chain(t.extra.iter()))
        .filter(|p| p.family == man.family && p.given != man.given);
    match man.given.chars().next().filter(|_| same.count() > 0) {
        Some(initial) => format!("{initial}. {}", man.family),
        None => man.family.to_string(),
    }
}

/// " by shortstop Diaz", or nothing for a man the rosters do not have.
pub(crate) fn by(fielder: AgentId, rosters: &Rosters) -> String {
    let position = POSITION_NAME.get(((fielder & 0x7f) as usize).wrapping_sub(1));
    match (position, rosters.player(fielder)) {
        (Some(position), Some(man)) => format!(" by {position} {}", short_name(man, rosters)),
        _ => String::new(),
    }
}

/// The men of one play by name.
#[derive(Clone, Copy)]
pub(crate) struct Teller<'a> {
    pub credits: &'a PlayCredits,
    pub rosters: &'a Rosters,
    pub events: &'a [Event],
    pub batter: AgentId,
}

impl Teller<'_> {
    fn name(&self, id: AgentId) -> String {
        self.rosters
            .player(id)
            .map_or_else(|| "a runner".to_string(), |p| short_name(p, self.rosters))
    }

    /// The batter's name starts the line already.
    fn runner(&self, id: AgentId) -> String {
        if id == self.batter {
            "batter".to_string()
        } else {
            self.name(id)
        }
    }

    fn is_out(&self, id: AgentId) -> bool {
        self.events
            .iter()
            .any(|e| matches!(e, Event::RunnerOut { runner, .. } if *runner == id))
    }

    fn passed_by(&self, id: AgentId) -> Option<AgentId> {
        self.events.iter().find_map(|e| match e {
            Event::RunnerPassed { runner, passed } if *runner == id => Some(*passed),
            _ => None,
        })
    }

    /// "out for passing Jones".
    pub fn passing(&self, id: AgentId) -> Option<String> {
        self.passed_by(id)
            .map(|ahead| format!("out for passing {}", self.name(ahead)))
    }

    /// Who made the out: ", Diaz to Lee", or ", Lee unassisted".
    fn made_by(&self, id: AgentId) -> String {
        let Some(credit) = self.credits.outs.iter().find(|o| o.runner == id) else {
            return String::new();
        };
        let throwers = credit.assists.iter().filter(|a| **a != credit.putout);
        let mut men: Vec<String> = throwers.map(|a| self.name(*a)).collect();
        men.push(self.name(credit.putout));
        match &men[..] {
            [alone] => format!(", {alone} unassisted"),
            _ => format!(", {}", men.join(" to ")),
        }
    }

    /// One runner's out: "Jones tagged out at third, Diaz to Brown".
    pub fn runner_out(&self, id: AgentId, kind: OutKind, base: u8) -> String {
        let man = self.runner(id);
        if let Some(passing) = self.passing(id) {
            return format!("{man} {passing}");
        }
        let at = base_name(base);
        match kind {
            OutKind::Appeal => format!("{man} out on appeal at {at}{}", self.made_by(id)),
            OutKind::Tag => format!("{man} tagged out at {at}{}", self.made_by(id)),
            _ => format!("{man} out at {at}{}", self.made_by(id)),
        }
    }

    /// Every runner's out but the batter's, each after a comma. The force that the line has
    /// told of already (`told`) does not say the base again.
    pub fn runners_out(&self, told: Option<AgentId>) -> String {
        self.events
            .iter()
            .filter_map(|e| match e {
                Event::RunnerOut { runner, kind, base } if *runner != self.batter => {
                    Some((*runner, *kind, *base))
                }
                _ => None,
            })
            .map(|(id, kind, base)| {
                if told == Some(id) {
                    format!(", {} out{}", self.name(id), self.made_by(id))
                } else {
                    format!(", {}", self.runner_out(id, kind, base))
                }
            })
            .collect()
    }

    /// The play on another runner that got nobody: "Diaz tries for Jones at second".
    pub fn attempt(&self, base: u8) -> Option<String> {
        let (_, fielder, runner, at) = self.credits.attempt?;
        (at == base && runner != 0 && runner != self.batter && !self.is_out(runner)).then(|| {
            format!(
                "{} tries for {} at {}",
                self.name(fielder),
                self.name(runner),
                base_name(base)
            )
        })
    }

    /// The error that put the batter on first: his own out lost, or the force of a runner.
    pub fn reached_on(&self) -> Option<&FieldingError> {
        let errors = &self.credits.errors;
        let own = |e: &&FieldingError| {
            e.lost_out
                .is_some_and(|(id, base)| id == self.batter && base <= 1)
        };
        errors
            .iter()
            .find(own)
            .or_else(|| errors.iter().find(|e| e.lost_out.is_some()))
            .or(errors.first())
    }

    pub fn error(&self, e: &FieldingError) -> String {
        an_error(e.kind, e.fielder, self.rosters)
    }

    /// True if the line's own words for the batter's extra base would tell of an error twice.
    pub fn batter_helped(&self) -> bool {
        self.credits.errors.iter().any(|e| e.helped(self.batter))
    }

    /// Where he was at the end of the play, if he moved up.
    fn finished(&self, id: AgentId) -> Option<u8> {
        let bases = self.events.iter().filter_map(|e| match e {
            Event::RunnerAdvanced { runner, to, .. } if *runner == id => Some(*to),
            Event::RunScored { runner } if *runner == id => Some(4),
            _ => None,
        });
        bases.max()
    }

    /// What each error gave the runners: ", Jones takes third on a throwing error by catcher
    /// Lee". `told` is the error that the line has named already. Also how many of them scored.
    pub fn given(&self, told: Option<&FieldingError>) -> (String, usize) {
        let errors = &self.credits.errors;
        let mut text = String::new();
        let mut scored = 0;
        for (k, e) in errors.iter().enumerate() {
            let named = told == Some(e);
            let mut men: Vec<String> = Vec::new();
            if let Some((id, base)) = e.lost_out
                && !self.is_out(id)
                && !e.advanced.iter().any(|a| a.0 == id)
                && !(named && id == self.batter)
            {
                men.push(match base {
                    0 => format!("{} not out", self.runner(id)),
                    4 => format!("{} scores", self.runner(id)),
                    _ => format!("{} safe at {}", self.runner(id), base_name(base)),
                });
            }
            let mut helped: Vec<(AgentId, u8)> = Vec::new();
            for &(id, _, took) in &e.advanced {
                match helped.iter_mut().find(|h| h.0 == id) {
                    Some(h) => h.1 = h.1.max(took),
                    None => helped.push((id, took)),
                }
            }
            for (id, took) in helped {
                // The last error that helped him took him as far as he got.
                let again = errors[k + 1..].iter().any(|x| x.helped(id));
                let base = self.finished(id).filter(|_| !again).unwrap_or(took);
                men.push(if base >= 4 {
                    format!("{} scores", self.runner(id))
                } else {
                    format!("{} takes {}", self.runner(id), base_name(base))
                });
            }
            scored += men.iter().filter(|m| m.ends_with(" scores")).count();
            if men.is_empty() {
                continue;
            }
            let last = men.pop().unwrap_or_default();
            let list = if men.is_empty() {
                last
            } else {
                format!("{} and {last}", men.join(", "))
            };
            text.push_str(", ");
            text.push_str(&list);
            if !named {
                text.push_str(" on ");
                text.push_str(&self.error(e));
            }
        }
        (text, scored)
    }
}
