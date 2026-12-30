//! Work spread over frames: every frame reads the screen again, makes at most a few clicks and
//! checks that the last ones took effect. A click the game refuses is tried again once the
//! server caught up; after a few refusals the work ends.

use crate::arrange::{self, Basis, Order, Stuck, Target};
use crate::model::{PLAYER_SLOTS, Press, Slot, View};
use crate::presets::Preset;
use std::collections::VecDeque;

/// Clicks one frame may make. The host takes four.
const CLICKS_PER_FRAME: usize = 2;
/// Frames a click may take to show before it counts as refused.
const SETTLE_FRAMES: u32 = 4;
/// Frames to wait for a server that has not answered, about ten seconds.
const ANSWER_FRAMES: u32 = 600;
const MAX_REFUSALS: u32 = 4;
/// More clicks than any inventory and chest need; past it something keeps changing the slots.
const MAX_CLICKS: u32 = 700;

pub enum Work {
    /// Sorts these slots.
    Sort(Vec<Slot>),
    /// Lays the player's inventory out.
    Arrange(Preset),
    /// Sends these slots to the other side, one after another.
    Send(VecDeque<Slot>),
    /// The same for the slots a Shift drag came over, which still grow in number.
    Swipe(VecDeque<Slot>),
    /// Exactly these clicks.
    Script(VecDeque<(Slot, Press)>),
}

/// What a frame of work came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Working,
    Done,
    /// The game kept refusing, or something kept changing the slots.
    GaveUp,
}

pub struct Job {
    pub work: Work,
    /// The screen the last click was made in.
    before: Option<View>,
    /// Where everything goes, and what that was worked out from.
    plan: Option<(Basis, Target)>,
    waited: u32,
    refusals: u32,
    clicks: u32,
}

impl Job {
    pub fn new(work: Work) -> Self {
        Self {
            work,
            before: None,
            plan: None,
            waited: 0,
            refusals: 0,
            clicks: 0,
        }
    }

    /// Makes this frame's clicks on the screen as `view` shows it. `may` says whether another
    /// one is allowed after so many.
    pub fn step(
        &mut self,
        view: &View,
        order: &dyn Order,
        may: &dyn Fn(usize) -> bool,
        press: &mut dyn FnMut(Slot, Press) -> bool,
    ) -> Progress {
        if let Some(before) = &self.before {
            if before.slots == view.slots && before.held == view.held {
                self.waited += 1;
                let answered = view.settled && self.waited >= SETTLE_FRAMES;
                if !answered && self.waited < ANSWER_FRAMES {
                    return Progress::Working;
                }
                if let Work::Send(slots) | Work::Swipe(slots) = &mut self.work {
                    // Nothing moved: the other side has no room for it.
                    slots.pop_front();
                    self.refusals = 0;
                } else {
                    self.refusals += 1;
                }
                if self.refusals >= MAX_REFUSALS || !answered {
                    return Progress::GaveUp;
                }
            } else {
                self.refusals = 0;
                if let Work::Script(clicks) = &mut self.work {
                    clicks.pop_front();
                }
            }
        }
        self.before = None;
        self.waited = 0;
        if self.clicks >= MAX_CLICKS {
            return Progress::GaveUp;
        }
        if self.replan(view, order) {
            // That was enough work for one frame.
            return Progress::Working;
        }
        let mut next = view.clone();
        for made in 0..CLICKS_PER_FRAME {
            if !may(made) {
                break;
            }
            let (slot, how) = match self.next(&next) {
                Ok(Some(click)) => click,
                Ok(None) if made == 0 => return Progress::Done,
                Err(Stuck) if made == 0 => return Progress::GaveUp,
                Ok(None) | Err(Stuck) => break,
            };
            if !press(slot, how) {
                break;
            }
            self.clicks += 1;
            self.before = Some(view.clone());
            next.press(slot, how);
            // Only arranging knows the result of a click well enough to add another.
            if !matches!(self.work, Work::Sort(_) | Work::Arrange(_)) {
                break;
            }
        }
        Progress::Working
    }

    /// Whether the next step can click at once instead of first working out where things go.
    pub fn is_planned(&self) -> bool {
        self.plan.is_some() || !matches!(self.work, Work::Sort(_) | Work::Arrange(_))
    }

    /// Works out where everything goes, unless that is known. Whether it did.
    fn replan(&mut self, view: &View, order: &dyn Order) -> bool {
        let basis = match &self.work {
            Work::Sort(area) => Basis::of(view, area),
            Work::Arrange(_) => Basis::of(view, &arrange::player_slots()),
            _ => return false,
        };
        if self.plan.as_ref().is_some_and(|(known, _)| *known == basis) {
            return false;
        }
        let target = match &self.work {
            Work::Sort(area) => arrange::sorted(view, area, order),
            Work::Arrange(preset) => arrange::preset(view, preset, order),
            _ => return false,
        };
        self.plan = Some((basis, target));
        true
    }

    fn next(&mut self, view: &View) -> Result<Option<(Slot, Press)>, Stuck> {
        match &mut self.work {
            Work::Sort(_) | Work::Arrange(_) => {
                let Some((_, target)) = &self.plan else {
                    return Err(Stuck);
                };
                let slot = arrange::next_click(view, target)?;
                Ok(slot.map(|slot| (slot, Press::Primary)))
            }
            Work::Send(slots) | Work::Swipe(slots) => {
                while slots
                    .front()
                    .is_some_and(|slot| view.stack(*slot).is_none())
                {
                    slots.pop_front();
                }
                Ok(slots.front().map(|slot| (*slot, Press::QuickMove)))
            }
            Work::Script(clicks) => Ok(clicks.front().copied()),
        }
    }
}

/// The main inventory without the hotbar, which sorting leaves alone.
pub fn main_inventory() -> Vec<Slot> {
    (crate::model::HOTBAR_SLOTS..PLAYER_SLOTS)
        .map(Slot::Player)
        .collect()
}

pub fn storage(view: &View) -> Vec<Slot> {
    view.slots
        .keys()
        .copied()
        .filter(|slot| matches!(slot, Slot::Storage(_)))
        .collect()
}

/// Everything of `from` that holds an item, or only items the other side already holds.
pub fn send(view: &View, from: &[Slot], matching: bool) -> Work {
    let Some(first) = from.first() else {
        return Work::Send(VecDeque::new());
    };
    let known: Vec<_> = view
        .other_side(*first)
        .into_iter()
        .filter_map(|slot| view.stack(slot))
        .map(|stack| &stack.key)
        .collect();
    Work::Send(
        from.iter()
            .copied()
            .filter(|slot| {
                view.stack(*slot)
                    .is_some_and(|stack| !matching || known.contains(&&stack.key))
            })
            .collect(),
    )
}

/// Moves `amount` single items from the pointed slot to the other side, or with `pull` the other
/// way: take the stack, set the items down one by one, put the rest back.
pub fn single_items(view: &View, pointed: Slot, pull: bool, amount: u16) -> Option<Work> {
    let item = view.stack(pointed)?;
    // A bundle uses the wheel itself, and an unknown stack size cannot be planned with.
    if item.key.identifier.ends_with("bundle") || view.held.is_some() || item.max.is_none() {
        return None;
    }
    let other = view.other_side(pointed);
    let same = |slot: &Slot| {
        view.stack(*slot)
            .filter(|stack| stack.kind == item.kind)
            .map(|stack| (stack.count, stack.max.unwrap_or(stack.count)))
    };
    let roomy = |slot: &Slot| same(slot).is_some_and(|(count, max)| count < max);
    let (from, to) = if pull {
        let from = other
            .iter()
            .rev()
            .copied()
            .find(|slot| same(slot).is_some())?;
        (from, roomy(&pointed).then_some(pointed)?)
    } else {
        let to = other.iter().copied().find(roomy).or_else(|| {
            other
                .iter()
                .copied()
                .find(|slot| view.slots.get(slot) == Some(&None))
        })?;
        (pointed, to)
    };
    let (there, _) = same(&from)?;
    let room = match view.stack(to) {
        Some(stack) => stack.max?.saturating_sub(stack.count),
        None => item.max?,
    };
    let amount = amount.min(there).min(room);
    if amount == 0 {
        return None;
    }
    let mut clicks = VecDeque::from([(from, Press::Primary)]);
    clicks.extend((0..amount).map(|_| (to, Press::Secondary)));
    if amount < there {
        clicks.push_back((from, Press::Primary));
    }
    Some(Work::Script(clicks))
}

/// Puts the held stack down after work that ended with one in the hand.
pub fn put_down(view: &View) -> Option<Work> {
    let held = view.held.as_ref()?;
    let fits = |slot: &&Slot| {
        view.stack(**slot).is_some_and(|stack| {
            stack.kind == held.kind
                && stack
                    .max
                    .is_some_and(|max| max.saturating_sub(stack.count) >= held.count)
        })
    };
    let slot = view.slots.keys().find(fits).or_else(|| {
        view.slots
            .iter()
            .find(|(_, stack)| stack.is_none())
            .map(|(slot, _)| slot)
    })?;
    Some(Work::Script(VecDeque::from([(*slot, Press::Primary)])))
}

#[cfg(test)]
mod tests;
