use cna_engine::{
    board::CampaignBoard,
    land_cycle::{LandCycle, Setup},
    Side::{self, Axis, Commonwealth},
};
use cna_notation::{
    audit::{host, seat, Finding, Verdict},
    play,
    policy::{crossing, dispatch, Bots, FollowUp},
    resubmit, Game, Order,
};
use std::collections::BTreeMap;

const HOLD: &str = include_str!("../games/hold.cna");
const QUIET: &str = include_str!("../games/quiet.cna");
const PROPOSED: &str = include_str!("../games/proposed.cna");

/// The record's lines so far, for every point in the game.
fn positions(record: &str) -> Vec<String> {
    let lines: Vec<_> = record.lines().filter(|l| !l.starts_with('*')).collect();
    (0..=lines.len())
        .filter(|&n| n == lines.len() || lines[n].starts_with("3."))
        .map(|n| lines[..n].join("\n") + "\n")
        .collect()
}

/// Every order the notation can write, with all walks of up to `steps` hexes
/// on the whole map from the given hexes, in every stage's label.
fn everything(from: &[&str], steps: usize) -> String {
    let map = CampaignBoard::atlas();
    let mut walks: Vec<Vec<&str>> = from.iter().map(|&h| vec![h]).collect();
    let mut words: Vec<String> = ["first", "second", "hold", "again", "done"]
        .map(String::from)
        .into();
    words.push("Tk B1219-B1225".into());
    for _ in 0..steps {
        walks = walks
            .iter()
            .flat_map(|walk| {
                map.neighbors(walk[walk.len() - 1])
                    .unwrap()
                    .map(|(_, cell)| [&walk[..], &[cell.id]].concat())
            })
            .collect();
        words.extend(walks.iter().map(|w| format!("Tk {}", w.join("-"))));
    }
    let mut text = String::new();
    for word in words {
        for who in ["A", "A react", "C", "C react"] {
            text += &format!("? 3.1 {who} {word}\n? 3.2 {who} {word}\n");
        }
    }
    text
}

fn code(side: Side) -> &'static str {
    if side == Axis {
        "A"
    } else {
        "C"
    }
}

fn reason(finding: &Finding) -> &str {
    match &finding.verdict {
        Verdict::Legal => "",
        Verdict::Illegal { reason, .. } | Verdict::Unverified { reason } => reason,
    }
}

/// Where each tank stands: the last hex it moved to, or its start.
fn tanks(position: &str) -> Vec<&str> {
    ["A", "C"]
        .map(|side| {
            let start = position
                .split(&format!("[{side} \"Tk@"))
                .nth(1)
                .map(|t| &t[..5]);
            position
                .lines()
                .filter(|l| l.starts_with("3."))
                .filter(|l| l.split(' ').nth(1) == Some(side) && l.contains(" Tk "))
                .filter_map(|l| l.split(" = ").next()?.rsplit('-').next())
                .next_back()
                .or(start)
                .unwrap()
        })
        .into()
}

/// At every point of a game, try every order. The audit must match the engine
/// on each, and a seat's verdict must hold up against the host's.
fn sweep(setup: Setup, bots: Bots) {
    let mut counts = [0; 3];
    for position in positions(&play(&setup, bots).unwrap().host) {
        let text = position.clone() + &everything(&tanks(&position), 3);
        let all = host(&text).unwrap();
        for f in &all {
            assert!(!reason(f).contains("disagree"), "{position}{f:?}");
            counts[match f.verdict {
                Verdict::Legal => 0,
                Verdict::Illegal { .. } => 1,
                Verdict::Unverified { .. } => 2,
            }] += 1;
        }
        let full: BTreeMap<_, _> = all.iter().map(|f| (f.line, &f.verdict)).collect();
        for side in [Axis, Commonwealth] {
            for own in seat(&text, side).unwrap() {
                let truth = full[&own.line];
                match own.verdict {
                    Verdict::Legal => assert_eq!(truth, &Verdict::Legal, "{own:?}"),
                    // The host may know of an earlier breach on the route.
                    Verdict::Illegal { .. } => {
                        assert!(matches!(truth, Verdict::Illegal { .. }), "{own:?}");
                    }
                    Verdict::Unverified { .. } => (),
                }
            }
        }
    }
    println!("legal, illegal, unverified: {counts:?}");
    assert!(counts.iter().all(|&n| n > 0), "{counts:?}");
}

#[test]
fn sweep_quiet() {
    sweep(Setup::practice(), Bots::quiet());
}

#[test]
fn sweep_hold() {
    sweep(Setup::practice(), Bots::opposed("B1221"));
}

#[test]
fn sweep_withdraw() {
    sweep(Setup::practice(), Bots::opposed("B1220"));
}

#[test]
fn sweep_short_of_fuel() {
    let mut setup = Setup::practice();
    setup.axis.supply.as_mut().unwrap().fuel = 2;
    sweep(setup, Bots::opposed("B1220"));
}

#[test]
fn sweep_without_supply() {
    let mut setup = Setup::practice();
    setup.commonwealth.supply = None;
    sweep(setup, Bots::quiet());
}

#[test]
fn sweep_crossing() {
    let (setup, bots) = crossing("B1322");
    sweep(setup, bots);
}

#[test]
fn a_seat_report_ignores_everything_that_seat_cannot_see() {
    // Swap which enemy counter is the tank, its stores and all the dice.
    let mut other = Setup::practice();
    let c = &mut other.commonwealth;
    std::mem::swap(&mut c.tank, &mut c.foot);
    c.supply = None;
    c.dice = vec![[6, 6]; 9];
    other.weather = [vec![3, 3], vec![1, 2], vec![2, 2]];
    let opening = |setup: &Setup| {
        let text = play(setup, Bots::quiet()).unwrap().host;
        positions(&text)[0].clone()
    };
    let orders = everything(&["B1219"], 3) + &everything(&["B1224"], 1);
    let [first, second] =
        [Setup::practice(), other].map(|s| seat(&(opening(&s) + &orders), Axis).unwrap());
    let plain =
        |all: Vec<Finding>| -> Vec<_> { all.into_iter().map(|f| (f.order, f.verdict)).collect() };
    assert_eq!(plain(first), plain(second));
}

#[test]
fn recorded_games_are_legal_throughout() {
    for text in [HOLD, QUIET] {
        assert!(host(text)
            .unwrap()
            .iter()
            .all(|f| f.verdict == Verdict::Legal));
    }
    // Longer game with repeated segments, taken from the engine's own record.
    let (setup, bots) = crossing("B1322");
    let mut game = LandCycle::new(setup).unwrap();
    let mut follow = FollowUp::default();
    while dispatch(&mut game, bots, Some(&mut follow)).unwrap() {}
    let attempts = &game.audit().attempts;
    let orders = attempts
        .iter()
        .map(|a| Order {
            side: a.actor,
            react: a.reaction_reply,
            action: a.action.clone(),
        })
        .collect();
    let text = resubmit(&Game {
        setup: game.audit().setup.clone(),
        plans: [None, None],
        orders,
    })
    .unwrap()
    .host;
    assert!(text.contains(" again\n"));
    let found = host(&text).unwrap();
    assert_eq!(found.len(), attempts.len());
    assert!(found.iter().all(|f| f.verdict == Verdict::Legal));
}

fn verdicts(text: &str) -> Vec<(String, &'static str)> {
    host(text)
        .unwrap()
        .into_iter()
        .map(|f| {
            let word = match f.verdict {
                Verdict::Legal => "legal",
                Verdict::Illegal { rule, .. } => rule,
                Verdict::Unverified { .. } => "unverified",
            };
            (f.order, word)
        })
        .collect()
}

#[test]
fn the_sample_file_names_the_broken_rule() {
    let words: Vec<_> = verdicts(PROPOSED).into_iter().map(|(_, w)| w).collect();
    assert_eq!(
        words,
        [
            "legal",
            "legal",
            "8.13",
            "unverified",
            "5.2",
            "5.2",
            "legal",
            "legal",
            "legal",
            "8.14",
            "8.14",
            "8.13",
            "unverified"
        ]
    );
}

#[test]
fn going_over_the_allowance_is_unverified_because_rule_8_16_permits_it() {
    let start = HOLD.split_once("\n3.1 A Tk").unwrap().0;
    let back_and_forth = "B1219-B1119-B1219-B1119-B1219-B1119-B1219-B1119-B1219";
    let text = format!("{start}\n3.1 A Tk {back_and_forth}\n");
    assert_eq!(verdicts(&text).pop().unwrap().1, "unverified");
}

#[test]
fn nothing_after_an_unplayable_order_is_called_legal() {
    let start = HOLD.split_once("\n3.1 A Tk").unwrap().0;
    for bad in ["3.1 A Tk B1219-B1225", "3.1 A fly", "4.1 A hold"] {
        let words = verdicts(&format!("{start}\n{bad}\n3.1 A hold\n"));
        assert_eq!(words.last().unwrap().1, "unverified", "{bad}");
    }
    // A refusal that was already recorded is history, and play went on.
    let words = verdicts(&format!(
        "{start}\n3.1 A Tk B1219-B1225 = rejected Path\n3.1 A hold\n"
    ));
    assert_eq!(words[1].1, "8.13");
    assert_eq!(words[2].1, "legal");
}

#[test]
fn a_seat_only_hears_about_its_own_alternatives() {
    let axis = seat(PROPOSED, Axis).unwrap();
    assert!(!axis.is_empty());
    for (side, all) in [
        (Axis, axis),
        (Commonwealth, seat(PROPOSED, Commonwealth).unwrap()),
    ] {
        for f in all {
            assert_eq!(f.order.split(' ').nth(1), Some(code(side)));
        }
    }
}
