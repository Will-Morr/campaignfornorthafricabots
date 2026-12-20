//! GT1/1 split-opening.md. Blind balances include the first §49.3 loss.
//! The physical setup uses M3–5 for lift and M1–2 for stores.
use super::*;
use cna_engine::{
    opening_move::{
        reply::continuation::{
            frontier,
            handover::Clearance,
            Action::{self, Join},
        },
        Cargo, View,
    },
    setup::{first_line::FirstLineLedger, strength::OpeningStrength},
};
use demo::{
    policy::Target::{self, Clear, Join as TrackJoin},
    split::{exchange, loads, prepare, start},
};

fn other(p: Parent) -> Parent {
    match p {
        Rnf => Rha,
        Rha => Rnf,
    }
}

fn deny(host: &mut FollowUp<'_, '_>, action: Action) {
    let saved = host.save();
    let mut seat = host.seat(Commonwealth).unwrap();
    let v = seat.view();
    assert!(v.axis.is_none());
    let order = Order {
        revision: v.clock.revision,
        occupancy_revision: v.commonwealth.unwrap().occupancy.revision,
        action,
    };
    assert_eq!(seat.submit(order), Err(Reject));
    assert_eq!(host.save(), saved);
    resume(host);
}

fn wear(v: &View, p: Parent, cp: u32, medium: u32, light: u32) {
    let u = v.unit(p);
    assert!(u.motorized);
    assert_eq!(u.allowance.spent_half_cp(), 2 * cp);
    assert_eq!(u.allowance.basic_cp(), if p == Rnf { 20 } else { 15 });
    for (trucks, count, bp) in [
        (u.mediums, u.assigned.medium, medium),
        (u.lights, u.assigned.light, light),
    ] {
        assert_eq!(trucks.is_some(), count > 0);
        if let Some(t) = trucks {
            assert_eq!(t.stage.mobile(), u32::from(count));
            assert_eq!(t.stage.half_bp(), 2 * bp);
            assert_eq!(t.allowance.spent_half_cp(), 2 * cp);
        }
    }
}

fn supplies(host: &FollowUp<'_, '_>, carrier: Parent, points_left: u32) {
    let v = host.view(Commonwealth).commonwealth.unwrap();
    assert_eq!(
        v.fuel,
        Some(Cargo {
            parent: carrier,
            points: points_left
        })
    );
    assert_eq!(
        v.water,
        Cargo {
            parent: carrier,
            points: 2
        }
    );
    assert_eq!((v.rnf.toe, v.rha.toe), (3, 6));
    assert_eq!(v.rnf.carrying_rnf, points(0, 3));
    assert_eq!(v.rha.carrying_rnf, points(0, 0));
    let (assigned, issued) = if carrier == Rnf {
        ((points(5, 5), points(0, 0)), (11, 6))
    } else {
        ((points(0, 3), points(5, 2)), (4, 13))
    };
    assert_eq!((v.rnf.assigned, v.rha.assigned), assigned);
    assert_eq!((v.rnf.water_issued, v.rha.water_issued), issued);
    for p in [Rnf, Rha] {
        assert!(host.current_ammo(Axis, p).is_none());
        let stock = host.current_ammo(Commonwealth, p).unwrap();
        assert_eq!(Some(stock.hex), v.hex(p));
        assert_eq!(
            stock.personal,
            if p == Rha {
                vec![3, 0, 0, 0, 0, 0]
            } else {
                vec![0; 3]
            }
        );
        assert_eq!(
            stock.lights,
            [0, 1].map(|amount| (p == carrier).then_some(amount))
        );
    }
}

fn through_exchange(host: &FollowUp<'_, '_>) {
    let mut end = host.handover(&host.save(), true, false).unwrap();
    exchange(&mut end);
    let cw = end.view(Commonwealth);
    let ax = end.view(Axis);
    assert_eq!(cw.clock.required, Required::Host(Work::ReserveDesignation));
    assert_eq!(cw.clock.stage, Some(cna_engine::full_clock::Stage::First));
    assert_eq!(cw.clock.initiative, Some(Axis));
    assert_eq!(cw.counters, ax.counters);
    assert_eq!(cw.counters, host.view(Commonwealth).counters);
    assert!(cw.axis.is_none() && ax.commonwealth.is_none());
    assert_eq!(cw.commonwealth, host.view(Commonwealth).commonwealth);
    assert_eq!(
        Some(ax.axis.unwrap().foot),
        host.view(Axis).axis.unwrap().foot
    );
    for side in [Commonwealth, Axis] {
        assert_eq!(end.division_supply(side), host.division_supply(side));
        for p in [Rnf, Rha] {
            assert_eq!(end.current_ammo(side, p), host.current_ammo(side, p));
        }
    }
    let saved = end.save();
    assert_eq!(saved.prefix, host.save());
    assert!(end.seat(Axis).is_none());
    assert_eq!(
        end.clear(end.clock().revision, Clearance::Designate, true),
        Err(Error::WrongWindow)
    );
    assert!(matches!(end.open_stage(&saved), Err(Error::WrongWindow)));
    assert_eq!(end.save(), saved);
}

fn follow(host: &mut FollowUp<'_, '_>, target: Target, goal: RepeatGoal) -> Action {
    let order = policy::follow_to(host.seat(Commonwealth).unwrap(), goal, target).unwrap();
    assert_eq!(
        host.audit().commands().last(),
        Some(&Command::Ordered(Commonwealth, order))
    );
    resume(host);
    order.action
}

#[test]
fn first_mover_carrier_fuel_and_reply_drive_finish_return_direct_and_join() {
    for (carrier, first, debit, balances, bill, left) in [
        (Rnf, Rnf, 10, [9, 22], 10, [None, Some(12)]),
        (Rnf, Rha, 6, [13, 26], 10, [Some(3), Some(16)]),
        (Rha, Rnf, 3, [16, 29], 13, [Some(3), Some(16)]),
        (Rha, Rha, 13, [6, 19], 13, [None, Some(6)]),
    ] {
        let opening = prepare(carrier);
        for (i, fuel) in [20, 35].into_iter().enumerate() {
            let f = loads(carrier, fuel);
            for (reserve, reply) in [(9, Retreated), (10, Stayed)] {
                let combat = start(&opening, &f, first, reserve);
                let recorded = combat.save();
                let effect = recorded.effect.unwrap();
                assert_eq!(effect.order.decision, reply);
                assert_eq!(effect.half_cp, if reply == Stayed { 0 } else { 2 });
                let movement = &recorded.position.journal.movement;
                assert_eq!(
                    (
                        movement.order.first,
                        movement.order.both,
                        movement.order.approach
                    ),
                    (first, false, Track)
                );
                let mut host = combat.follow_up(&recorded, QUIET).unwrap();
                choose_cycle(&mut host);
                let before = host.view(Commonwealth).commonwealth.unwrap().clone();
                supplies(&host, carrier, balances[i]);
                assert_eq!(before.hex(first), Some("C3821"));
                assert_eq!(before.hex(other(first)), Some("C3721"));
                assert_eq!(before.unit(first).spent_fp, debit);
                assert_eq!(before.unit(other(first)).spent_fp, 0);
                wear(&before, first, 1, 2, 3);
                wear(&before, other(first), 0, 0, 0);
                let witnesses = host.audit().finishes();
                assert_eq!(witnesses.len(), 2);
                for w in witnesses {
                    assert_eq!(w.step, movement.step);
                    assert_eq!(Some(w.hex.as_str()), before.hex(w.parent));
                    assert_eq!(w.separate_vi.as_ref().unwrap().hex, "C3920");
                    assert_eq!(
                        recorded
                            .position
                            .ammunition
                            .as_ref()
                            .unwrap()
                            .first_stop
                            .hex(w.parent),
                        w.hex
                    );
                }
                deny(&mut host, Move(carrier));
                let seat = host.seat(Commonwealth).unwrap();
                assert_eq!(seat.can_move(carrier), left[i].is_some());
                assert_eq!(seat.can_join(carrier), carrier != first);
                assert!(!seat.can_move(other(carrier)) && !seat.can_join(other(carrier)));
                for (target, goal) in [
                    (Clear, PAIR),
                    (TrackJoin, PAIR),
                    (
                        Clear,
                        RepeatGoal {
                            keep_fp: balances[i],
                            ..PAIR
                        },
                    ),
                    (
                        Clear,
                        RepeatGoal {
                            only: Some(other(carrier)),
                            ..PAIR
                        },
                    ),
                ] {
                    let mut run = host.restore(&host.save()).unwrap();
                    let choice = follow(&mut run, target, goal);
                    let accepted = left[i].filter(|&n| {
                        n >= goal.keep_fp
                            && goal.only.is_none()
                            && (target == Clear || carrier != first)
                    });
                    let Some(remaining) = accepted else {
                        assert_eq!(choice, Finish);
                        assert_eq!(
                            run.view(Commonwealth).commonwealth,
                            Some(&View {
                                revision: run.clock().revision,
                                ..before.clone()
                            })
                        );
                        through_exchange(&run);
                        continue;
                    };
                    assert_eq!(choice, Repeat);
                    deny(&mut run, Move(other(carrier)));
                    deny(&mut run, Join(first));
                    let expected = if target == Clear {
                        Move(carrier)
                    } else {
                        Join(carrier)
                    };
                    assert_eq!(follow(&mut run, target, goal), expected);
                    deny(&mut run, expected);
                    supplies(&run, carrier, remaining);
                    let own = run.view(Commonwealth).commonwealth.unwrap();
                    assert_eq!(own.unit(other(carrier)), before.unit(other(carrier)));
                    assert_eq!(own.hex(other(carrier)), before.hex(other(carrier)));
                    assert_eq!(
                        own.unit(carrier).spent_fp,
                        before.unit(carrier).spent_fp + bill
                    );
                    assert_eq!(
                        own.hex(carrier),
                        Some(if target == Clear { "C3720" } else { "C3821" })
                    );
                    if target == TrackJoin {
                        wear(own, carrier, 1, 2, 3);
                    } else if first == carrier {
                        wear(own, carrier, 4, 8, 11);
                    } else {
                        wear(own, carrier, 2, 4, 5);
                    }
                    assert_eq!(run.audit().stops().len(), 1);
                    assert_eq!(run.audit().stops()[0].fuel, bill);
                    assert_eq!(follow(&mut run, target, goal), Done);
                    certify(&mut run, Input::Complete(Work::Movement { reacting: Axis }));
                    let finished = run.audit().finishes();
                    assert_eq!(&finished[..2], host.audit().finishes());
                    assert_eq!(finished.len(), 4);
                    for w in &finished[2..] {
                        assert_eq!(
                            Some(w.hex.as_str()),
                            run.view(Commonwealth).commonwealth.unwrap().hex(w.parent)
                        );
                        assert_eq!(w.separate_vi.is_some(), reply == Stayed || w.hex == "C3720");
                        assert!(w.enemies.iter().any(|h| h == "C3920"));
                    }
                    through_exchange(&run);
                }
            }
        }
    }
}

#[test]
fn identical_axis_views_hide_local_choices_and_a_short_bill_is_atomic() {
    for first in [Rnf, Rha] {
        let scarce = prepare(first);
        let rich = prepare(other(first));
        let short = loads(first, 20);
        let full = loads(other(first), 35);
        let a = start(&scarce, &short, first, 9);
        let b = start(&rich, &full, first, 9);
        let mut one = a.follow_up(&a.save(), QUIET).unwrap();
        let mut two = b.follow_up(&b.save(), QUIET).unwrap();
        for h in [&mut one, &mut two] {
            choose_cycle(h);
        }
        assert_eq!(one.view(Axis), two.view(Axis));
        assert_ne!(one.view(Commonwealth), two.view(Commonwealth));
        assert!(!one.seat(Commonwealth).unwrap().can_join(other(first)));
        assert!(two.seat(Commonwealth).unwrap().can_join(other(first)));

        // Negative probe only. Even after requesting a cycle manually, no
        // remote draw, overdraft, or authority for the frontier branch.
        let saved = one.save();
        let mut seat = one.seat(Commonwealth).unwrap();
        let v = seat.view();
        let order = Order {
            revision: v.clock.revision,
            occupancy_revision: v.commonwealth.unwrap().occupancy.revision,
            action: Repeat,
        };
        seat.submit(order).unwrap();
        assert!(one.restore(&saved).is_none());
        deny(&mut one, Move(first));
        deny(&mut one, Move(other(first)));
        deny(&mut one, Join(other(first)));
        let attempted = one.save();
        assert!(matches!(
            one.into_frontier(
                &attempted,
                frontier::Facts {
                    projection: frontier::Projection::BorderAndMayEnter,
                    dump: frontier::Dump::Absent,
                    unchanged: true,
                    division_cohesion: Some(0),
                }
            ),
            Err(Error::ReplayMismatch)
        ));
    }
}

#[test]
fn reversed_split_and_changed_decisions_cannot_replace_the_authenticated_game() {
    let opening = prepare(Rha);
    let f = loads(Rha, 35);
    let combat = start(&opening, &f, Rnf, 9);
    let original = combat.save();
    let mut reversed = original.clone();
    let prefix = &mut reversed.position.prefix;
    assert_eq!(prefix.grants.len(), 3);
    prefix.grants.swap(0, 1);
    for (revision, (_, order)) in prefix.grants.iter_mut().enumerate() {
        order.revision = revision;
    }
    let setup = Setup::opening().unwrap();
    let strength = |p: &demo::Prefix| {
        let ledger = FirstLineLedger::replay(&setup, &p.grants).unwrap();
        *OpeningStrength::replay(&setup, &ledger, &p.duties)
            .unwrap()
            .completed()
            .unwrap()
    };
    assert_ne!(prefix.grants, original.position.prefix.grants);
    assert_eq!(strength(prefix), strength(&original.position.prefix));

    let changed_reply = start(&opening, &f, Rnf, 10).save();
    let changed_move = start(&opening, &f, Rha, 9).save();
    let alternatives = [reversed, changed_reply, changed_move];
    for bad in &alternatives {
        assert_eq!(original.terminal, bad.terminal);
        assert!(combat.restore(bad).is_none());
        assert!(matches!(
            combat.follow_up(bad, QUIET),
            Err(Error::ReplayMismatch)
        ));
    }
    let mut host = combat.follow_up(&original, QUIET).unwrap();
    choose_cycle(&mut host);
    let mut different = host.restore(&host.save()).unwrap();
    for (run, target, action) in [
        (&mut host, TrackJoin, Join(Rha)),
        (&mut different, Clear, Move(Rha)),
    ] {
        assert_eq!(follow(run, target, PAIR), Repeat);
        assert_eq!(follow(run, target, PAIR), action);
        assert_eq!(follow(run, target, PAIR), Done);
        certify(run, Input::Complete(Work::Movement { reacting: Axis }));
    }
    let saved = host.save();
    assert_eq!(saved.terminal, different.save().terminal);
    let mut end = host.handover(&saved, true, false).unwrap();
    exchange(&mut end);
    let archive = end.save();
    for bad in alternatives
        .into_iter()
        .map(|combat| demo::handoff::Checkpoint {
            combat,
            ..saved.clone()
        })
        .chain([different.save()])
    {
        assert!(host.restore(&bad).is_none());
        assert!(matches!(
            host.handover(&bad, true, false),
            Err(Error::ReplayMismatch)
        ));
        let mut forged = archive.clone();
        forged.prefix = bad;
        assert!(end.restore(&forged).is_none());
        assert_eq!(end.save(), archive);
    }
    assert_eq!(end.restore(&archive).unwrap().save(), archive);
}
