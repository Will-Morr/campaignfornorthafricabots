//! Exploratory text notation for recorded games. See README.md.
//! Covers the opposed Land practice cycle only. The engine stays the sole
//! judge of legality: this crate parses text, submits it and writes results.
#![forbid(unsafe_code)]

pub mod audit;
/// The existing practice policies, reused unchanged to expand plans.
#[allow(dead_code)]
#[path = "../../../bots/examples/land_cycle.rs"]
pub mod policy;

use cna_engine::{
    board::CampaignBoard,
    clock::Stage,
    initiative::Choice,
    land_cycle::{Action, Boundary, Deployment, Feedback, LandCycle, Reject, Setup, SupplyUnit},
    referee::TankProfile,
    Side::{self, Axis, Commonwealth},
};
use policy::{Bot, Bots};
use std::fmt::Write;

/// The engine's Land practice cycle is always game-turn 3.
const TURN: u8 = 3;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Order {
    pub side: Side,
    pub react: bool,
    pub action: Action,
}

/// A parsed host record. Recorded results are checked by [replay], which
/// writes the game again and compares the whole text.
pub struct Game {
    pub setup: Setup,
    pub plans: [Option<Bot>; 2],
    pub orders: Vec<Order>,
}

pub struct Record {
    /// Everything, including dice. Never show this to a seat.
    pub host: String,
    /// Built only from that seat's own views and feedback.
    pub seats: [String; 2],
}

fn index(side: Side) -> usize {
    usize::from(side == Commonwealth)
}

fn code(side: Side) -> char {
    if side == Axis {
        'A'
    } else {
        'C'
    }
}

fn side(word: &str) -> Result<Side, String> {
    match word {
        "A" => Ok(Axis),
        "C" => Ok(Commonwealth),
        _ => Err(format!("expected side A or C, found {word:?}")),
    }
}

fn hex(id: &str) -> Result<&'static str, String> {
    CampaignBoard::atlas()
        .resolve(id)
        .map(|cell| cell.id)
        .map_err(|_| format!("unknown hex {id:?}"))
}

fn half(value: u32) -> String {
    let point = if value % 2 == 1 { ".5" } else { "" };
    format!("{}{point}", value / 2)
}

fn digits(roll: &[u8]) -> String {
    roll.iter().map(u8::to_string).collect()
}

fn rolls(all: impl IntoIterator<Item = impl AsRef<[u8]>>) -> String {
    let all: Vec<_> = all.into_iter().map(|r| digits(r.as_ref())).collect();
    all.join(" ")
}

// ---- Writing ----

fn write_action(order: &Order) -> String {
    let what = match &order.action {
        Action::Order(Choice::First) => "first".into(),
        Action::Order(Choice::Second) => "second".into(),
        Action::Move(path) => format!("Tk {}", path.join("-")),
        Action::Pass => "hold".into(),
        Action::Repeat => "again".into(),
        Action::Finish => "done".into(),
    };
    let react = if order.react { "react " } else { "" };
    format!("{} {react}{what}", code(order.side))
}

fn write_plan(side: Side, bot: &Bot) -> String {
    format!(
        "{} plan Tk goal {} rally {} pace {}\n",
        code(side),
        bot.objective,
        bot.rally,
        bot.pace
    )
}

fn write_deployment(side: Side, d: &Deployment, out: &mut String) {
    let side = code(side);
    write!(out, "[{side} \"Tk@{} Ft@{}", d.tank, d.foot).unwrap();
    if let Some(s) = &d.supply {
        write!(out, " Su@{}:{}a{}f", s.hex, s.ammo, s.fuel).unwrap();
    }
    out.push_str("\"]\n");
}

fn write_header(setup: &Setup, view: &str) -> String {
    format!(
        "[Game \"The Campaign for North Africa\"]\n[Notation \"0.1\"]\n\
         [Rules \"land-practice\"]\n[View \"{view}\"]\n{}",
        if view == "Host" {
            let mut tags = String::new();
            write_deployment(Axis, &setup.axis, &mut tags);
            write_deployment(Commonwealth, &setup.commonwealth, &mut tags);
            for (name, dice) in [
                ("Initiative", rolls(&setup.initiative)),
                ("Weather", rolls(&setup.weather)),
                ("A", rolls(&setup.axis.dice)),
                ("C", rolls(&setup.commonwealth.dice)),
            ] {
                writeln!(tags, "[Dice.{name} \"{dice}\"]").unwrap();
            }
            tags
        } else {
            let (side, own) = if view == "A" {
                (Axis, &setup.axis)
            } else {
                (Commonwealth, &setup.commonwealth)
            };
            let mut tags = String::new();
            write_deployment(side, own, &mut tags);
            tags
        }
    )
}

/// The owner's own answer, from Feedback alone.
fn write_feedback(result: &Result<Feedback, Reject>, moved: bool) -> String {
    match result {
        Err(reason) => format!(" = rejected {reason:?}"),
        Ok(f) if moved => {
            let mut text = format!(
                " = cp {} bp {}",
                half(f.tank.movement.remaining_half_cp),
                half(f.tank.tank.cumulative_half_bp)
            );
            if let Some(s) = &f.supply {
                write!(text, " fuel {}", s.fuel).unwrap();
            }
            if f.controlled == Some(true) {
                text.push_str(" zoc");
            }
            if !f.pending_response && f.tank.tank.broken > 0 {
                text.push_str(" broken");
            }
            text
        }
        Ok(_) => String::new(),
    }
}

fn write_end(boundary: Option<Boundary>) -> String {
    match boundary {
        None => "* open".into(),
        Some(Boundary::TurnEnd) => "* turn end".into(),
        Some(Boundary::Weather(w)) => format!("* stopped weather {w:?}"),
        Some(Boundary::AfterStop {
            reaction_check,
            enemy_control,
            breakdown,
        }) => {
            let mut text = String::from("* stopped");
            for (on, word) in [
                (reaction_check, " reaction"),
                (enemy_control, " combat"),
                (breakdown, " breakdown"),
            ] {
                if on {
                    text.push_str(word);
                }
            }
            text
        }
    }
}

/// Drives the engine and writes all three records as it goes.
struct Scribe {
    game: LandCycle,
    record: Record,
    seen: [Option<[String; 2]>; 2],
    weather: [Option<u8>; 2],
}

impl Scribe {
    fn new(setup: &Setup, plans: &[Option<Bot>; 2]) -> Result<Self, String> {
        let game = LandCycle::new(setup.clone()).map_err(|e| format!("setup: {e:?}"))?;
        let mut record = Record {
            host: write_header(setup, "Host"),
            seats: ["A", "C"].map(|view| write_header(setup, view)),
        };
        for side in [Axis, Commonwealth] {
            if let Some(bot) = &plans[index(side)] {
                let line = write_plan(side, bot);
                record.host.push_str(&line);
                record.seats[index(side)].push_str(&line);
            }
        }
        record.host.push('\n');
        record.seats.iter_mut().for_each(|s| s.push('\n'));
        Ok(Self {
            game,
            record,
            seen: [None, None],
            weather: [None, None],
        })
    }

    fn side(&self) -> Option<(Side, bool)> {
        self.game
            .actor()
            .map(|s| (s, false))
            .or_else(|| self.game.reaction_actor().map(|s| (s, true)))
    }

    /// Note what the seat's current prompt shows, only when it changes.
    fn sight(&mut self, side: Side, at: &str, enemy: [String; 2]) {
        let i = index(side);
        if self.seen[i].as_ref() != Some(&enemy) {
            let foe = code(side.other());
            let [a, b] = &enemy;
            writeln!(self.record.seats[i], "{at} {foe} seen {a} {b}").unwrap();
            self.seen[i] = Some(enemy);
        }
    }

    fn order(&mut self, action: Action) -> Result<(), String> {
        let (side, react) = self.side().ok_or("no order is due here")?;
        let i = index(side);
        let (stage, revision, enemy, weather) = if react {
            let v = self.game.reaction_view(side).unwrap();
            (v.stage, v.revision, v.enemy_hexes, None)
        } else {
            let v = self.game.view(side).unwrap();
            (v.stage, v.revision, v.enemy_hexes, v.weather)
        };
        let stage = match stage {
            Stage::First => 1,
            Stage::Second => 2,
            Stage::Third => 3,
        };
        let at = format!("{TURN}.{stage}");
        if let Some(w) = weather {
            if self.weather[i] != Some(stage) {
                writeln!(self.record.seats[i], "{at} wx {w:?}").unwrap();
                self.weather[i] = Some(stage);
            }
        }
        self.sight(side, &at, enemy);

        let moved = matches!(action, Action::Move(_));
        let line = format!(
            "{at} {}",
            write_action(&Order {
                side,
                react,
                action: action.clone(),
            })
        );
        let result = if react {
            self.game.respond(side, revision, action)
        } else {
            self.game.submit(side, revision, action)
        };
        let answer = write_feedback(&result, moved);
        writeln!(self.record.seats[i], "{line}{answer}").unwrap();
        write!(self.record.host, "{line}{answer}").unwrap();
        // Dice and the referee's findings go to the host record alone.
        let attempt = self.game.audit().attempts.last().unwrap();
        if let Some(draw) = &attempt.weather_draw {
            write!(self.record.host, " = wx {}", digits(draw)).unwrap();
        }
        if let Some(dice) = attempt.stop.and_then(|s| s.dice) {
            write!(self.record.host, " dice {}", digits(&dice)).unwrap();
        }
        self.record.host.push('\n');
        Ok(())
    }

    fn finish(mut self) -> Record {
        for side in [Axis, Commonwealth] {
            if let Some(v) = self.game.settled_view(side) {
                self.sight(side, "end", v.enemy_hexes);
            }
        }
        let end = write_end(self.game.boundary());
        writeln!(self.record.host, "{end}").unwrap();
        self.record
    }
}

/// Let the practice policies play a setup from two plans.
pub fn play(setup: &Setup, bots: Bots) -> Result<Record, String> {
    let plans = [Some(bots.axis), Some(bots.commonwealth)];
    // The policies drive a scratch game. Only their orders are carried over.
    let mut scratch = LandCycle::new(setup.clone()).map_err(|e| format!("setup: {e:?}"))?;
    policy::run(&mut scratch, bots).map_err(|e| format!("policy order rejected: {e:?}"))?;
    let mut scribe = Scribe::new(setup, &plans)?;
    for attempt in &scratch.audit().attempts {
        scribe.order(attempt.action.clone())?;
    }
    Ok(scribe.finish())
}

// ---- Reading ----

fn read_action(words: &[&str]) -> Result<Action, String> {
    Ok(match words {
        ["first"] => Action::Order(Choice::First),
        ["second"] => Action::Order(Choice::Second),
        ["hold"] => Action::Pass,
        ["again"] => Action::Repeat,
        ["done"] => Action::Finish,
        ["Tk", path] => {
            let path: Result<Vec<_>, _> = path
                .split('-')
                .map(|id| hex(id).map(String::from))
                .collect();
            let path = path?;
            if path.len() < 2 {
                return Err("a move needs an origin and a destination".into());
            }
            Action::Move(path)
        }
        _ => return Err(format!("unknown order {:?}", words.join(" "))),
    })
}

/// One order without its turn number or result, such as `A Tk B1219-B1220`.
/// This is also the form a player or bot would submit.
pub fn read_order(text: &str) -> Result<Order, String> {
    let words: Vec<_> = text.split_whitespace().collect();
    let (first, rest) = words.split_first().ok_or("empty order")?;
    let (react, rest) = match rest {
        ["react", rest @ ..] => (true, rest),
        _ => (false, rest),
    };
    Ok(Order {
        side: side(first)?,
        react,
        action: read_action(rest)?,
    })
}

fn read_plan(words: &[&str]) -> Result<(Side, Bot), String> {
    let [who, "plan", "Tk", "goal", goal, "rally", rally, "pace", pace] = words else {
        return Err("a plan reads: A plan Tk goal HEX rally HEX pace N".into());
    };
    Ok((
        side(who)?,
        Bot {
            objective: hex(goal)?,
            rally: hex(rally)?,
            pace: pace.parse().map_err(|_| format!("bad pace {pace:?}"))?,
        },
    ))
}

fn read_roll(text: &str) -> Result<Vec<u8>, String> {
    text.bytes()
        .map(|b| match b {
            b'1'..=b'6' => Ok(b - b'0'),
            _ => Err(format!("bad dice {text:?}")),
        })
        .collect()
}

fn read_pairs(text: &str) -> Result<Vec<[u8; 2]>, String> {
    text.split_whitespace()
        .map(|roll| {
            read_roll(roll)?
                .try_into()
                .map_err(|_| format!("expected two dice, found {roll:?}"))
        })
        .collect()
}

fn read_supply(text: &str) -> Option<SupplyUnit> {
    let (hex, stock) = text.split_once(':')?;
    let (ammo, fuel) = stock.strip_suffix('f')?.split_once('a')?;
    Some(SupplyUnit {
        hex: hex.into(),
        ammo: ammo.parse().ok()?,
        fuel: fuel.parse().ok()?,
    })
}

fn read_deployment(text: &str, dice: Vec<[u8; 2]>) -> Result<Deployment, String> {
    let (mut tank, mut foot, mut supply) = (None, None, None);
    for word in text.split_whitespace() {
        let bad = || format!("bad deployment {word:?}");
        match word.split_once('@').ok_or_else(bad)? {
            ("Tk", id) if tank.is_none() => tank = Some(hex(id)?),
            ("Ft", id) if foot.is_none() => foot = Some(hex(id)?),
            ("Su", rest) if supply.is_none() => {
                supply = Some(read_supply(rest).ok_or_else(bad)?);
            }
            _ => return Err(bad()),
        }
    }
    Ok(Deployment {
        tank: tank.ok_or("missing Tk")?.into(),
        foot: foot.ok_or("missing Ft")?.into(),
        profile: TankProfile::Synthetic,
        supply,
        dice,
    })
}

type Tags<'a> = std::collections::BTreeMap<&'a str, &'a str>;

fn read_tag<'a>(line: &'a str, tags: &mut Tags<'a>) -> Result<(), String> {
    let (name, value) = line
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix("\"]"))
        .and_then(|t| t.split_once(" \""))
        .ok_or("bad tag")?;
    if tags.insert(name, value).is_some() {
        return Err(format!("repeated tag {name}"));
    }
    Ok(())
}

/// The starting position and dice, from a host record's tags.
fn read_setup(tags: &Tags) -> Result<Setup, String> {
    let tag = |name: &str| {
        tags.get(name)
            .copied()
            .ok_or_else(|| format!("missing tag {name}"))
    };
    for (name, want) in [
        ("Notation", "0.1"),
        ("Rules", "land-practice"),
        ("View", "Host"),
    ] {
        if tag(name)? != want {
            return Err(format!("{name} must be {want:?}"));
        }
    }
    let weather: Result<Vec<_>, _> = tag("Dice.Weather")?
        .split_whitespace()
        .map(read_roll)
        .collect();
    Ok(Setup {
        axis: read_deployment(tag("A")?, read_pairs(tag("Dice.A")?)?)?,
        commonwealth: read_deployment(tag("C")?, read_pairs(tag("Dice.C")?)?)?,
        initiative: read_pairs(tag("Dice.Initiative")?)?,
        weather: weather?
            .try_into()
            .map_err(|_| "expected three weather rolls")?,
    })
}

/// Read a host record. Errors name the line.
pub fn read(text: &str) -> Result<Game, String> {
    let mut tags = Tags::new();
    let mut plans = [None, None];
    let mut orders = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let at = |e: String| format!("line {}: {e}", n + 1);
        let line = raw.split('{').next().unwrap().trim();
        if line.is_empty() || line.starts_with('*') {
            continue;
        }
        if line.starts_with('[') {
            read_tag(line, &mut tags).map_err(at)?;
            continue;
        }
        // Everything after the first " = " is a recorded result.
        let order = line.split(" = ").next().unwrap();
        let words: Vec<_> = order.split_whitespace().collect();
        if words.get(1) == Some(&"plan") {
            let (side, bot) = read_plan(&words).map_err(at)?;
            if plans[index(side)].replace(bot).is_some() {
                return Err(at("one plan per side".into()));
            }
            continue;
        }
        let (_turn, order) = order
            .split_once(' ')
            .filter(|(t, _)| matches!(*t, "3.1" | "3.2" | "3.3"))
            .ok_or_else(|| at("expected a turn number, 3.1 to 3.3".into()))?;
        orders.push(read_order(order).map_err(at)?);
    }
    Ok(Game {
        setup: read_setup(&tags)?,
        plans,
        orders,
    })
}

/// Resubmit every recorded order, never consulting a policy.
pub fn resubmit(game: &Game) -> Result<Record, String> {
    let mut scribe = Scribe::new(&game.setup, &game.plans)?;
    for (n, order) in game.orders.iter().enumerate() {
        if scribe.side() != Some((order.side, order.react)) {
            return Err(format!(
                "order {}: {:?} is out of turn",
                n + 1,
                write_action(order)
            ));
        }
        scribe.order(order.action.clone())?;
    }
    Ok(scribe.finish())
}

/// Replay a host record and require the same results line for line.
/// Comments and blank lines are ignored.
pub fn replay(text: &str) -> Result<Record, String> {
    let record = resubmit(&read(text)?)?;
    let plain = |text: &str| -> Vec<String> {
        text.lines()
            .map(|l| l.split('{').next().unwrap().trim().to_string())
            .filter(|l| !l.is_empty())
            .collect()
    };
    let (want, got) = (plain(text), plain(&record.host));
    if want != got {
        let n = want.iter().zip(&got).take_while(|(a, b)| a == b).count();
        let show = |lines: &[String]| lines.get(n).cloned().unwrap_or("nothing".into());
        return Err(format!(
            "recorded {:?}, but the engine gives {:?}",
            show(&want),
            show(&got)
        ));
    }
    Ok(record)
}

/// Play out a file that has a setup and two plans, ignoring any orders.
pub fn expand(text: &str) -> Result<Record, String> {
    let game = read(text)?;
    let [Some(axis), Some(commonwealth)] = game.plans else {
        return Err("both sides need a plan".into());
    };
    play(&game.setup, Bots { axis, commonwealth })
}
