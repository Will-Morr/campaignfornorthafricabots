use cna_engine::land_cycle::Setup;
use cna_notation::{expand, play, policy::Bots, read, read_order, replay, resubmit};

const QUIET: &str = include_str!("../games/quiet.cna");
const HOLD: &str = include_str!("../games/hold.cna");
const WITHDRAW: &str = include_str!("../games/withdraw.cna");

#[test]
fn saved_games_match_the_policies_and_replay_without_them() {
    for (saved, bots) in [
        (QUIET, Bots::quiet()),
        (HOLD, Bots::opposed("B1221")),
        (WITHDRAW, Bots::opposed("B1220")),
    ] {
        assert_eq!(play(&Setup::practice(), bots).unwrap().host, saved);
        assert_eq!(replay(saved).unwrap().host, saved);
        assert_eq!(read(saved).unwrap().setup, Setup::practice());
    }
}

#[test]
fn two_plans_alone_reproduce_the_whole_game() {
    let (header, _) = WITHDRAW.split_once("\n\n").unwrap();
    assert_eq!(expand(header).unwrap().host, WITHDRAW);
}

#[test]
fn any_changed_order_result_or_ending_fails_replay() {
    for (from, to) in [
        ("cp 11 bp 8", "cp 12 bp 8"),
        ("react Tk B1221-B1220", "react hold"),
        ("wx 21", "wx 22"),
        ("* stopped reaction", "* turn end"),
        ("3.2 A first", "3.1 A first"),
    ] {
        let changed = WITHDRAW.replacen(from, to, 1);
        assert_ne!(changed, WITHDRAW);
        assert!(replay(&changed).is_err(), "{to}");
    }
}

#[test]
fn comments_are_allowed_and_ignored() {
    let noted = HOLD.replace("react hold", "react hold {guard the dump}");
    assert_eq!(replay(&noted).unwrap().host, HOLD);
}

#[test]
fn a_rejected_order_is_recorded_and_replays() {
    let quiet = QUIET.split_once("\n3.1 A Tk").unwrap().0;
    let tried = format!("{quiet}\n3.1 A Tk B1219-B1225\n3.1 A hold\n");
    let text = resubmit(&read(&tried).unwrap()).unwrap().host;
    assert!(text.contains("3.1 A Tk B1219-B1225 = rejected"), "{text}");
    assert_eq!(replay(&text).unwrap().host, text);
}

#[test]
fn seat_records_hold_no_dice_enemy_orders_or_enemy_plans() {
    let [axis, commonwealth] = replay(WITHDRAW).unwrap().seats;
    for (text, foe, secrets) in [
        (&axis, "C", ["rally B1125", "B1224-B1223"]),
        (&commonwealth, "A", ["rally B1220", "B1219-B1220"]),
    ] {
        assert!(!text.contains("dice") && !text.contains("Dice"));
        assert!(!text.contains(&format!("[{foe} \"")));
        for secret in secrets {
            assert!(WITHDRAW.contains(secret) && !text.contains(secret));
        }
        // The only lines about the other side are sightings.
        for line in text.lines().filter(|l| l.starts_with("3.")) {
            let words: Vec<_> = line.split(' ').collect();
            assert!(words[1] != foe || words[2] == "seen", "{line}");
        }
    }
    // The Commonwealth sees the withdrawal only as two counter positions.
    assert!(commonwealth.contains("3.1 A seen B1220 B1221"));
}

#[test]
fn malformed_orders_are_refused_with_a_reason() {
    for bad in ["", "X hold", "A Tk", "A Tk B1219", "A Tk B1219-Z9", "A fly"] {
        assert!(read_order(bad).is_err(), "{bad:?}");
    }
    let bad = HOLD.replace("react hold", "react dance");
    assert!(read(&bad).err().unwrap().starts_with("line 18:"));
}
