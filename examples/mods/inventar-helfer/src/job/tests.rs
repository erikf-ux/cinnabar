use super::*;
use crate::testing::{ByName, Random, contents, empty, stack};

/// A game that answers clicks after `delay` frames and refuses every `refuse`th one.
struct Game {
    view: View,
    delay: u32,
    answer: u32,
    refuse: u64,
    clicks: u64,
}

impl Game {
    fn new(view: View) -> Self {
        Self {
            view,
            delay: 0,
            answer: 0,
            refuse: u64::MAX,
            clicks: 0,
        }
    }

    fn click(&mut self, slot: Slot, press: Press) {
        self.clicks += 1;
        if self.clicks.is_multiple_of(self.refuse) {
            return;
        }
        self.answer = self.delay;
        if press != Press::QuickMove {
            self.view.press(slot, press);
            return;
        }
        let Some(mut moving) = self.view.slots.get_mut(&slot).and_then(Option::take) else {
            return;
        };
        for merge in [true, false] {
            for other in self.view.other_side(slot) {
                let cell = self.view.slots.get_mut(&other).unwrap();
                match cell {
                    Some(there) if merge && there.kind == moving.kind => {
                        let moved = (there.max.unwrap() - there.count).min(moving.count);
                        there.count += moved;
                        moving.count -= moved;
                    }
                    None if !merge && moving.count > 0 => {
                        *cell = Some(moving.clone());
                        moving.count = 0;
                    }
                    _ => {}
                }
            }
        }
        if moving.count > 0 {
            self.view.slots.insert(slot, Some(moving));
        }
    }

    /// Runs `work` to its end.
    fn run(&mut self, work: Work) -> (Progress, u32) {
        let mut job = Job::new(work);
        for frame in 0..20_000 {
            self.view.settled = self.answer == 0;
            self.answer = self.answer.saturating_sub(1);
            let view = self.view.clone();
            let mut clicks = Vec::new();
            let progress = job.step(&view, &ByName, &|_| true, &mut |slot, press| {
                clicks.push((slot, press));
                true
            });
            for (slot, press) in clicks {
                self.click(slot, press);
            }
            if progress != Progress::Working {
                return (progress, frame);
            }
        }
        panic!("the work never ends");
    }
}

#[test]
fn sorting_ends_under_slow_answers_and_refused_clicks() {
    let mut random = Random(5);
    for (delay, refuse) in [(0, u64::MAX), (6, u64::MAX), (0, 5), (6, 7)] {
        let mut view = empty(27);
        random.scatter(&mut view, 90);
        let before = contents(&view);
        let mut game = Game {
            delay,
            refuse,
            ..Game::new(view)
        };
        let area = storage(&game.view);
        assert_eq!(game.run(Work::Sort(area.clone())).0, Progress::Done);
        assert_eq!(contents(&game.view), before);
        // One frame to plan, one to see that nothing is left to do.
        assert_eq!(game.run(Work::Sort(area)), (Progress::Done, 1));
    }
}

#[test]
fn a_game_that_refuses_everything_is_left_alone() {
    let mut view = empty(0);
    view.slots
        .insert(Slot::Player(20), Some(stack("dirt", 1, 1, 64)));
    let mut game = Game {
        refuse: 1,
        ..Game::new(view)
    };
    let (progress, frames) = game.run(Work::Sort(main_inventory()));
    assert_eq!(progress, Progress::GaveUp);
    assert!(frames < 60 && game.clicks < 20);
}

#[test]
fn sending_skips_what_the_other_side_has_no_room_for() {
    let mut view = empty(2);
    view.slots
        .insert(Slot::Storage(0), Some(stack("dirt", 1, 60, 64)));
    view.slots
        .insert(Slot::Storage(1), Some(stack("stone", 2, 64, 64)));
    for (slot, item) in [(9, ("dirt", 1)), (10, ("bread", 3)), (11, ("stone", 2))] {
        view.slots
            .insert(Slot::Player(slot), Some(stack(item.0, item.1, 10, 64)));
    }
    let from = main_inventory();
    let mut game = Game::new(view.clone());
    let work = send(&view, &from, true);
    assert!(matches!(&work, Work::Send(slots) if slots.len() == 2));
    assert_eq!(game.run(work).0, Progress::Done);
    assert_eq!(game.view.stack(Slot::Storage(0)).unwrap().count, 64);
    assert_eq!(game.view.stack(Slot::Player(9)).unwrap().count, 6);
    assert_eq!(game.view.stack(Slot::Player(10)).unwrap().count, 10);
    assert_eq!(contents(&game.view), contents(&view));

    let mut game = Game::new(view.clone());
    let all = storage(&view);
    assert_eq!(game.run(send(&view, &all, false)).0, Progress::Done);
    assert!(all.iter().all(|slot| game.view.stack(*slot).is_none()));
}

#[test]
fn the_wheel_moves_single_items_and_leaves_the_hand_empty() {
    let mut view = empty(3);
    view.slots
        .insert(Slot::Storage(0), Some(stack("dirt", 1, 3, 64)));
    view.slots
        .insert(Slot::Player(12), Some(stack("dirt", 1, 10, 64)));
    let mut game = Game::new(view);
    let out = single_items(&game.view, Slot::Player(12), false, 2).unwrap();
    assert_eq!(game.run(out).0, Progress::Done);
    assert_eq!(game.view.stack(Slot::Storage(0)).unwrap().count, 5);
    assert_eq!(game.view.stack(Slot::Player(12)).unwrap().count, 8);
    let back = single_items(&game.view, Slot::Player(12), true, 9).unwrap();
    assert_eq!(game.run(back).0, Progress::Done);
    assert_eq!(game.view.stack(Slot::Storage(0)), None);
    assert_eq!(game.view.stack(Slot::Player(12)).unwrap().count, 13);
    assert!(game.view.held.is_none());
    assert!(single_items(&game.view, Slot::Player(12), true, 1).is_none());
    assert!(single_items(&game.view, Slot::Player(13), false, 1).is_none());

    // A held stack means the player is moving something by hand.
    game.view.held = Some(stack("dirt", 1, 1, 64));
    assert!(single_items(&game.view, Slot::Player(12), false, 1).is_none());
    let down = put_down(&game.view).unwrap();
    assert_eq!(game.run(down).0, Progress::Done);
    assert!(game.view.held.is_none());
}
