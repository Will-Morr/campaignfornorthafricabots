//! §48 VI after C.3 through the first H.1. See fixtures/stage-two-move.md.
//! Keep the original funded Distribution, commands, rulings and terminal
//! clock on the authenticated host. Only View and Seat go to a player.
//! No later cycle, combat, water draw, redistribution or resupply.
//! Unresolved VI ammunition above the surviving carry limit stops the join.
use super::{index, Book, Distribution, Error, FullClock, Input, Parent, Reject, Required, Side, Work};
use super::super::{Ammo, Counter, Step};
use crate::{full_clock, opening_move as opening};
use Side::{Axis, Commonwealth};
mod orders;
pub use orders::{British, Italian, Stop};

/// Independent quiet outcomes. Each covers exactly one clock input except
/// Patch which authenticates the local orders before the first H.1 choice.
/// Earlier C segments already sealed by Distribution remain binding.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Certification {
    /// C.2, C.4–7. No reorganization, works, training, transfers or
    /// tactical shipping for this owner. Completion precedes initiation.
    Organization(Side, Work),
    /// Both manifests checked against original plans, lane losses, ports,
    /// prior credits and §60.37. Nothing due, including reinforcements,
    /// planes and withdrawals. Both decline SGSUs. A live shipment needs
    /// external port accounting and cannot use this certificate.
    NothingDue(full_clock::Landing),
    /// §20.63. Arrival reading only, no eligible pool item to schedule.
    NoAxisReplacements,
    /// §§60.45, 30. No ship moves, deployment and ratings unchanged.
    FleetInPlace,
    NoDamageToRepair,
    /// F.1–7 private contributions, including explicit maintenance declines.
    /// No missions, deployment, interception, scramble, abort or return.
    Air(Side, Work),
    NoAirCombat,
    NoFlak,
    NoMissionsToComplete,
    /// Other H.1 movement settled. Local deployment unchanged, no
    /// engagement, control, contact, Reaction, works, mines, pin or combat.
    /// Current eligibility confirmed independently of Stage 1 and §8.23.
    Patch(Patch),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrackLimit {
    /// Count the inherited OnRoute markers only (§9.33).
    Recorded,
    /// Require the whole stopped stack to fit five for a track stop,
    /// even when the division itself has an OffRoute marker (§8.37).
    WholeStack,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Patch {
    Axis { vi_eligible: bool, limit: TrackLimit },
    /// Explicit §8.37 village/bir reading. Underlying Clear six, five
    /// on track. Unconfirmed capacity cannot support this certificate.
    Commonwealth { rnf_eligible: bool, rha_eligible: bool, village_clear: bool },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    NoReserves,
    March { to: &'static str, stop: Stop },
    Return(Parent),
    /// Hold all remaining units and end this first H.1. No §6.24 rest.
    Hold,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Order {
    pub revision: u64,
    pub occupancy_revision: u64,
    pub action: Action,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Command {
    Certified(u64, Certification),
    Ordered(Side, Order),
}

#[derive(Debug, Eq, PartialEq)]
pub struct Movement<'s> {
    original: Distribution<'s>,
    clock: FullClock,
    history: Vec<Step>,
    commands: Vec<Command>,
    patch: Option<Patch>,
    italian: Italian,
    british: British,
}

#[derive(Debug, Eq, PartialEq)]
pub struct View<'a> {
    pub clock: full_clock::View,
    pub counters: Vec<Counter>,
    /// Frozen C.3 allocation and effects. Use the current owner records
    /// below for positions, payments and live reservations.
    pub distribution: &'a Book,
    pub axis: Option<&'a Italian>,
    pub commonwealth: Option<&'a British>,
    pub orders: Vec<Order>,
}

pub struct Seat<'a,'s> {
    host: &'a mut Movement<'s>,
    clock: &'a mut FullClock,
    side: Side,
}

impl<'s> Movement<'s> {
    pub fn open(retained: &Distribution<'_>, replay: &super::Replay<'_, 's>) -> Result<Self, Error> {
        let original = replay.recover(retained)?;
        if !original.complete { return Err(Error::WrongWindow); }
        let mut history = original.original.history.clone();
        history.extend(original.commands.iter().map(|c| match *c {
            super::Command::Ordered(s, ref order) => (order.revision, Input::Seal(s, Work::Water)),
            super::Command::Quiet{revision,side,work} => (revision,Input::Seal(side,work)),
        }));
        let clock = original.clock;
        if FullClock::replay(replay.stage.handover.continuation.reply.start.rules, &history) != Ok(clock) {
            return Err(Error::ReplayMismatch);
        }
        let italian = Italian::new(&original)?;
        let british = British::new(&original)?;
        let mut host = Self { original, clock, history, commands: vec![], patch: None, italian, british };
        host.refresh();
        Ok(host)
    }

    pub fn original(&self) -> &Distribution<'s> { &self.original }
    pub fn commands(&self) -> &[Command] { &self.commands }
    pub fn history(&self) -> &[Step] { &self.history }

    pub fn view(&self, clock: &FullClock, side: Side) -> Option<View<'_>> {
        if self.clock != *clock { return None; }
        let own = &self.british.current;
        let counters = self.italian.occupancy.members.iter().chain(own.occupancy.members.iter()
            .filter(|m| m.id == own.rnf.front || m.id == own.rha.front))
            .map(|m| Counter{front:m.id.clone(),hex:m.hex.clone()}).collect();
        Some(View {
            clock: clock.view(), counters, distribution: &self.original.books[index(side)],
            axis: (side == Axis).then_some(&self.italian),
            commonwealth: (side == Commonwealth).then_some(&self.british),
            orders: self.orders(side),
        })
    }

    pub fn seat<'a>(&'a mut self,clock:&'a mut FullClock,side:Side) -> Option<Seat<'a,'s>> {
        if self.clock != *clock || self.orders(side).is_empty() { return None; }
        Some(Seat{host:self,clock,side})
    }

    fn advance(&mut self,clock:&mut FullClock,revision:u64,input:Input)->Result<(),Error>{
        clock.apply(revision,input).map_err(|_|Error::WrongWindow)?;
        self.clock = *clock;
        self.history.push((revision,input));
        Ok(())
    }

    /// A positive sign-off includes all outside work at this exact step.
    /// Never certify unknown arrivals, private missions or maintenance.
    pub fn certify(&mut self,clock:&mut FullClock,revision:u64,c:Certification,confirmed:bool)->Result<(),Error>{
        use Certification::*;
        use Work::*;
        let v=clock.view();
        if self.clock != *clock || v.revision != revision || self.patch.is_some() { return Err(Error::WrongWindow); }
        if !confirmed {return Err(Error::Unconfirmed);}
        let input=match c {
            Organization(side,w @ (Reorganization|ConstructionCompletion|ConstructionStartOrContinue|
                TrainingCompletion|TrainingStartOrContinue|Supply|TacticalShipping)) |
            Air(side,w @ (MissionAssignment|Deployment|ScrambleAndInterception|AbortBeforeCombat|
                AbortBeforeCompletion|TacticalReturn|OptionalTacticalMaintenance)) => Some(Input::Seal(side,w)),
            NothingDue(landing)=>Some(Input::Complete(ConvoyArrival(landing))),
            NoAxisReplacements=>Some(Input::Complete(AxisReplacements)),
            FleetInPlace=>Some(Input::Complete(FleetAssignment)),
            NoDamageToRepair=>Some(Input::Complete(FleetRepair)),
            NoAirCombat=>Some(Input::Complete(AirCombat)),
            NoFlak=>Some(Input::Complete(Flak)),
            NoMissionsToComplete=>Some(Input::Complete(MissionCompletion)),
            Patch(p) if matches!(v.required,Required::Host(Movement{..})) => {
                match (v.phasing,p) {
                    (Some(Axis),self::Patch::Axis{..}) |
                    (Some(Commonwealth),self::Patch::Commonwealth{village_clear:true,..})=>{},
                    _=>return Err(Error::Unconfirmed),
                }
                self.patch=Some(p);
                None
            }
            _=>return Err(Error::WrongWindow),
        };
        if let Some(input)=input { self.advance(clock,revision,input)?; }
        self.commands.push(Command::Certified(revision,c));
        self.refresh();
        Ok(())
    }
}

impl Seat<'_, '_> {
    pub fn view(&self)->View<'_>{self.host.view(self.clock,self.side).expect("exclusive authenticated seat")}
    pub fn submit(&mut self,order:Order)->Result<(),Reject>{
        if !self.host.orders(self.side).contains(&order) { return Err(Reject); }
        match order.action {
            Action::March{to,stop}=>self.host.italian=self.host.march(to,stop).ok_or(Reject)?,
            Action::Return(p)=>self.host.british=self.host.return_to_village(p).ok_or(Reject)?,
            Action::NoReserves|Action::Hold=>{
                let Required::Host(work)=self.clock.view().required else {return Err(Reject);};
                self.host.advance(self.clock,order.revision,Input::Complete(work)).map_err(|_|Reject)?;
            }
        }
        self.host.commands.push(Command::Ordered(self.side,order));
        self.host.refresh();
        Ok(())
    }
}

pub struct Replay<'a,'s> {
    pub distribution: super::Replay<'a,'s>,
    pub commands: &'a [Command],
    pub terminal: &'a FullClock,
}
impl<'s> Replay<'_, 's>{
    pub fn recover(&self,retained:&Movement<'_>)->Result<Movement<'s>,Error>{
        let mut host=Movement::open(retained.original(),&self.distribution)?;
        let mut clock=host.clock;
        let mismatch=Error::ReplayMismatch;
        for &command in self.commands{
            match command{
                Command::Certified(r,c)=>host.certify(&mut clock,r,c,true)?,
                Command::Ordered(s,o)=>host.seat(&mut clock,s).ok_or(mismatch)?.submit(o).map_err(|_|mismatch)?,
            }
        }
        if clock != *self.terminal || host != *retained {return Err(mismatch);}
        Ok(host)
    }
}
#[cfg(test)]
mod tests;
