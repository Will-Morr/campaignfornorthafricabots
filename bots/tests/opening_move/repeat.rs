//! §48 V.H.3.d–4 and one repeat. See engine/fixtures/opening-repeat.md.
#[path = "handover.rs"]
mod handover;
#[path = "libyan.rs"]
mod libyan;
#[path = "split.rs"]
mod split;

use super::*;
use cna_engine::{
    opening_move::{
        reply::continuation::{
            self,
            Action::{Done, Finish, Move, Repeat},
            Command, Order,
        },
        Parent,
    },
    retreat::Decision::{Retreated, Stayed},
};
use demo::{
    handoff::{Combat, Eligibility, FollowUp},
    policy::{RepeatGoal, ReplyGoal},
};

const PAIR: RepeatGoal = RepeatGoal {
    only: None,
    keep_fp: 0,
};
const QUIET: continuation::Facts = continuation::Facts {
    quiet_and_unchanged: true,
    clear_route: true,
};

fn settled(opening: &Opening, carrier: Parent, fuel: u32, stock: Provision) -> Combat<'_> {
    let mut loads = match carrier {
        Rnf => facts(Rnf, 11, 6),
        Rha => facts(Rha, 4, 13),
    };
    loads.loads.fuel.as_mut().unwrap().points = fuel;
    let mut combat =
        reply_host::window_with_load(opening, stock, Eligibility::CLEAR, Axis, BOTH, loads);
    let order = policy::respond(combat.seat(Axis).unwrap(), ReplyGoal { reserve_cp: 9 }).unwrap();
    assert_eq!(
        order.decision,
        if stock == Provision::EMPTY {
            Retreated
        } else {
            Stayed
        }
    );
    combat
}

// Always resume the reconstructed host, including after one private seal,
// the cycle decision, each individual arrival and the owner's Done.
fn resume(host: &mut FollowUp<'_, '_>) {
    let saved = host.save();
    let restored = host.restore(&saved).unwrap();
    assert_eq!(restored.save(), saved);
    assert_eq!(host.audit(), restored.audit());
    for side in [Axis, Commonwealth] {
        assert_eq!(host.view(side), restored.view(side));
        for parent in [Rnf, Rha] {
            let current = host.current_ammo(side, parent);
            assert_eq!(current, restored.current_ammo(side, parent));
            assert_eq!(
                current.is_some(),
                side == Commonwealth && saved.combat.position.ammunition.is_some()
            );
        }
    }
    *host = restored;
    assert!(host.seat(Axis).is_none());
    let cw = host.view(Commonwealth);
    let axis = host.view(Axis);
    assert!(cw.axis.is_none() && axis.commonwealth.is_none());
    assert_eq!(cw.counters, axis.counters);
    let own = cw.commonwealth.unwrap();
    for parent in [Rnf, Rha] {
        let front = own.unit(parent).front;
        let counter = axis.counters.iter().find(|c| c.front == front).unwrap();
        assert_eq!(Some(counter.hex.as_str()), own.hex(parent));
    }
    let effect = saved.combat.effect.unwrap();
    let italian = axis.axis.unwrap();
    assert_eq!(italian.foot, effect.after);
    assert_eq!(italian.decision, Some(effect.order.decision));
    assert_eq!(host.audit().reply().effect(), Some(effect));
    assert_eq!(
        FullClock::replay(saved.combat.position.prefix.rules, host.audit().history()).unwrap(),
        saved.terminal
    );
}

fn certify(host: &mut FollowUp<'_, '_>, input: Input) {
    let step = (host.clock().revision, input);
    let before = host.save();
    assert_eq!(host.certify(step, false), Err(Error::Unconfirmed));
    assert_eq!(host.save(), before);
    host.certify(step, true).unwrap();
    resume(host);
}

fn choose_cycle(host: &mut FollowUp<'_, '_>) {
    let restriction = host.audit().reply().effect().unwrap().restriction;
    let initial = host.view(Commonwealth).commonwealth.unwrap().clone();
    for work in [Work::ForceAssignment, Work::AntiArmorFire] {
        let before = host.clock();
        assert!(host.seat(Commonwealth).is_none());
        certify(host, Input::Seal(Commonwealth, work));
        assert_eq!(host.clock(), before);
        let mut changed = host.save();
        *changed.commands.last_mut().unwrap() =
            Command::Certified((before.revision, Input::Seal(Axis, work)));
        assert!(host.restore(&changed).is_none());
        certify(host, Input::Seal(Axis, work));
    }
    certify(host, Input::Complete(Work::AntiArmorLosses));
    assert_eq!(host.view(Axis).axis.unwrap().restriction, restriction);
    certify(host, Input::Complete(Work::CloseAssault));
    assert_eq!(host.view(Axis).axis.unwrap().restriction, None);
    certify(host, Input::Complete(Work::ReserveRelease));
    assert_eq!(host.view(Commonwealth).commonwealth, Some(&initial));
    assert_eq!(host.clock().required, Required::ChooseCycle(Commonwealth));
}

fn act(host: &mut FollowUp<'_, '_>, goal: RepeatGoal) -> Order {
    let revision = host.clock().revision;
    let occupancy_revision = host
        .view(Commonwealth)
        .commonwealth
        .unwrap()
        .occupancy
        .revision;
    let order = policy::follow(host.seat(Commonwealth).unwrap(), goal).unwrap();
    assert_eq!(
        (order.revision, order.occupancy_revision),
        (revision, occupancy_revision)
    );
    assert_eq!(
        host.audit().commands().last(),
        Some(&Command::Ordered(Commonwealth, order))
    );
    resume(host);
    order
}

#[test]
fn fuel_assignment_and_goals_drive_the_cycle_and_each_departure() {
    let all = deploy(SPLIT);
    let split = Opening::prepare(
        points(0, 3),
        DutyGoal::Lift {
            keep_empty: points(0, 0),
        },
        SPLIT,
        Reading::RetainXxi,
        Continuity::UNCHANGED,
    )
    .unwrap();
    let reserve = |keep_fp| RepeatGoal { keep_fp, ..PAIR };
    let only = |parent| RepeatGoal {
        only: Some(parent),
        ..PAIR
    };
    for (carrier, fuel, goal, arrivals, left) in [
        (Rnf, 17, PAIR, vec![], 0),
        (Rnf, 20, PAIR, vec![], 3),
        (Rha, 20, PAIR, vec![Rnf], 0),
        (Rha, 20, reserve(1), vec![], 3),
        (Rnf, 34, PAIR, vec![Rha], 9),
        (Rha, 34, PAIR, vec![Rnf], 12),
        (Rnf, 35, reserve(1), vec![Rha], 10),
        (Rha, 35, only(Rha), vec![Rha], 3),
        (Rnf, 35, only(Rnf), vec![Rnf], 6),
        (Rnf, 35, PAIR, vec![Rha, Rnf], 0),
        (Rha, 35, PAIR, vec![Rnf, Rha], 0),
    ] {
        let opening = if carrier == Rnf { &all } else { &split };
        for stock in [Provision::EMPTY, Provision::DivisionFirstLine] {
            let combat = settled(opening, carrier, fuel, stock);
            let saved = combat.save();
            let effect = saved.effect.unwrap();
            assert_eq!(effect.restriction.is_some(), stock == Provision::EMPTY);
            assert_eq!(
                effect.half_cp,
                if stock == Provision::EMPTY { 2 } else { 0 }
            );
            let mut host = combat.follow_up(&saved, QUIET).unwrap();
            let first = host.audit().finishes().to_vec();
            assert_eq!(first.len(), 2);
            for witness in &first {
                assert_eq!(witness.step, saved.position.journal.movement.step);
                assert_eq!(witness.hex, "C3821");
                assert_eq!(witness.enemies, ["C3920", "C4020"]);
                assert_eq!(witness.separate_vi.as_ref().unwrap().hex, "C3920");
            }
            choose_cycle(&mut host);
            let before = host.view(Commonwealth).commonwealth.unwrap().clone();
            let choice = act(&mut host, goal).action;
            if arrivals.is_empty() {
                assert_eq!(choice, Finish);
                assert_eq!(host.clock().required, Required::Host(Work::TruckConvoy));
                assert_eq!(host.audit().finishes(), first);
            } else {
                assert_eq!(choice, Repeat);
                assert_eq!(host.clock().cycle, Some(2));
                let movement = Work::Movement { reacting: Axis };
                assert_eq!(host.clock().required, Required::Host(movement));
                for &parent in &arrivals {
                    assert_eq!(act(&mut host, goal).action, Move(parent));
                    let stop = host.audit().stops().last().unwrap();
                    assert_eq!(stop.parent, parent);
                    assert_eq!(stop.fuel, before.unit(parent).spent_fp);
                    assert_eq!(host.view(Commonwealth).commonwealth, Some(&stop.after));
                    assert!(stop.trucks.iter().all(|t| t.reason == NoDraw::BelowTable));
                }
                assert_eq!(host.audit().finishes(), first);
                assert_eq!(act(&mut host, goal).action, Done);
                assert!(host.seat(Commonwealth).is_none());
                certify(&mut host, Input::Complete(movement));
                assert_eq!(host.clock().required, Required::Joint(Work::Breakdown));
                let witnesses = host.audit().finishes();
                assert_eq!(witnesses.len(), 4);
                assert_eq!(witnesses[..2], first);
                for witness in &witnesses[2..] {
                    assert_eq!(witness.step, *host.audit().history().last().unwrap());
                    // C3720 reaches C3919 via C3819. A stationary unit
                    // at C3821 loses that witness after VI retreats.
                    let vi = if stock == Provision::DivisionFirstLine {
                        Some("C3920")
                    } else if arrivals.contains(&witness.parent) {
                        Some("C3919")
                    } else {
                        None
                    };
                    assert_eq!(witness.separate_vi.as_ref().map(|c| c.hex.as_str()), vi);
                    assert_eq!(
                        witness.hex,
                        if arrivals.contains(&witness.parent) {
                            "C3720"
                        } else {
                            "C3821"
                        }
                    );
                }
            }
            assert!(host.seat(Commonwealth).is_none());
            assert_eq!(host.save().combat, saved);
            assert_eq!(host.audit().reply().audit(), combat.audit());
            assert_eq!(host.view(Axis).axis.unwrap().restriction, None);
            assert_eq!(host.audit().stops().len(), arrivals.len());
            check_balances(&host, &before, &arrivals, left);
        }
    }
}

fn check_balances(
    host: &FollowUp<'_, '_>,
    before: &cna_engine::opening_move::View,
    arrivals: &[Parent],
    left: u32,
) {
    let view = host.view(Commonwealth);
    let own = view.commonwealth.unwrap();
    assert_eq!(own.water, before.water);
    assert_eq!(own.water.points, 2);
    assert_eq!(own.fuel.unwrap().points, left);
    assert_eq!(
        own.occupancy.revision,
        before.occupancy.revision + arrivals.len() as u64
    );
    for parent in [Rnf, Rha] {
        let unit = own.unit(parent);
        if !arrivals.contains(&parent) {
            assert_eq!(unit, before.unit(parent));
            assert_eq!(own.hex(parent), Some("C3821"));
            continue;
        }
        assert_eq!(own.hex(parent), Some("C3720"));
        assert_eq!(unit.spent_fp, 2 * before.unit(parent).spent_fp);
        assert_eq!(unit.allowance.spent_half_cp(), 8);
        assert_eq!(unit.water_issued, before.unit(parent).water_issued);
        for (group, half_bp) in [(unit.lights, 22), (unit.mediums, 16)] {
            if let Some(group) = group {
                assert_eq!(group.stage.half_bp(), half_bp);
                assert_eq!(group.allowance.spent_half_cp(), 8);
            }
        }
    }
}

#[test]
fn a_partial_repeat_authenticates_orders_even_when_the_clock_does_not_change() {
    let opening = deploy(SPLIT);
    let combat = settled(&opening, Rnf, 35, Provision::EMPTY);
    let original = combat.save();
    let substitute = reply_host::equivalent_grants(&original);
    assert!(matches!(
        combat.follow_up(&substitute, QUIET),
        Err(Error::ReplayMismatch)
    ));
    let mut host = combat.follow_up(&original, QUIET).unwrap();
    choose_cycle(&mut host);
    let cycle = act(&mut host, PAIR);
    let empty = host.save();
    let departure = act(&mut host, PAIR);
    let partial = host.save();
    let mut changed = partial.clone();
    changed.combat = substitute;
    assert!(host.restore(&changed).is_none());
    assert_eq!(partial.terminal, empty.terminal);
    assert!(host.restore(&empty).is_none());
    let movement = Input::Complete(Work::Movement { reacting: Axis });
    assert_eq!(
        host.certify((departure.revision, movement), true),
        Err(Error::WrongWindow)
    );
    let mut seat = host.seat(Commonwealth).unwrap();
    assert!(seat.can_move(Rnf));
    let occupancy_revision = seat.view().commonwealth.unwrap().occupancy.revision;
    for (revision, occupancy_revision) in [
        (cycle.revision, occupancy_revision),
        (departure.revision, departure.occupancy_revision),
    ] {
        assert_eq!(
            seat.submit(Order {
                revision,
                occupancy_revision,
                action: Move(Rnf)
            }),
            Err(Reject)
        );
    }
    assert_eq!(host.save(), partial);
    for change in 0..6 {
        let mut other = partial.clone();
        match change {
            0 => other.facts.clear_route = false,
            1 => other
                .combat
                .facts
                .supply
                .as_mut()
                .unwrap()
                .receipts
                .reverse(),
            2 => other.commands.swap(0, 1),
            3 => *other.commands.last_mut().unwrap() = Command::Ordered(Axis, departure),
            4 => {
                *other.commands.last_mut().unwrap() = Command::Ordered(
                    Commonwealth,
                    Order {
                        action: Move(Rnf),
                        ..departure
                    },
                )
            }
            _ => other.combat.position.prefix.duties.clear(),
        }
        assert!(host.restore(&other).is_none(), "change {change}");
    }
    assert_eq!(act(&mut host, PAIR).action, Move(Rnf));
    assert_eq!(host.save().terminal, partial.terminal);
    assert!(host.restore(&partial).is_none());
    let both = host.save();
    assert_eq!(act(&mut host, PAIR).action, Done);
    assert!(host.restore(&both).is_none());
    certify(&mut host, movement);
    assert_eq!(host.audit().stops().len(), 2);
}

#[test]
fn same_paid_repeat_cannot_replace_the_first_supply_orders() {
    use demo::ammo::Goal::{AntiArmor, Retain};
    let opening = deploy(SPLIT);
    let mut loads = facts(Rnf, 11, 6);
    loads.loads.fuel.as_mut().unwrap().points = 35;
    for (first, provision, decision) in [
        (Axis, Provision::DivisionFirstLine, Stayed),
        (Commonwealth, Provision::EMPTY, Retreated),
    ] {
        let play = |goal| {
            let run = opening
                .open_with_ammo(&loads, provision, goal, first)
                .unwrap();
            let mut combat =
                reply_host::window_from_run(run, Eligibility::CLEAR, first.other(), BOTH);
            let order =
                policy::respond(combat.seat(Axis).unwrap(), ReplyGoal { reserve_cp: 9 }).unwrap();
            assert_eq!(order.decision, decision);
            combat.restore(&combat.save()).unwrap()
        };
        let combat = play(AntiArmor);
        let other = play(Retain);
        assert_eq!(combat.view(Axis), other.view(Axis));
        let saved = combat.save();
        let substitute = other.save();
        assert_eq!(saved.terminal, substitute.terminal);
        assert_eq!(saved.position.journal, substitute.position.journal);
        assert_eq!(saved.position.prefix, substitute.position.prefix);
        assert_ne!(saved.position.ammunition, substitute.position.ammunition);
        assert!(combat.restore(&substitute).is_none());
        assert!(matches!(
            combat.follow_up(&substitute, QUIET),
            Err(Error::ReplayMismatch)
        ));
        for (goal, choice) in [
            (PAIR, Repeat),
            (
                RepeatGoal {
                    keep_fp: 16,
                    ..PAIR
                },
                Finish,
            ),
        ] {
            let mut host = combat.follow_up(&saved, QUIET).unwrap();
            choose_cycle(&mut host);
            assert_eq!(act(&mut host, goal).action, choice);
            if choice == Repeat {
                assert_eq!(act(&mut host, goal).action, Move(Rha));
                assert_eq!(
                    host.view(Commonwealth).commonwealth.unwrap().hex(Rha),
                    Some("C3720")
                );
                // Only the host's historical record still says C3821.
                let first_stop = &saved.position.ammunition.as_ref().unwrap().first_stop;
                assert_eq!(first_stop.hex(Rha), "C3821");
                assert_eq!(first_stop.personal.unwrap().rha[0], [2, 1]);
            }
            let mut alternate = other.follow_up(&substitute, QUIET).unwrap();
            choose_cycle(&mut alternate);
            assert_eq!(act(&mut alternate, goal).action, choice);
            if choice == Repeat {
                assert_eq!(act(&mut alternate, goal).action, Move(Rha));
            }
            assert_eq!(host.save().terminal, alternate.save().terminal);
            assert_eq!(host.view(Axis), alternate.view(Axis));
            assert_ne!(
                host.current_ammo(Commonwealth, Rha),
                alternate.current_ammo(Commonwealth, Rha)
            );
            assert!(host.restore(&alternate.save()).is_none());
            let mut swapped = host.save();
            assert_eq!(swapped.combat, saved);
            swapped.combat.position.prefix.reading = Reading::AttachXx;
            assert!(host.restore(&swapped).is_none());
            resume(&mut host);
        }
    }
}

// First-stop quantities stay private and fixed in this quiet branch. Physical
// separation matters even for empty Lights and a TOE carrying no ammunition.
#[test]
fn observe_personal_and_truck_ammunition_after_each_authenticated_stop() {
    use demo::ammo::Goal::*;
    let all = deploy(SPLIT);
    let split = Opening::prepare(
        points(0, 3),
        DutyGoal::Lift {
            keep_empty: points(0, 0),
        },
        SPLIT,
        Reading::AttachXx,
        Continuity::UNCHANGED,
    )
    .unwrap();
    let only = |parent| RepeatGoal {
        only: Some(parent),
        ..PAIR
    };
    for (carrier, fuel, goal, arrivals) in [
        (Rnf, 20, PAIR, vec![]),
        (Rha, 20, PAIR, vec![Rnf]),
        (Rnf, 35, PAIR, vec![Rha, Rnf]),
        (Rha, 35, PAIR, vec![Rnf, Rha]),
        (Rnf, 35, only(Rnf), vec![Rnf]),
        (Rha, 35, only(Rha), vec![Rha]),
    ] {
        let (opening, mut loads) = if carrier == Rnf {
            (&all, facts(Rnf, 11, 6))
        } else {
            (&split, facts(Rha, 4, 13))
        };
        loads.loads.fuel.as_mut().unwrap().points = fuel;
        for plan in [Empty, Retain, BothClose, AntiArmor] {
            let run = opening
                .open_with_ammo(&loads, Provision::EMPTY, plan, Commonwealth)
                .unwrap();
            let mut combat = reply_host::window_from_run(run, Eligibility::CLEAR, Axis, BOTH);
            policy::respond(combat.seat(Axis).unwrap(), ReplyGoal { reserve_cp: 9 }).unwrap();
            let saved = combat.save();
            let mut host = combat.follow_up(&saved, QUIET).unwrap();
            let (_, left, issue) = ammo::expected(plan);
            let check = |host: &FollowUp<'_, '_>, moved: &[Parent]| {
                assert_eq!(host.save().combat, saved);
                for parent in [Rnf, Rha] {
                    assert!(host.current_ammo(Axis, parent).is_none());
                    let current = host.current_ammo(Commonwealth, parent).unwrap();
                    assert_eq!(
                        current.hex,
                        if moved.contains(&parent) {
                            "C3720"
                        } else {
                            "C3821"
                        }
                    );
                    assert_eq!(
                        current.lights,
                        left.map(|n| (parent == carrier).then_some(n))
                    );
                    let toes = match parent {
                        Rnf => issue.rnf.as_slice(),
                        Rha => issue.rha.as_slice(),
                    };
                    assert_eq!(
                        current.personal,
                        toes.iter().map(|[a, b]| a + b).collect::<Vec<_>>()
                    );
                    assert_eq!(
                        saved
                            .position
                            .ammunition
                            .as_ref()
                            .unwrap()
                            .first_stop
                            .hex(parent),
                        "C3821"
                    );
                }
            };
            check(&host, &[]);
            choose_cycle(&mut host);
            check(&host, &[]);
            if arrivals.is_empty() {
                assert_eq!(act(&mut host, goal).action, Finish);
                check(&host, &[]);
                continue;
            }
            assert_eq!(act(&mut host, goal).action, Repeat);
            check(&host, &[]);
            for (i, &parent) in arrivals.iter().enumerate() {
                let prior = host.save();
                assert_eq!(act(&mut host, goal).action, Move(parent));
                assert_eq!(host.save().terminal, prior.terminal);
                assert!(host.restore(&prior).is_none());
                check(&host, &arrivals[..=i]);
            }
            assert_eq!(act(&mut host, goal).action, Done);
            check(&host, &arrivals);
            certify(
                &mut host,
                Input::Complete(Work::Movement { reacting: Axis }),
            );
            check(&host, &arrivals);
        }
    }
}
