//! Private §64 GT1 rehearsal. Italy initially chooses B. Prior work including
//! Air is host-certified. Continue a quiet H.3.d through the choice
//! of J or one paid repeat, then exchange roles and reach Stage 2 Attrition
//! (opening-repeat.md, opening-handover.md and opening-stage-close.md).
//! See engine/fixtures/opening-{stack,funding,response,bypass}.md and
//! libyan-opening.md. Seal §59.2 before §48, then require unchanged
//! Italian deployments through Position. No §19.43. Choose the §13 order
//! through the Axis seat (opening-foot-supply.md and aresca-occupancy.md).

#[path = "opening_move/ammo.rs"]
pub mod ammo;
#[path = "opening_move/frontier.rs"]
pub mod frontier;
#[path = "opening_move/handoff.rs"]
pub mod handoff;
#[path = "opening_move/handover.rs"]
pub mod handover;
#[path = "opening_move/libyan.rs"]
pub mod libyan;
#[path = "opening_move/response.rs"]
pub mod response;
#[path = "opening_move/split.rs"]
pub mod split;
#[allow(dead_code)]
#[path = "opening_stack.rs"]
mod stack;
#[path = "opening_move/stage.rs"]
pub mod stage;
#[path = "opening_move/water.rs"]
pub mod water;

use handoff::Continuity;

use cna_engine::{
    foot_supply,
    full_clock::{self as fc, Input},
    opening_move::{Cargo, Facts, Loads, Parent},
    setup::{
        first_line::{self, FirstLineLedger, Points},
        libyan_deployment as libya,
        strength::{Duty, OpeningStrength},
        tank_command::Reading,
        Setup,
    },
    weather::Weather,
    Side::{self, Axis, Commonwealth},
};
pub use stack::policy::DutyGoal;

pub mod policy {
    use super::handoff::{MovementSeat, Observation};
    use cna_engine::{
        foot_supply::Defense,
        full_clock::{self, Required, Work},
        halfaya, movement,
        occupancy::{self, Entry},
        opening_move::{
            reply, Approach, Order,
            Parent::{self, Rha, Rnf},
            Receipt, Reject, Unit, View,
        },
        retreat::Decision,
        setup::{self, libyan_deployment as libya},
        stacking::Route,
        Side::Commonwealth,
    };

    /// Seek a separate foot counter only after preserving the desired
    /// attached infantry strength of 3 Libyan (OA p.148, §§19.13, 59.2).
    #[derive(Clone, Copy, Debug)]
    pub struct DeploymentGoal {
        pub minimum_third_toe: u16,
        pub seek_foot: bool,
    }

    pub fn deployment(view: &libya::View, goal: DeploymentGoal) -> Option<libya::Order> {
        use libya::Choice::*;
        let third = view
            .roster
            .iter()
            .find(|r| r.front() == Some("s02-r03-c06"))?;
        let infantry =
            |r: &&setup::Record| r.attached_to == Some(third.name) && r.code == Some("x");
        let strength = view
            .roster
            .iter()
            .filter(infantry)
            .try_fold(0u16, |sum, r| sum.checked_add(r.deployed_toe?))?;
        let vi = view
            .roster
            .iter()
            .filter(infantry)
            .find(|r| r.front() == Some("s02-r03-c09"))?
            .deployed_toe?;
        let choice = view
            .choices()
            .iter()
            .copied()
            .filter(|choice| {
                let retained = match choice {
                    Intact => Some(strength),
                    SeparateViOnFoot => strength.checked_sub(vi),
                };
                retained.is_some_and(|n| n >= goal.minimum_third_toe)
            })
            .max_by_key(|c| (*c == SeparateViOnFoot) == goal.seek_foot)?;
        Some(libya::Order {
            revision: view.revision,
            choice,
        })
    }

    pub fn deploy(mut seat: libya::Seat<'_>, goal: DeploymentGoal) -> Option<()> {
        let order = deployment(seat.view(), goal)?;
        seat.submit(order).ok()
    }

    #[derive(Clone, Copy, Debug)]
    pub enum Focus {
        Independent,
        InfantryBattalions,
        Guns,
        Armor,
    }

    /// Private inventory at §48 V.H.3.a. Keep both OA assignment and
    /// attachment on each record (§19.13). A gun-bearing HQ or attached
    /// battalion is not a separate deployment or an authorized action.
    pub fn inspect<'a>(seat: &Observation<'a>, goal: Focus) -> Vec<&'a setup::Record> {
        let clock = seat.clock;
        if clock.date.turn() != 1
            || clock.stage != Some(full_clock::Stage::First)
            || clock.phasing != Some(Commonwealth)
            || clock.cycle != Some(1)
            || clock.required != Required::Joint(Work::Position)
        {
            return vec![];
        }
        let Some(own) = seat.axis else { return vec![] };
        let mut records: Vec<_> = own
            .roster
            .iter()
            .filter(|r| match goal {
                Focus::Independent => r.attached_to.is_none(),
                Focus::InfantryBattalions => r.code == Some("x"),
                Focus::Guns => matches!(r.code, Some("h" | "jj")),
                Focus::Armor => r.code == Some("k"),
            })
            .collect();
        records.sort_by_key(|r| r.front());
        records
    }

    /// Query the signed-off roster without choosing a reading or assuming
    /// that an attached battalion is an additional independent counter.
    /// At and Attached refer to the main row. The note c company remains
    /// on LX(L) via company_attached_to, with no separate TOE estimate.
    #[derive(Clone, Copy, Debug)]
    pub enum TankFocus<'a> {
        Assigned(&'a str),
        Attached(&'a str),
        At(&'a str),
        Unplaced,
    }

    pub fn tanks<'a>(
        seat: &Observation<'a>,
        goal: TankFocus<'_>,
    ) -> Option<Vec<&'a setup::tank_command::Entry<'a>>> {
        let command = seat.tanks?;
        Some(
            command
                .entries
                .iter()
                .filter(|entry| match goal {
                    TankFocus::Assigned(parent) => entry.assigned_to == Some(parent),
                    TankFocus::Attached(parent) => {
                        entry.attached_to.is_some_and(|r| r.name == parent)
                    }
                    TankFocus::At(hex) => entry.hex == Some(hex),
                    TankFocus::Unplaced => entry.hex.is_none(),
                })
                .collect(),
        )
    }

    /// Independent inventory for later checks only. No funds, eligibility
    /// or action follow from this observation at Position (§§13.25, 19.43).
    pub fn foot_candidate<'a>(seat: &Observation<'a>) -> Option<&'a setup::Record> {
        let vi = seat.separate_foot?;
        inspect(seat, Focus::Independent)
            .contains(&vi)
            .then_some(vi)
    }

    /// Screen C3920 with a fully effective battalion. Otherwise shelter
    /// it one hex farther from the Commonwealth at C3919, preserving the
    /// desired basic CP for Italy's own portion (§§6.14, 13, 50–52).
    #[derive(Clone, Copy, Debug)]
    pub struct ReplyGoal {
        pub reserve_cp: u16,
    }

    pub fn choose_reply(view: &reply::View<'_>, goal: ReplyGoal) -> Option<reply::Order> {
        let own = view.axis?;
        if view.clock.required != Required::Host(Work::RetreatBeforeAssault)
            || own.decision.is_some()
        {
            return None;
        }
        // The only offered route is the assessed 1 CP Clear track.
        let withdraw = own.can_retreat
            && own.foot.is_some_and(|foot| {
                foot.defense() != Defense::Full
                    && foot.allowance.remaining_half_cp() >= 2 + 2 * u32::from(goal.reserve_cp)
            });
        Some(reply::Order {
            revision: view.clock.revision,
            decision: if withdraw {
                Decision::Retreated
            } else {
                Decision::Stayed
            },
        })
    }

    pub fn respond(mut seat: reply::Seat<'_, '_>, goal: ReplyGoal) -> Result<reply::Order, Reject> {
        let order = choose_reply(&seat.view(), goal).ok_or(Reject)?;
        seat.submit(order)?;
        Ok(order)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Goal {
        /// Try to send both before considering just the priority parent.
        pub try_both: bool,
        pub priority: Parent,
        pub allow_bypass: bool,
        pub keep_fp: u32,
    }

    fn vehicles(parent: Parent, unit: &Unit) -> u16 {
        unit.assigned.light + unit.assigned.medium + if parent == Rha { unit.toe } else { 0 }
    }

    /// Limit a repeat to one parent or consider both, visitor first.
    /// The seat determines which can depart at their actual locations.
    #[derive(Clone, Copy, Debug)]
    pub struct RepeatGoal {
        pub only: Option<Parent>,
        pub keep_fp: u32,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Target {
        Clear,
        Join,
    }

    pub fn follow(
        seat: reply::continuation::Seat<'_, '_>,
        goal: RepeatGoal,
    ) -> Result<reply::continuation::Order, Reject> {
        follow_to(seat, goal, Target::Clear)
    }

    /// Re-read the seat even between moves at the same clock revision.
    /// The opening eligibility flag cannot establish §8.23 or local fuel.
    /// If the objective is out of reach, finish instead of starting a cycle.
    pub fn follow_to(
        mut seat: reply::continuation::Seat<'_, '_>,
        goal: RepeatGoal,
        target: Target,
    ) -> Result<reply::continuation::Order, Reject> {
        use reply::continuation::{Action, Order, ROUTE};
        let view = seat.view();
        let own = view.commonwealth.ok_or(Reject)?;
        let mut candidates = [Rnf, Rha];
        candidates.sort_by_key(|&parent| own.fuel.is_some_and(|f| f.parent == parent));
        let next = candidates.into_iter().find_map(|parent| {
            if goal.only.is_some_and(|p| p != parent) {
                return None;
            }
            let (action, path): (_, &[&str]) = match target {
                Target::Join if seat.can_join(parent) => {
                    (Action::Join(parent), &["C3721", "C3821"])
                }
                Target::Clear if seat.can_move(parent) => {
                    let origin = own.hex(parent)?;
                    let start = ROUTE.iter().position(|&hex| hex == origin)?;
                    (Action::Move(parent), &ROUTE[start..])
                }
                _ => return None,
            };
            // One fresh segment bill for all entries, including occupied transit.
            let cost = halfaya::quote(path).ok()?;
            let count = vehicles(parent, own.unit(parent));
            let bill = movement::quote(&[cost.half_cp], 1, count.into()).ok()?;
            let left = own.fuel?.points.checked_sub(bill.fuel)?;
            (left >= goal.keep_fp).then_some(action)
        });
        let action = match view.clock.required {
            Required::ChooseCycle(Commonwealth) if next.is_some() => Action::Repeat,
            Required::ChooseCycle(Commonwealth) => Action::Finish,
            Required::Host(Work::Movement { .. }) => next.unwrap_or(Action::Done),
            _ => return Err(Reject),
        };
        let order = Order {
            revision: view.clock.revision,
            occupancy_revision: own.occupancy.revision,
            action,
        };
        seat.submit(order)?;
        Ok(order)
    }

    // Check the friendly load after each arrival. Only an actual vehicle
    // arrival claims track space. A previous foot stop counts on that track.
    fn affordable(v: &View, order: Order, keep_fp: u32) -> Option<()> {
        let track = halfaya::quote(&["C3721", "C3821"]).ok()?;
        let cp = match order.approach {
            Approach::Track => track.half_cp,
            Approach::Bypass => 4, // §8.37 r01 Clear, 2 CP for either class
        };
        let mut fuel = v.fuel.filter(|f| v.hex(f.parent) == Some("C3721"));
        let mut arrivals = Vec::new();
        let second = if order.first == Rnf { Rha } else { Rnf };
        for p in [order.first, second]
            .into_iter()
            .take(if order.both { 2 } else { 1 })
        {
            let u = v.unit(p);
            // Conservative policy avoids excess CP, including dry foot.
            if !u.eligible || u.allowance.remaining_half_cp() < cp.into() {
                return None;
            }
            let count = vehicles(p, u);
            if count > 0 {
                // No partial issue between dry infantry and its trucks.
                if u.water_issued < u.water_required + count {
                    return None;
                }
                // Provisional §§49.13, 49.16 whole groups, same-hex
                // first-line access across parents. See also p106 and §53.11.
                let bill = movement::quote(&[cp], 1, count.into()).ok()?.fuel;
                let source = fuel.as_mut()?;
                source.points = source.points.checked_sub(bill)?;
                if source.points < keep_fp {
                    return None;
                }
            }
            if fuel.is_some_and(|f| f.parent == p) {
                fuel = None;
            }
            arrivals.push(u.front.to_owned());
            let route = if order.approach == Approach::Track && count > 0 {
                Route::MotorizedTrack
            } else {
                Route::NoClaim
            };
            v.occupancy
                .check(&occupancy::Order {
                    expected_revision: v.occupancy.revision,
                    origin: "C3721".into(),
                    members: arrivals.clone(),
                    entries: vec![Entry {
                        hex: "C3821".into(),
                        route,
                    }],
                })
                .ok()?;
        }
        Some(())
    }

    pub fn choose(v: &View, goal: Goal) -> Option<Order> {
        if v.closed {
            return None;
        }
        for both in [true, false] {
            if both && !goal.try_both {
                continue;
            }
            // Pay the visitor before moving the fuel source. When RNF
            // walks without trucks it needs no fuel and can follow the guns.
            let first = if both {
                if vehicles(Rnf, &v.rnf) == 0 || v.fuel.is_some_and(|f| f.parent == Rnf) {
                    Rha
                } else {
                    Rnf
                }
            } else {
                goal.priority
            };
            for approach in [Approach::Track, Approach::Bypass] {
                if approach == Approach::Bypass && !goal.allow_bypass {
                    continue;
                }
                let order = Order {
                    revision: v.revision,
                    first,
                    both,
                    approach,
                };
                if affordable(v, order, goal.keep_fp).is_some() {
                    return Some(order);
                }
            }
        }
        None
    }

    pub fn act(mut seat: MovementSeat<'_, '_>, goal: Goal) -> Result<Option<Receipt>, Reject> {
        choose(seat.view(), goal)
            .map(|order| seat.submit(order))
            .transpose()
    }
}

pub fn points(light: u16, medium: u16) -> Points {
    Points {
        light,
        medium,
        heavy: 0,
    }
}

pub fn facts(carrier: Parent, rnf_water: u16, rha_water: u16) -> Facts {
    let cargo = Cargo {
        parent: carrier,
        points: 20,
    };
    Facts {
        destination: vec![],
        weather: Weather::Normal,
        clear: true,
        no_reaction: true,
        final_order: true,
        rnf_eligible: true,
        rha_eligible: true,
        prior_foot: None,
        loads: Loads {
            actor: Commonwealth,
            stores_light: carrier,
            stores_medium: [carrier; 2],
            fuel: Some(cargo),
            water: cargo,
            rnf_water,
            rha_water,
        },
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Prefix {
    pub reading: Reading,
    pub deployment: Vec<(Side, libya::Order)>,
    pub frozen: libya::View,
    pub continuity: Continuity,
    pub grants: Vec<(Side, first_line::Order)>,
    pub duties: Vec<(Side, Duty)>,
    pub supply: Option<foot_supply::Evidence>,
    pub physical: Option<Box<libyan::Record>>,
    pub rules: fc::Rulings,
    pub steps: Vec<(u64, Input)>,
}

pub struct Opening {
    reading: Reading,
    setup: Setup,
    division: libya::Ledger,
    ledger: FirstLineLedger,
    strength: OpeningStrength,
    continuity: Continuity,
}

impl Opening {
    // This rehearsal has no city proposal log. Expose only a read-only
    // reference seat for comparing the printed roster with the live one.
    #[cfg(test)]
    pub fn printed(&self, side: Side) -> cna_engine::setup::Seat<'_> {
        self.setup.seat(side)
    }

    pub fn prepare(
        rnf: Points,
        duty: DutyGoal,
        goal: policy::DeploymentGoal,
        reading: Reading,
        continuity: Continuity,
    ) -> Option<Self> {
        let setup = Setup::opening().ok()?;
        let mut division = libya::Ledger::opening(&setup).ok()?;
        policy::deploy(division.seat(Axis).ok()?, goal)?;
        division.completed()?;
        continuity.verify()?;
        let mut ledger = FirstLineLedger::opening(&setup).unwrap();
        let rha = points(5u16.checked_sub(rnf.light)?, 5u16.checked_sub(rnf.medium)?);
        stack::assign_trucks(
            ledger.seat(Commonwealth).unwrap(),
            &[("s07-r06-c15", rnf), ("s07-r04-c08", rha)],
        )
        .ok()?;
        let mut strength = OpeningStrength::opening(&setup, &ledger).unwrap();
        stack::select_duty(strength.seat(Commonwealth).unwrap(), duty).unwrap()?;
        Some(Self {
            reading,
            setup,
            division,
            ledger,
            strength,
            continuity,
        })
    }

    #[cfg(test)]
    pub fn duties(&self) -> &[(Side, Duty)] {
        self.strength.journal()
    }
}

#[cfg(not(test))]
fn main() {
    use cna_engine::full_clock::Work;
    use Parent::{Rha, Rnf};
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--split") {
        return split::diagnostic();
    }
    let opening = Opening::prepare(
        points(5, 5),
        DutyGoal::Lift {
            keep_empty: points(5, 2),
        },
        policy::DeploymentGoal {
            minimum_third_toe: 10,
            seek_foot: true,
        },
        Reading::RetainXxi,
        Continuity::UNCHANGED,
    )
    .unwrap();
    let respond = mode.as_deref() == Some("--frontier-reaction");
    let mut original = facts(Rnf, 11, 6);
    original.loads.fuel.as_mut().unwrap().points = 35;
    let mut host = opening
        .open_funded(
            &original,
            if respond {
                handoff::response_host::FUNDED
            } else {
                libyan::STATIONARY
            },
            libyan::Goal::Screen,
            if respond {
                ammo::Goal::Retain
            } else {
                ammo::Goal::AntiArmor
            },
            Commonwealth,
        )
        .unwrap();
    let mut clock = host.initial_clock();
    println!(
        "Public H.1 {:?}",
        host.observe(&mut clock, Axis).unwrap().map
    );
    let goal = policy::Goal {
        try_both: true,
        priority: Rha,
        allow_bypass: true,
        keep_fp: 3,
    };
    policy::act(host.seat(&mut clock, Commonwealth).unwrap(), goal)
        .unwrap()
        .unwrap();
    let revision = clock.view().revision;
    for side in [Axis, Commonwealth] {
        host.confirm_breakdown(&mut clock, side, revision, true)
            .unwrap();
    }
    let saved = host.save(&clock).unwrap();
    let (mut recovered, mut end) = host.restore(&saved, &clock).unwrap();
    for side in [Axis, Commonwealth] {
        assert_eq!(
            host.observe(&mut clock, side),
            recovered.observe(&mut end, side)
        );
    }
    let owner = host.observe(&mut clock, Commonwealth).unwrap();
    println!("Public H.3.a {:?}", owner.map);
    for parent in [Rnf, Rha] {
        let stock = ammo::first_stop(&owner, parent).unwrap();
        println!("Private Commonwealth first H.1 only. {parent:?} at {}, ammo per TOE {:?}, L4 and L5 {:?}.", stock.hex, stock.personal, stock.lights);
    }
    let v = owner.commonwealth.unwrap();
    println!("Private Commonwealth GT1/1. RNF {:?}, RHA {:?}, {} FP and {} water left. H.2 {:?}. Next {:?}. Replay matched.",
        v.hex(Rnf),v.hex(Rha),v.fuel.unwrap().points,v.water.points,owner.trucks.unwrap(),owner.clock.required);
    let axis = host.observe(&mut clock, Axis).unwrap();
    let issue = axis.division_supply.unwrap();
    println!("Private Axis at H.1. {} rounds retained by attached battalions, {} with VI, {:?} on Lights.",
        issue.retained(), issue.personal[cna_engine::libyan_supply::VI], issue.cargo.ammo);
    use policy::TankFocus::*;
    for goal in [
        Assigned("Aresca"),
        Attached("Aresca Regt"),
        At("C3919"),
        Unplaced,
    ] {
        let rows = policy::tanks(&axis, goal).unwrap();
        println!(
            "Private Axis {:?} {goal:?} command rows {:?}",
            axis.tanks.unwrap().reading,
            rows.iter().map(|r| r.abbreviation).collect::<Vec<_>>()
        );
    }
    use policy::Focus::*;
    for focus in [Independent, InfantryBattalions, Guns, Armor] {
        let records = policy::inspect(&axis, focus);
        println!(
            "Private Axis C3920 {focus:?} inventory. {:?}",
            records.iter().map(|r| r.name).collect::<Vec<_>>()
        );
    }
    println!(
        "Private Axis separate foot candidate only {:?}",
        policy::foot_candidate(&axis).and_then(|r| r.front())
    );

    // Continue the recovered run through the authenticated H.3.c choice.
    let mut combat = recovered
        .into_reply(end, handoff::Eligibility::CLEAR)
        .unwrap();
    for work in [Work::Position, Work::BarragePlot] {
        let revision = combat.clock().revision;
        for side in [Commonwealth, Axis] {
            combat.seal(side, revision, work, true).unwrap();
        }
    }
    combat.resolve(combat.clock().revision, true).unwrap();
    let reply = policy::respond(
        combat.seat(Axis).unwrap(),
        policy::ReplyGoal { reserve_cp: 9 },
    )
    .unwrap();
    let foot = combat.view(Axis).axis.unwrap().foot.unwrap();
    println!(
        "Private Axis VI/3L {:?}, defense {:?}, {} basic CP left.",
        reply.decision,
        foot.defense(),
        foot.allowance.remaining_half_cp() / 2
    );
    let recorded = combat.save();
    let replayed = combat.restore(&recorded).unwrap();
    for side in [Commonwealth, Axis] {
        assert_eq!(combat.view(side), replayed.view(side));
    }
    println!(
        "Public H.3.d {:?}. Replay matched.",
        replayed.view(Commonwealth).counters
    );

    use cna_engine::opening_move::reply::continuation;
    let mut host = replayed
        .follow_up(
            &recorded,
            continuation::Facts {
                quiet_and_unchanged: true,
                clear_route: true,
            },
        )
        .unwrap();
    for work in [Work::ForceAssignment, Work::AntiArmorFire] {
        for side in [Axis, Commonwealth] {
            host.certify((host.clock().revision, Input::Seal(side, work)), true)
                .unwrap();
        }
    }
    for work in [
        Work::AntiArmorLosses,
        Work::CloseAssault,
        Work::ReserveRelease,
    ] {
        host.certify((host.clock().revision, Input::Complete(work)), true)
            .unwrap();
    }
    let goal = policy::RepeatGoal {
        only: None,
        keep_fp: 0,
    };
    // cargo run --locked --offline --example opening_move -- --frontier
    // --frontier-paid stops at the conditional border arrival.
    // --frontier-reaction funds IX(L) and continues that entry through H.1 handback.
    // Never resume the C3720 loop after a probe.
    if respond || matches!(mode.as_deref(), Some("--frontier" | "--frontier-paid")) {
        use continuation::frontier::{
            arrival::{Clearance, Outcome},
            Dump, Facts, Projection,
        };
        let certified = respond || mode.as_deref() == Some("--frontier-paid");
        let order = policy::follow(host.seat(Commonwealth).unwrap(), goal).unwrap();
        assert_eq!(order.action, continuation::Action::Repeat);
        let saved = host.save();
        let mut approach = host
            .into_frontier(
                &saved,
                Facts {
                    // Assumption for every present C3920 front, never a
                    // ruling on the uncertain blue bars or reverse side.
                    projection: if certified {
                        Projection::BorderAndMayEnter
                    } else {
                        Projection::Unknown
                    },
                    dump: Dump::Absent,
                    unchanged: true,
                    division_cohesion: Some(0),
                },
            )
            .unwrap();
        let order = frontier::act(
            approach.seat(Commonwealth).unwrap(),
            frontier::Goal {
                keep_fp: 3,
                require_ammo: true,
            },
        )
        .unwrap()
        .unwrap();
        let attempt = approach.save();
        approach.restore(&attempt).unwrap();
        if !certified {
            println!("Private Commonwealth C3820 attempt {order:?}. Replay matched. No movement.");
            return;
        }
        // Bounded host evidence (opening-repeat.md, frontier-ammo.md).
        // Clear empty C3820, no competing traffic, intact independent
        // duties, same-hex first-line draw per segment, no other effects
        // or adjacent responders outside the recorded C3920 stack.
        let clearance = Clearance {
            order,
            occupancy: true,
            traffic: true,
            eligible: true,
            first_line_access: true,
            complete: true,
        };
        assert_eq!(
            approach.settle(&attempt, clearance),
            Ok(Outcome::ReactionPending)
        );
        approach.restore(&approach.save()).unwrap();
        assert_eq!(approach.reaction().unwrap().responding, Axis);
        let axis = approach.view(Axis);
        let cw = approach.view(Commonwealth);
        assert_eq!(axis.board.counters, cw.board.counters);
        println!(
            "Conditional border and entry reading. Public H.1 {:?}. Replay matched.",
            axis.board.counters
        );
        println!(
            "Private Commonwealth {:?} at C3820, {} FP left, §10.16 {:?}.",
            order.parent,
            cw.board.commonwealth.unwrap().fuel.unwrap().points,
            cw.answers
        );
        if respond {
            use continuation::frontier::arrival::response::{
                Crossing, Declaration, Detachment, Foot,
            };
            use response::Goal;
            // Conditional §8.56 exception, §19.44 both pay. No other
            // eligible responders or prior control, clear C3919 track.
            let mut window = approach
                .into_response(handoff::response_host::Findings {
                    assault: Crossing::BorderOnly,
                    detachment: Detachment::BothPay,
                    foot: Foot::Barred,
                    no_others: true,
                    clear: true,
                })
                .unwrap();
            window
                .act(Commonwealth, Goal::Announce(Declaration::AgainstVi))
                .unwrap();
            window.review().unwrap();
            window.restore(&window.save()).unwrap();
            window.act(Axis, Goal::Withdraw { reserve_cp: 23 }).unwrap();
            window.settle().unwrap();
            window.restore(&window.save()).unwrap();
            let axis = window.view(Axis);
            let cw = window.view(Commonwealth);
            let accounts = axis.accounts.unwrap();
            let handback = window.handoff().unwrap();
            assert!(handback.vi_pinned && !handback.control.ix_attached);
            assert_eq!(axis.live.board.counters, cw.live.board.counters);
            println!(
                "Public {:?}, {:?}. H.1 resumed. Replay matched.",
                cw.announcement, cw.live.board.counters
            );
            println!("Private Axis under both-pay. IX(L) {} CP, {} BP, {} FP spent. Division {} CP. Water left {:?}.",
                accounts.ix.spent_half_cp()/2, accounts.stage.half_bp()/2, accounts.fuel_spent,
                accounts.division.spent_half_cp()/2, axis.live.italian.unwrap().cargo.water);
        }
        return;
    }
    while let Some(seat) = host.seat(Commonwealth) {
        let order = policy::follow(seat, goal).unwrap();
        println!("Private Commonwealth {:?}", order.action);
        host = host.restore(&host.save()).unwrap();
        for parent in [Rnf, Rha] {
            let current = host.current_ammo(Commonwealth, parent).unwrap();
            println!("Private Commonwealth {parent:?} current {current:?}");
        }
    }
    if let fc::Required::Host(work @ Work::Movement { .. }) = host.clock().required {
        host.certify((host.clock().revision, Input::Complete(work)), true)
            .unwrap();
    }
    let resumed = host.restore(&host.save()).unwrap();
    for side in [Axis, Commonwealth] {
        assert_eq!(host.view(side), resumed.view(side));
    }
    assert_eq!(resumed.division_supply(Axis), Some(issue));
    println!(
        "Public {:?}. Next {:?}. Replay matched.",
        resumed.view(Commonwealth).counters,
        resumed.clock().required
    );

    let mut exchange = resumed.handover(&resumed.save(), true, false).unwrap();
    let findings = handover::Findings {
        outside_complete: true,
        retreat_permitted: true,
        movement_permitted: true,
        patrol: continuation::handover::Patrol::NoCombatAnywhere,
    };
    let goal = handover::Goal {
        objective: "C3818",
        reserve_cp: 8,
    };
    while exchange.audit().finish().is_none() {
        handover::step(&mut exchange, findings, goal).unwrap();
    }
    let end = exchange.restore(&exchange.save()).unwrap();
    assert_eq!(end.division_supply(Axis), Some(issue));
    for parent in [Rnf, Rha] {
        assert_eq!(
            end.current_ammo(Commonwealth, parent),
            resumed.current_ammo(Commonwealth, parent)
        );
    }
    println!(
        "Public GT1 Stage 1 Italian H.2 {:?}. Replay matched.",
        end.view(Commonwealth).counters
    );
    let vi = end.view(Axis).axis.unwrap().foot;
    println!(
        "Private Axis VI spent {} CP and has {} ammo remaining.",
        vi.allowance.spent_half_cp() / 2,
        vi.ammo
    );

    use continuation::handover::stage::Certification;
    let mut close = end.open_stage(&end.save()).unwrap();
    let aim = stage::Goal {
        objective: goal.objective,
        minimum_cohesion: 0,
    };
    while close.clock().required != fc::Required::Host(Work::Weather) {
        stage::step(&mut close, true, aim).unwrap();
    }
    let mut close = close.restore(&close.save()).unwrap();
    println!(
        "Public GT1 Stage 2 first {:?}, weather pending.",
        close.clock().first.unwrap()
    );
    // Host inputs after VI.A. September 063 and the agreed printed order.
    for cert in [
        Certification::Weather {
            reading: cna_engine::weather::Reading::Clarification063,
            dice: [1, 1],
        },
        Certification::Arrange(fc::Segment::PRINTED),
    ] {
        close.certify(close.clock().revision, cert, true).unwrap();
    }
    let replay = close.restore(&close.save()).unwrap();
    for side in [Axis, Commonwealth] {
        assert_eq!(close.view(side), replay.view(side));
    }
    assert_eq!(replay.clock().required, fc::Required::Joint(Work::Water));
    let axis = replay.view(Axis);
    let vi = axis.axis.unwrap();
    let cw = replay.view(Commonwealth).commonwealth.unwrap();
    println!(
        "Public GT1 Stage 2 {:?}, {:?} pending. Replay matched.",
        axis.weather.unwrap(),
        axis.clock.required
    );
    println!(
        "Private Axis VI/3L cohesion {}, {} basic CP, {} water due. No issue yet.",
        vi.allowance.cohesion(),
        vi.allowance.basic_cp(),
        vi.water_due.unwrap()
    );
    println!("Private Commonwealth RNF/RHA at {:?}, {} FP, {} water aboard {:?}, active demand {:?}. No issue yet.",
        [Rnf, Rha].map(|p| cw.current.hex(p).unwrap()), cw.current.fuel.unwrap().points,
        cw.current.water.points, cw.current.water.parent, cw.active_water_due.unwrap());

    use cna_engine::libyan_supply::Access;
    use continuation::handover::stage::water::{Aresca, Facts as LocalFacts, Local};
    // Host-only closed control. No additional sources, CP uses, changes of
    // assignment or outside losses. Aresca has certified empty water loads.
    let mut distribution = replay
        .into_water(LocalFacts {
            complete: true,
            axis_access: Access::SameHex,
            commonwealth_access: Access::SameHex,
            rnf_active: true,
            rha_active: true,
            division: libyan::STATIONARY.users,
            aresca: Aresca {
                reading: opening.reading,
                water: Local::CertifiedEmpty,
                battalion: 0,
                hq: false,
                medium: 0,
                heavy: 0,
            },
        })
        .unwrap();
    water::act(distribution.seat(Commonwealth).unwrap(), &water::ESCORT).unwrap();
    distribution.restore(&distribution.save()).unwrap();
    water::act(distribution.seat(Axis).unwrap(), &water::infantry()).unwrap();
    for work in [Work::Reorganization, Work::Attrition] {
        for side in [Axis, Commonwealth] {
            let revision = distribution.view(side).clock.revision;
            distribution.certify(revision, side, work, true).unwrap();
        }
    }
    distribution.restore(&distribution.save()).unwrap();
    println!("Host trace after GT1 Stage 2 Attrition. Replay matched. Vehicle reservations remain aboard. No CP authorized.");
    for side in [Commonwealth, Axis] {
        let owner = distribution.view(side);
        for claim in &owner.book.claims {
            let effect = water::outcome(&owner, claim.recipient).unwrap();
            println!(
                "Private {side:?} {:?} at {} {effect:?}",
                claim.recipient, claim.hex
            );
        }
        for load in &owner.book.loads {
            println!(
                "Private {side:?} {:?} at {} has {} aboard, {} free.",
                load.carrier,
                load.hex,
                load.aboard,
                load.free()
            );
        }
        if let Some(vi) = owner.book.vi {
            println!("Private Axis VI/3L {vi:?}");
        }
    }
}
