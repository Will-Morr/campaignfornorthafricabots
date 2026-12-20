//! §§64.3–4, 48 VI.C.1–3, 51–53. See fixtures/opening-water.md.
//! Bind one game and authenticate the host and seats externally. Keep the
//! original Stage, the local host certificate and both journals separately.
//! Only View and Seat are for players. No C.6 transfer, new draw or movement.
//!
//! C.1 is first. Use immediate first-line access as explicitly ruled for
//! each owner. Infantry issues are final. Vehicle points are earmarked for
//! declared first CP use (§52.42, including combat), never paid per move.
//! No CP yet. Unused reservations, unplanned CP, mixed groups and mandatory
//! combat require later adjudication before authorizing play beyond C.3.

use super::{Error, FullClock, Input, Parent, Reject, Required, Side, Stage, Work};
use crate::{
    foot_supply, full_clock, libyan_supply as italy, setup::tank_command::Reading, weather,
};
use Side::Commonwealth;
mod accounts;
pub mod movement;
pub use accounts::*;

/// §60.31, §59.45, September 110. Certified unchanged Aresca HQ and
/// retained battalion at C3919, five Mediums and five Heavies. No CP in
/// Stage 1, transfers or other water. Record the weekly battalion issue
/// separately. No deduction for the HQ itself (§52.6).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Local {
    Unknown,
    CertifiedEmpty,
    /// Original dedicated first-line load, before IV loss and pasta.
    ArescaMediumOne {
        setup: u32,
        pasta_paid: bool,
    },
}

/// Numbers of distinct planned CP users, first n in roster order per
/// group as in libyan_supply. Neither a CP charge nor permission to move.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aresca {
    pub reading: Reading,
    pub water: Local,
    pub battalion: u32,
    pub hq: bool,
    pub medium: u32,
    pub heavy: u32,
}

/// Host attests complete local records from setup through VI.C.1. Includes
/// outside water work, no other usable sources, prior claims, movement,
/// optional deployments, damage, or changes of duty. All competitors are
/// included below. No ordering priority or mandatory issue is presumed.
/// Both CW candidates include all assigned trucks and any guns (§8.98).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Facts {
    pub complete: bool,
    pub commonwealth_access: italy::Access,
    pub axis_access: italy::Access,
    pub rnf_active: bool,
    pub rha_active: bool,
    pub division: italy::Users,
    pub aresca: Aresca,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Order {
    pub revision: u64,
    /// Omission deliberately withholds water. One line per source/recipient.
    pub issues: Vec<Issue>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Ordered(Side, Order),
    /// Complete outside work for this owner without local effects, including
    /// all decisions and any Stores attrition. No change of assignments.
    Quiet {
        revision: u64,
        side: Side,
        work: Work,
    },
}

#[derive(Debug, Eq, PartialEq)]
pub struct Distribution<'s> {
    original: Stage<'s>,
    facts: Facts,
    clock: FullClock,
    books: [Book; 2],
    commands: Vec<Command>,
    complete: bool,
}

#[derive(Debug, Eq, PartialEq)]
pub struct View<'a> {
    /// Frozen C.1 entry, including public counters and this owner's
    /// closing and reset books. Use book for current water and strength.
    pub opening: super::View<'a>,
    pub clock: full_clock::View,
    pub book: &'a Book,
    pub complete: bool,
}

pub struct Seat<'a, 's> {
    host: &'a mut Distribution<'s>,
    clock: &'a mut FullClock,
    side: Side,
}

fn index(side: Side) -> usize {
    usize::from(side == Commonwealth)
}

impl<'s> Distribution<'s> {
    pub fn open(
        retained: &Stage<'_>,
        replay: &super::Replay<'_, 's>,
        facts: Facts,
    ) -> Result<Self, Error> {
        let original = replay.recover(retained)?;
        let clock = original.clock;
        let v = clock.view();
        if v.date.turn() != 1
            || v.stage != Some(full_clock::Stage::Second)
            || v.required != Required::Joint(Work::Water)
            || original.blocked
            || original.weather != Some(weather::Weather::Normal)
        {
            return Err(Error::WrongWindow);
        }
        if !facts.complete || !original.original.facts.extras.is_empty() {
            return Err(Error::Unconfirmed);
        }
        let books = [
            Book::axis(&original, facts)?,
            Book::british(&original, facts)?,
        ];
        Ok(Self {
            original,
            facts,
            clock,
            books,
            commands: vec![],
            complete: false,
        })
    }

    pub fn original(&self) -> &Stage<'s> {
        &self.original
    }
    pub fn facts(&self) -> Facts {
        self.facts
    }
    pub fn commands(&self) -> &[Command] {
        &self.commands
    }

    pub fn view(&self, clock: &FullClock, side: Side) -> Option<View<'_>> {
        if self.clock != *clock {
            return None;
        }
        Some(View {
            opening: self.original.view(&self.original.clock, side)?,
            clock: clock.view(),
            book: &self.books[index(side)],
            complete: self.complete,
        })
    }

    pub fn seat<'a>(&'a mut self, clock: &'a mut FullClock, side: Side) -> Option<Seat<'a, 's>> {
        if self.clock != *clock
            || clock.view().required != Required::Joint(Work::Water)
            || self.books[index(side)].sealed
        {
            return None;
        }
        Some(Seat {
            host: self,
            clock,
            side,
        })
    }

    /// Host sign-off per joint seal, only in the agreed organization order.
    pub fn certify(
        &mut self,
        clock: &mut FullClock,
        revision: u64,
        side: Side,
        work: Work,
        quiet: bool,
    ) -> Result<(), Error> {
        if !quiet {
            return Err(Error::Unconfirmed);
        }
        if self.complete
            || self.clock != *clock
            || !matches!(
                work,
                Work::Reorganization
                    | Work::Attrition
                    | Work::ConstructionCompletion
                    | Work::ConstructionStartOrContinue
                    | Work::TrainingCompletion
                    | Work::TrainingStartOrContinue
                    | Work::Supply
                    | Work::TacticalShipping
            )
        {
            return Err(Error::WrongWindow);
        }
        clock
            .apply(revision, Input::Seal(side, work))
            .map_err(|_| Error::WrongWindow)?;
        self.clock = *clock;
        self.commands.push(Command::Quiet {
            revision,
            side,
            work,
        });
        if work == Work::Attrition && clock.view().required != Required::Joint(work) {
            for book in &mut self.books {
                book.attrition();
            }
            self.complete = true;
        }
        Ok(())
    }
}

impl Seat<'_, '_> {
    pub fn view(&self) -> View<'_> {
        self.host
            .view(self.clock, self.side)
            .expect("exclusive authenticated seat")
    }

    pub fn submit(&mut self, order: Order) -> Result<(), Reject> {
        let i = index(self.side);
        let mut next = self.host.books[i].clone();
        next.allocate(&order.issues)?;
        self.clock
            .apply(order.revision, Input::Seal(self.side, Work::Water))
            .map_err(|_| Reject)?;
        self.host.clock = *self.clock;
        self.host.books[i] = next;
        self.host.commands.push(Command::Ordered(self.side, order));
        if self.clock.view().required != Required::Joint(Work::Water) {
            for book in &mut self.host.books {
                book.distribute();
            }
        }
        Ok(())
    }
}

pub struct Replay<'a, 's> {
    pub stage: super::Replay<'a, 's>,
    pub facts: Facts,
    pub commands: &'a [Command],
    pub terminal: &'a FullClock,
}

impl<'s> Replay<'_, 's> {
    pub fn recover(&self, retained: &Distribution<'_>) -> Result<Distribution<'s>, Error> {
        let mut host = Distribution::open(retained.original(), &self.stage, self.facts)?;
        let mut clock = host.clock;
        for command in self.commands {
            match *command {
                Command::Ordered(side, ref order) => host
                    .seat(&mut clock, side)
                    .ok_or(Error::ReplayMismatch)?
                    .submit(order.clone())
                    .map_err(|_| Error::ReplayMismatch)?,
                Command::Quiet {
                    revision,
                    side,
                    work,
                } => host.certify(&mut clock, revision, side, work, true)?,
            }
        }
        if host != *retained || clock != *self.terminal {
            return Err(Error::ReplayMismatch);
        }
        Ok(host)
    }
}

#[cfg(test)]
mod tests;
