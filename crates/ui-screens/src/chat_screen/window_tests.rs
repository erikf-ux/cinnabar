//! Reading through a history far longer than the bound part.

use super::history_tests::{append, engine, paint_log};
use super::*;
use ui::chat_log::{ChatClock, ChatCombine, ChatLogStyle};

const STYLE: ChatLogStyle = ChatLogStyle {
    rows: 10_000,
    keep: true,
    clock: ChatClock::Seconds,
    combine: ChatCombine::Consecutive,
};

thread_local! { static TIME: std::cell::Cell<u32> = const { std::cell::Cell::new(52_325) }; }

fn store(rows: usize) -> ui::ChatStore {
    let mut store = ui::ChatStore::default();
    store.log_mut().set_style(Some(STYLE));
    store.log_mut().set_clock(|| TIME.get());
    for index in 0..rows {
        append(&mut store, &format!("Zeile {index}"));
    }
    store
}

/// The number in a shown row.
fn number(text: &str) -> usize {
    text.rsplit(' ').next().unwrap().parse().unwrap()
}

/// Scrolls until the view stays put; every step must overlap the one before, so no row is
/// skipped.
fn travel(screen: &mut ChatScreen, engine: &FormEngine, store: &ui::ChatStore, notch: f32) {
    let mut seen = paint_log(screen, engine, store);
    for _ in 0..50_000 {
        screen.scroll(notch, false);
        paint_log(screen, engine, store);
        let now = paint_log(screen, engine, store);
        assert!(screen.rows_bound() <= MAX_MESSAGES);
        let range = |rows: &[(String, f64)]| {
            let numbers = rows.iter().map(|(text, _)| number(text));
            (numbers.clone().min().unwrap(), numbers.max().unwrap())
        };
        let ((low, high), (next_low, next_high)) = (range(&seen), range(&now));
        assert!(
            next_low <= high + 1 && low <= next_high + 1,
            "{low}-{high} jumped to {next_low}-{next_high}"
        );
        if now == seen {
            return;
        }
        seen = now;
    }
    panic!("the history never ended");
}

#[test]
fn every_row_of_a_long_history_can_be_reached_and_left_again() {
    let engine = engine();
    let store = store(1_000);
    let mut screen = ChatScreen::default();
    let newest = paint_log(&mut screen, &engine, &store);
    assert_eq!(newest.last().unwrap().0, "§7[14:32:05]§r Zeile 999");
    travel(&mut screen, &engine, &store, 3.0);
    let oldest = paint_log(&mut screen, &engine, &store);
    assert_eq!(number(&oldest[0].0), 0);
    travel(&mut screen, &engine, &store, -3.0);
    let back = paint_log(&mut screen, &engine, &store);
    assert_eq!(back, newest);
}

/// New rows, and repeats of the last one, leave what is being read where it is.
#[test]
fn arriving_rows_do_not_move_the_ones_being_read() {
    let engine = engine();
    let mut store = store(400);
    let mut screen = ChatScreen::default();
    paint_log(&mut screen, &engine, &store);
    for _ in 0..40 {
        screen.scroll(2.0, false);
        paint_log(&mut screen, &engine, &store);
    }
    paint_log(&mut screen, &engine, &store);
    let reading = paint_log(&mut screen, &engine, &store);
    for index in 400..900 {
        append(&mut store, &format!("Zeile {index}"));
        append(&mut store, &format!("Zeile {index}"));
        if index % 50 == 0 {
            assert_eq!(paint_log(&mut screen, &engine, &store), reading);
        }
    }
    // Clearing empties even a history being read.
    store.clear_messages();
    append(&mut store, "Zeile 0");
    for index in 1..30 {
        append(&mut store, &format!("Zeile {index}"));
    }
    let after = paint_log(&mut screen, &engine, &store);
    assert!(after.iter().all(|(text, _)| number(text) < 30));
}

/// At the newest row, the chat follows new ones and counts repeats in place.
#[test]
fn the_newest_rows_follow_and_count() {
    let engine = engine();
    let mut store = store(300);
    let mut screen = ChatScreen::default();
    paint_log(&mut screen, &engine, &store);
    append(&mut store, "Zeile 300");
    paint_log(&mut screen, &engine, &store);
    TIME.set(52_329);
    append(&mut store, "Zeile 300");
    paint_log(&mut screen, &engine, &store);
    let rows = paint_log(&mut screen, &engine, &store);
    assert_eq!(rows.last().unwrap().0, "§7[14:32:09]§r Zeile 300§r §e[x2]");
}
