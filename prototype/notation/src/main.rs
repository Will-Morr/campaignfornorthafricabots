use cna_engine::land_cycle::Setup;
use cna_engine::Side;
use cna_notation::{audit, expand, play, policy::Bots, replay};

const USAGE: &str = "usage: cna-notation record quiet|hold|withdraw
       cna-notation check FILE      replay and compare every result
       cna-notation expand FILE     play out the two plans
       cna-notation seat A|C FILE   what one side is allowed to see
       cna-notation audit FILE      is each proposed order legal? (host only)
       cna-notation audit A|C FILE  the same for one side's ? lines, from its own view
audit exits with 2 unless every order is legal";

fn run(args: &[&str]) -> Result<(String, i32), String> {
    let load = |path: &str| std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"));
    let audited = |found: Vec<audit::Finding>| {
        let clean = found.iter().all(|f| f.verdict == audit::Verdict::Legal);
        (audit::report(&found), if clean { 0 } else { 2 })
    };
    let text = match args {
        ["audit", file] => return Ok(audited(audit::host(&load(file)?)?)),
        ["audit", seat @ ("A" | "C"), file] => {
            let side = if *seat == "A" {
                Side::Axis
            } else {
                Side::Commonwealth
            };
            return Ok(audited(audit::seat(&load(file)?, side)?));
        }
        ["record", name] => {
            let bots = match *name {
                "quiet" => Bots::quiet(),
                "hold" => Bots::opposed("B1221"),
                "withdraw" => Bots::opposed("B1220"),
                _ => return Err(USAGE.into()),
            };
            play(&Setup::practice(), bots)?.host
        }
        ["check", file] => replay(&load(file)?).map(|_| "Replay matched.\n".into())?,
        ["expand", file] => expand(&load(file)?)?.host,
        ["seat", seat @ ("A" | "C"), file] => {
            let [axis, commonwealth] = replay(&load(file)?)?.seats;
            if *seat == "A" {
                axis
            } else {
                commonwealth
            }
        }
        _ => return Err(USAGE.into()),
    };
    Ok((text, 0))
}

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok((text, code)) => {
            print!("{text}");
            std::process::exit(code);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
