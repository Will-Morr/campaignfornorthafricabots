//! Judges proposed orders before any result exists.
//!
//! **Legal** needs two independent yeses: the rule checks here and the engine
//! accepting the order on a scratch copy of the game. **Illegal** always names
//! a printed rule the order breaks. Everything else is **unverified**, which
//! includes engine limits such as the small practice map. An engine rejection
//! alone never makes an order illegal.
use super::*;
use cna_engine::{land_cycle::Prompt, protocol::StopView, referee::transit, route::Board};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Verdict {
    Legal,
    Illegal { rule: &'static str, reason: String },
    Unverified { reason: String },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    /// Line in the audited file, from 1.
    pub line: usize,
    pub order: String,
    pub verdict: Verdict,
}

use Verdict::{Illegal, Legal, Unverified};

fn illegal<T>(rule: &'static str, reason: impl Into<String>) -> Result<T, Verdict> {
    Err(Illegal {
        rule,
        reason: reason.into(),
    })
}

fn unverified<T>(reason: impl Into<String>) -> Result<T, Verdict> {
    Err(Unverified {
        reason: reason.into(),
    })
}

fn adjacent(a: &str, b: &str) -> bool {
    CampaignBoard::atlas().adjacent(a, b).unwrap_or(false)
}

fn near(from: &str, to: &str) -> bool {
    let map = CampaignBoard::atlas();
    from == to
        || adjacent(from, to)
        || map
            .neighbors(from)
            .is_ok_and(|mut n| n.any(|(_, cell)| adjacent(cell.id, to)))
}

fn stage_number(stage: Stage) -> u8 {
    match stage {
        Stage::First => 1,
        Stage::Second => 2,
        Stage::Third => 3,
    }
}

/// What the acting seat's own view shows. Nothing else reaches the rule
/// checks, except the flag that lets a host report use enemy control.
struct Position {
    stage: u8,
    /// None while replying to an approach.
    prompt: Option<Prompt>,
    tank: StopView,
    supply: Option<SupplyUnit>,
    paid: bool,
    foot: String,
    enemy: [String; 2],
    host: bool,
}

impl Position {
    fn of(game: &LandCycle, side: Side, host: bool) -> Option<Self> {
        if let Some(v) = game.reaction_view(side) {
            return Some(Self {
                stage: stage_number(v.stage),
                prompt: None,
                tank: v.tank,
                supply: v.supply,
                paid: v.paid,
                foot: v.friendly_foot,
                enemy: v.enemy_hexes,
                host,
            });
        }
        let v = game.view(side)?;
        Some(Self {
            stage: stage_number(v.stage),
            prompt: Some(v.prompt),
            tank: v.tank,
            supply: v.supply,
            paid: v.paid,
            foot: v.friendly_foot,
            enemy: v.enemy_hexes,
            host,
        })
    }

    fn beside_enemy(&self, hex: &str) -> bool {
        self.enemy.iter().any(|e| adjacent(e, hex))
    }

    /// Host reports only. In this exercise the two enemy battalions control
    /// adjacent hexes when stacked together, and never when apart (§10.11).
    /// A seat can see the stack but not the strength that this rests on.
    fn controlled(&self, hex: &str) -> bool {
        self.host && self.enemy[0] == self.enemy[1] && self.beside_enemy(hex)
    }

    fn check(&self, order: &Order) -> Result<(), Verdict> {
        match (self.prompt, order.react) {
            (None, false) => {
                return illegal("8.51", "a reply to the enemy approach is due first");
            }
            (Some(_), true) => {
                return illegal("8.51", "no enemy unit has just moved next to this side");
            }
            _ => (),
        }
        match (self.prompt, &order.action) {
            (Some(Prompt::Order), Action::Order(_)) => Ok(()),
            (Some(Prompt::Order), _) => illegal(
                "5.2",
                "the turn order (first or second) must be chosen first",
            ),
            (Some(Prompt::Movement) | None, Action::Pass) => Ok(()),
            (Some(Prompt::Movement) | None, Action::Move(path)) => self.check_move(path),
            (Some(Prompt::Movement), _) => {
                illegal("5.2", "this side must move or hold at this point")
            }
            (None, _) => illegal("8.51", "a reply can only be a move or hold"),
            (Some(Prompt::Continue { .. }), Action::Finish) => Ok(()),
            (Some(Prompt::Continue { may_repeat }), Action::Repeat) => {
                if may_repeat {
                    Ok(())
                } else if !self.enemy.iter().any(|e| near(&self.tank.movement.hex, e)) {
                    illegal(
                        "8.23",
                        "the tank stopped more than two hexes from any enemy",
                    )
                } else {
                    unverified(
                        "the engine only offers another segment to a tank that moved \
                         this stage and has CP left for one more hex",
                    )
                }
            }
            (Some(Prompt::Continue { .. }), _) => illegal(
                "8.22",
                "this movement segment is over, so choose again or done first",
            ),
        }
    }

    /// Report a definite breach anywhere on the route before any doubt.
    fn check_move(&self, path: &[String]) -> Result<(), Verdict> {
        let react = self.prompt.is_none();
        let here = &self.tank.movement.hex;
        let last = path.len() - 1;
        if &path[0] != here {
            return illegal("8.13", format!("the tank is at {here}, not {}", path[0]));
        }
        for pair in path.windows(2) {
            if !adjacent(&pair[0], &pair[1]) {
                return illegal("8.13", format!("{} and {} do not touch", pair[0], pair[1]));
            }
        }
        for (i, hex) in path.iter().enumerate().skip(1) {
            if self.enemy.contains(hex) {
                return illegal("8.13", format!("an enemy unit is in {hex}"));
            }
            // §10.26: a friendly combat unit in the hex negates control.
            if self.controlled(hex) && hex != &self.foot {
                if react {
                    return illegal(
                        "8.55",
                        format!("a reaction cannot enter enemy control at {hex}"),
                    );
                }
                if i < last {
                    return illegal(
                        "8.14",
                        format!("the tank must stop on entering enemy control at {hex}"),
                    );
                }
            }
        }
        self.check_supply()?;

        let patch = Board::route_patch();
        if let Some(hex) = path.iter().find(|hex| !patch.contains(hex)) {
            return unverified(format!(
                "{hex} is outside the 21 hexes this exercise has terrain costs for"
            ));
        }
        let cost: u32 = path
            .windows(2)
            .map(|p| patch.edge_cost(&p[0], &p[1]).map_or(0, u32::from))
            .sum();
        let left = self.tank.usable_half_cp();
        if cost > left {
            return unverified(format!(
                "it costs {} CP with {} left. Rule 8.16 allows going over, but the \
                 engine does not work out the penalty here",
                half(cost),
                half(left)
            ));
        }
        for (i, hex) in path.iter().enumerate() {
            let doubt = if self.host {
                // Both cases rest on disputed readings of §§8.15 and 8.55.
                self.controlled(hex) && (i == 0 || (react && hex == &self.foot))
            } else {
                // A phasing move may always end beside an enemy.
                self.beside_enemy(hex) && i > 0 && (react || i < last)
            };
            if doubt {
                return unverified(format!(
                    "{hex} is next to an enemy, and whether the tank may {} depends on \
                     facts {}",
                    if react {
                        "enter"
                    } else {
                        "leave it in this order"
                    },
                    if self.host {
                        "still in dispute"
                    } else {
                        "this side cannot see"
                    }
                ));
            }
        }
        Ok(())
    }

    /// §§32.15–16, 32.23–24. The first move each stage draws two Fuel Points
    /// from the supply unit, traced as a truck over at most half the CPA.
    fn check_supply(&self) -> Result<(), Verdict> {
        if self.paid {
            return Ok(());
        }
        let Some(supply) = self.supply.as_ref().filter(|s| s.fuel >= 2) else {
            return illegal("32.23", "the supply unit cannot provide the 2 fuel needed");
        };
        // Every hex enemy control might close, or only those it does close.
        let maybe = |hex: &str| hex != self.foot && self.beside_enemy(hex);
        let surely = |hex: &str| hex != self.foot && self.controlled(hex);
        // Unpriced ground could be as cheap as a road, at half a CP a hex.
        if !self.reaches(&supply.hex, 1, surely) {
            return illegal(
                "32.16",
                format!("the supply unit at {} is out of reach", supply.hex),
            );
        }
        let known = if self.host {
            self.reaches(&supply.hex, u32::MAX, surely)
        } else {
            self.reaches(&supply.hex, u32::MAX, maybe)
        };
        if !known {
            return unverified(format!(
                "whether the supply unit at {} is in reach is not certain",
                supply.hex
            ));
        }
        Ok(())
    }

    /// Cheapest truck route to the goal, charging `unpriced` half CP for a
    /// step the exercise has no terrain cost for.
    fn reaches(&self, goal: &str, unpriced: u32, closed: impl Fn(&str) -> bool) -> bool {
        // Half of the tank's CPA of 15, in half CP.
        const RANGE: u32 = 15;
        let map = CampaignBoard::atlas();
        let patch = Board::route_patch();
        let mut best = BTreeMap::from([(self.tank.movement.hex.as_str(), 0u32)]);
        let mut queue = vec![(self.tank.movement.hex.as_str(), 0u32)];
        while let Some((here, spent)) = queue.pop() {
            if here == goal {
                return true;
            }
            for (_, cell) in map.neighbors(here).expect("validated hex") {
                let step = patch.edge_cost(here, cell.id).map_or(unpriced, u32::from);
                let total = spent.saturating_add(step);
                if total > RANGE
                    || self.enemy.iter().any(|e| e == cell.id)
                    || closed(cell.id)
                    || best.get(cell.id).is_some_and(|&b| b <= total)
                {
                    continue;
                }
                best.insert(cell.id, total);
                queue.push((cell.id, total));
            }
        }
        false
    }
}

struct Proposal {
    line: usize,
    text: String,
    /// `?` lines are alternatives. They never change the position.
    option: bool,
    /// Recorded as rejected, so play went on from the same position.
    refused: bool,
    parsed: Result<(u8, Order), Verdict>,
}

fn parse(order: &str) -> Result<(u8, Order), Verdict> {
    let unread = |e: String| Unverified {
        reason: format!("cannot read this order: {e}"),
    };
    let (label, rest) = order
        .split_once(' ')
        .ok_or_else(|| unread("expected a turn number and an order".into()))?;
    let (turn, stage) = label
        .split_once('.')
        .and_then(|(t, s)| Some((t.parse::<u8>().ok()?, s.parse::<u8>().ok()?)))
        .filter(|(t, s)| *t > 0 && (1..=3).contains(s))
        .ok_or_else(|| unread(format!("bad turn number {label:?}")))?;
    // A hex that is not on the map is a rules answer, not a typing error.
    let words: Vec<_> = rest.split_whitespace().collect();
    if let [_, "Tk", path] | [_, "react", "Tk", path] = words[..] {
        for id in path.split('-') {
            use cna_engine::board::LookupError::*;
            match CampaignBoard::atlas().resolve(id) {
                Err(UnknownAddress) => {
                    return illegal("8.13", format!("there is no hex {id:?} on the map"));
                }
                Err(OffMapBox) => return unverified(format!("{id} is an off-map box")),
                Ok(_) => (),
            }
        }
    }
    let order = read_order(rest).map_err(unread)?;
    if turn != TURN {
        return unverified(format!("this exercise only covers game-turn {TURN}"));
    }
    Ok((stage, order))
}

fn proposals(text: &str) -> Result<(Setup, Vec<Proposal>), String> {
    let mut tags = Tags::new();
    let mut found = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split('{').next().unwrap().trim();
        if line.starts_with('[') {
            read_tag(line, &mut tags).map_err(|e| format!("line {}: {e}", n + 1))?;
            continue;
        }
        let (option, line) = match line.strip_prefix('?') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, line),
        };
        let (order, result) = line.split_once(" = ").unwrap_or((line, ""));
        if order.is_empty()
            || order.starts_with('*')
            || order.split_whitespace().nth(1) == Some("plan")
        {
            continue;
        }
        found.push(Proposal {
            line: n + 1,
            text: order.trim().into(),
            option,
            refused: result.trim_start().starts_with("rejected"),
            parsed: parse(order.trim()),
        });
    }
    Ok((read_setup(&tags)?, found))
}

fn due(game: &LandCycle) -> Option<Side> {
    game.actor().or_else(|| game.reaction_actor())
}

fn judge(game: &LandCycle, stage: u8, order: &Order, host: bool) -> Result<(), Verdict> {
    if due(game).is_none() {
        return match game.boundary() {
            Some(Boundary::TurnEnd) => illegal("5.2", "this game-turn is already over"),
            _ => unverified("the engine stopped here, before rules it does not cover yet"),
        };
    }
    let Some(position) = Position::of(game, order.side, host) else {
        return illegal("5.2", "no order is due from this side now");
    };
    if stage != position.stage {
        return illegal("5.2", format!("play is in {TURN}.{}", position.stage));
    }
    position.check(order)
}

fn submit(game: &mut LandCycle, order: &Order) -> Result<(), Reject> {
    let side = order.side;
    let action = order.action.clone();
    if order.react {
        let revision = game.reaction_view(side).map_or(0, |v| v.revision);
        game.respond(side, revision, action).map(|_| ())
    } else {
        let revision = game.view(side).map_or(0, |v| v.revision);
        game.submit(side, revision, action).map(|_| ())
    }
}

/// Combine the rule checks with the engine's own answer. The game keeps an
/// accepted order and is unchanged by a refused one.
fn settle(game: &mut LandCycle, stage: u8, order: &Order) -> Verdict {
    let rules = judge(game, stage, order, true);
    if let Err(Unverified { reason }) = rules {
        return Unverified { reason };
    }
    // Never play an order the checks call illegal: try it on a copy.
    let answer = if rules.is_ok() {
        submit(game, order)
    } else {
        submit(&mut copy(game), order)
    };
    match (rules, answer) {
        (Ok(()), Ok(())) => Legal,
        (Ok(()), Err(Reject::Transit(transit::Error::Blocked))) => Unverified {
            reason: "it passes next to the enemy tank, which may react. End the move \
                     there so the engine can ask"
                .into(),
        },
        (Ok(()), Err(Reject::Referee)) => Unverified {
            reason: "the file has no dice left for the breakdown check".into(),
        },
        // The engine does not read turn labels, so it can accept the order.
        (Err(verdict), answer) if answer.is_err() || stage != current(game) => verdict,
        (_, answer) => Unverified {
            reason: format!("the audit and the engine disagree ({answer:?}). Please report this"),
        },
    }
}

fn current(game: &LandCycle) -> u8 {
    due(game)
        .and_then(|side| Position::of(game, side, false))
        .map_or(0, |p| p.stage)
}

fn copy(game: &LandCycle) -> LandCycle {
    LandCycle::replay(game.audit().setup.clone(), game.audit()).expect("the engine's own record")
}

/// Judge a list of orders on behalf of the host. Plain lines are played in
/// sequence using the file's dice. After one that is not legal, the position
/// is unknown, so later lines are unverified. Lines starting with `?` are
/// separate alternatives at that point. Never show this report to a seat.
pub fn host(text: &str) -> Result<Vec<Finding>, String> {
    let (setup, list) = proposals(text)?;
    let mut game = LandCycle::new(setup).map_err(|e| format!("setup: {e:?}"))?;
    let mut lost: Option<usize> = None;
    Ok(list
        .into_iter()
        .map(|p| {
            let verdict = match (lost, p.parsed) {
                (Some(line), _) => Unverified {
                    reason: format!("it follows line {line}, which could not be played"),
                },
                (None, Err(verdict)) => verdict,
                (None, Ok((stage, order))) if p.option => settle(&mut copy(&game), stage, &order),
                (None, Ok((stage, order))) => settle(&mut game, stage, &order),
            };
            if verdict != Legal && !p.option && !p.refused {
                lost.get_or_insert(p.line);
            }
            Finding {
                line: p.line,
                order: p.text,
                verdict,
            }
        })
        .collect())
}

/// Judge one side's `?` lines using only what that side can see. Safe to give
/// to that side. Plain lines set the position and must all be playable.
pub fn seat(text: &str, side: Side) -> Result<Vec<Finding>, String> {
    let (setup, list) = proposals(text)?;
    let mut game = LandCycle::new(setup).map_err(|e| format!("setup: {e:?}"))?;
    let mut found = Vec::new();
    for p in list {
        if p.option {
            let owner = p.text.split_whitespace().nth(1);
            if owner != Some(if side == Axis { "A" } else { "C" }) {
                continue;
            }
            let verdict = match p.parsed {
                Err(verdict) => verdict,
                Ok((stage, order)) => judge(&game, stage, &order, false).err().unwrap_or(Legal),
            };
            found.push(Finding {
                line: p.line,
                order: p.text,
                verdict,
            });
        } else {
            let played = p
                .parsed
                .ok()
                .is_some_and(|(stage, order)| settle(&mut game, stage, &order) == Legal);
            if !played && !p.refused {
                return Err(format!("line {} cannot be played", p.line));
            }
        }
    }
    Ok(found)
}

pub fn report(findings: &[Finding]) -> String {
    let mut out = String::new();
    let width = findings.iter().map(|f| f.order.len()).max().unwrap_or(0);
    let mut counts = [0; 3];
    for f in findings {
        let (i, word, why) = match &f.verdict {
            Legal => (0, "legal", String::new()),
            Illegal { rule, reason } => (1, "illegal", format!("rule {rule}: {reason}")),
            Unverified { reason } => (2, "unverified", reason.clone()),
        };
        counts[i] += 1;
        let line = format!("{:>3}  {word:<10}  {:<width$}  {why}", f.line, f.order);
        writeln!(out, "{}", line.trim_end()).unwrap();
    }
    let [legal, illegal, unverified] = counts;
    writeln!(
        out,
        "\n{legal} legal, {illegal} illegal, {unverified} unverified"
    )
    .unwrap();
    out
}
