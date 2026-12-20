//! GT1/1 only. See engine/fixtures/split-opening.md. The stationary parent
//! finishes H.1 for §8.23. Assume same-hex first-line access across parents
//! and one §49.13 bill per segment. The authenticated Opening retains the
//! original deployment, grant sequence and duties before any §48 input.
use super::{
    ammo, facts,
    fc::{Required, Work},
    handoff::{Combat, Eligibility, Exchange},
    handover, libyan, points, policy, Axis, Commonwealth, Continuity, DutyGoal, Facts, Opening,
    Parent, Reading,
};
use cna_engine::opening_move::reply::continuation::handover::Patrol;
#[cfg(not(test))]
use cna_engine::{full_clock::Input, opening_move::reply::continuation};
use Parent::{Rha, Rnf};

pub fn prepare(carrier: Parent) -> Opening {
    let spare = if carrier == Rnf {
        points(5, 2)
    } else {
        points(0, 0)
    };
    Opening::prepare(
        points(spare.light, spare.medium + 3),
        DutyGoal::Lift { keep_empty: spare },
        policy::DeploymentGoal {
            minimum_third_toe: 10,
            seek_foot: true,
        },
        Reading::RetainXxi,
        Continuity::UNCHANGED,
    )
    .unwrap()
}

pub fn loads(carrier: Parent, fuel: u32) -> Facts {
    // M1–2 stores and M3–5 lift as in the actual opening. Provision both
    // parents at C.1, even if the second parent never moves.
    let mut f = match carrier {
        Rnf => facts(Rnf, 11, 6),
        Rha => facts(Rha, 4, 13),
    };
    f.loads.fuel.as_mut().unwrap().points = fuel;
    f
}

pub fn start<'a>(opening: &'a Opening, f: &'a Facts, first: Parent, reserve_cp: u16) -> Combat<'a> {
    let mut run = opening
        .open_funded(
            f,
            libyan::STATIONARY,
            libyan::Goal::ThirdRegiment,
            ammo::Goal::AntiArmor,
            Commonwealth,
        )
        .unwrap();
    let mut clock = run.initial_clock();
    policy::act(
        run.seat(&mut clock, Commonwealth).unwrap(),
        policy::Goal {
            try_both: false,
            priority: first,
            allow_bypass: false,
            keep_fp: 0,
        },
    )
    .unwrap()
    .expect("funded track departure");
    let (mut run, mut clock) = run.restore(&run.save(&clock).unwrap(), &clock).unwrap();
    let revision = clock.view().revision;
    for side in [Axis, Commonwealth] {
        run.confirm_breakdown(&mut clock, side, revision, true)
            .unwrap();
    }
    let mut combat = run.into_reply(clock, Eligibility::CLEAR).unwrap();
    for work in [Work::Position, Work::BarragePlot] {
        for side in [Commonwealth, Axis] {
            combat
                .seal(side, combat.clock().revision, work, true)
                .unwrap();
        }
    }
    combat.resolve(combat.clock().revision, true).unwrap();
    policy::respond(combat.seat(Axis).unwrap(), policy::ReplyGoal { reserve_cp }).unwrap();
    combat.restore(&combat.save()).unwrap()
}

/// Prior outside work including Air is certified, with no other local
/// effects. VI holds if offered a second retreat. End before Italian G acts.
pub fn exchange(host: &mut Exchange<'_, '_>) {
    let findings = handover::Findings {
        outside_complete: true,
        retreat_permitted: true,
        movement_permitted: false,
        patrol: Patrol::NoCombatAnywhere,
    };
    let hold = handover::Goal {
        objective: "C3920",
        reserve_cp: 10,
    };
    while host.clock().required != Required::Host(Work::ReserveDesignation) {
        handover::step(host, findings, hold).unwrap();
    }
    assert_eq!(host.clock().phasing, Some(Axis));
    *host = host.restore(&host.save()).unwrap();
}

/// cargo run --example opening_move -- --split
#[cfg(not(test))]
pub fn diagnostic() {
    use policy::{RepeatGoal, Target};
    for carrier in [Rnf, Rha] {
        let opening = prepare(carrier);
        for (first, reserve_cp) in [(Rnf, 9), (Rha, 10)] {
            for fuel in [20, 35] {
                let f = loads(carrier, fuel);
                let combat = start(&opening, &f, first, reserve_cp);
                let saved = combat.save();
                let mut host = combat
                    .follow_up(
                        &saved,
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
                let target = if carrier != first && fuel == 20 {
                    Target::Join
                } else {
                    Target::Clear
                };
                let goal = RepeatGoal {
                    only: None,
                    keep_fp: 0,
                };
                let mut actions = vec![];
                while let Some(seat) = host.seat(Commonwealth) {
                    actions.push(policy::follow_to(seat, goal, target).unwrap().action);
                    host = host.restore(&host.save()).unwrap();
                }
                if let Required::Host(work @ Work::Movement { .. }) = host.clock().required {
                    host.certify((host.clock().revision, Input::Complete(work)), true)
                        .unwrap();
                }
                let mut end = host.handover(&host.save(), true, false).unwrap();
                exchange(&mut end);
                let cw = end.view(Commonwealth);
                let own = cw.commonwealth.unwrap();
                let vi = end.view(Axis).axis.unwrap().foot.front;
                let stop = &cw.counters.iter().find(|c| c.front == vi).unwrap().hex;
                println!("Private Commonwealth {carrier:?} carries {fuel} FP, {first:?} first, {actions:?}. RNF {} RHA {}. {} FP, {} water. VI/3L at {stop}. Italian G replay matched.",
                    own.hex(Rnf).unwrap(), own.hex(Rha).unwrap(), own.fuel.unwrap().points, own.water.points);
            }
        }
    }
}
