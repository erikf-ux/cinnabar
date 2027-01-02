use super::*;
use crate::ChatStore;

const STYLE: ChatLogStyle = ChatLogStyle {
    rows: 1_000,
    keep: true,
    clock: ChatClock::Seconds,
    combine: ChatCombine::Consecutive,
};

fn message(text: &str) -> ChatMessage {
    ChatMessage {
        display_text: None,
        fifo_sequence: 0,
        received_millis: 0,
        kind: ChatMessageKind::System,
        source: None,
        message: Arc::from(text),
        parameters: Arc::from([]),
    }
}

thread_local! { static TIME: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }

fn store(style: ChatLogStyle) -> ChatStore {
    let mut store = ChatStore::default();
    store.log_mut().set_clock(|| TIME.get());
    store.log_mut().set_style(Some(style));
    store
}

fn say(store: &mut ChatStore, text: &str, time: u32) {
    TIME.set(time);
    store.push_local(message(text));
}

/// Every row as the chat draws it.
fn shown(store: &ChatStore) -> Vec<String> {
    let clock = store.log().shown().unwrap().clock;
    let rows = store.log().rows().iter();
    rows.map(|row| row.decorate(&row.message.message, clock).into_owned())
        .collect()
}

const NOON: u32 = 14 * 3600 + 32 * 60;

/// Different times never keep equal messages apart; the row shows the latest one.
#[test]
fn repeats_join_into_one_row_with_the_latest_time() {
    let mut store = store(STYLE);
    for second in 1..=5 {
        say(&mut store, "Willkommen!", NOON + second);
    }
    say(&mut store, "Hallo", NOON + 6);
    say(&mut store, "Willkommen!", NOON + 7);
    assert_eq!(
        shown(&store),
        [
            "§7[14:32:05]§r Willkommen!§r §e[x5]",
            "§7[14:32:06]§r Hallo",
            "§7[14:32:07]§r Willkommen!",
        ]
    );
    // Observers still read every message as it came.
    assert_eq!(store.messages().len(), 7);
}

#[test]
fn only_the_words_decide_what_repeats() {
    let mut store = store(ChatLogStyle {
        clock: ChatClock::Off,
        ..STYLE
    });
    for text in ["§aGG  Leute", "§r§c GG Leute\u{200b} ", "GG Leute§k"] {
        say(&mut store, text, 0);
    }
    assert_eq!(shown(&store), ["GG Leute§k§r §e[x3]"]);
    // Prices differ, so offers stay apart; blank and ruled lines shape a longer text.
    for text in ["Elytra 500", "Elytra 450", "", "", "-----", "-----"] {
        say(&mut store, text, 0);
    }
    assert_eq!(store.log().rows().len(), 7);
}

#[test]
fn senders_and_private_messages_stay_apart() {
    let mut store = store(STYLE);
    let from = |name: &str, kind| ChatMessage {
        source: Some(Arc::from(name)),
        kind,
        ..message("gg")
    };
    for row in [
        from("Mia", ChatMessageKind::Chat),
        from("Tom", ChatMessageKind::Chat),
        from("Tom", ChatMessageKind::Whisper),
        from("Tom", ChatMessageKind::Whisper),
    ] {
        store.push_local(row);
    }
    assert_eq!(store.log().rows().len(), 4);
}

/// Joined with any earlier row, a message moves to the end under a new identity.
#[test]
fn joining_the_whole_history_keeps_times_in_order() {
    let mut store = store(ChatLogStyle {
        combine: ChatCombine::All,
        clock: ChatClock::Minutes,
        ..STYLE
    });
    say(&mut store, "A", 0);
    say(&mut store, "B", 60);
    say(&mut store, "A", 120);
    assert_eq!(shown(&store), ["§7[00:01]§r B", "§7[00:02]§r A§r §e[x2]"]);
    let ids: Vec<_> = store.log().rows().iter().map(|row| row.id).collect();
    assert_eq!(ids, [2, 3]);
}

/// Rows outlive three server changes, each marked once, until they are cleared.
#[test]
fn history_survives_server_changes_until_cleared() {
    let mut store = store(STYLE);
    for (index, server) in ["eins", "zwei", "drei", "vier"].into_iter().enumerate() {
        if index > 0 {
            // A failed attempt between two servers leaves no second line.
            store = store.next_session().next_session();
            // The mod that asks for the log restarts with the session.
            store.log_mut().set_style(None);
        }
        store.log_mut().set_server(&format!("§l {server}"));
        store.log_mut().set_style(Some(STYLE));
        say(&mut store, server, 0);
    }
    assert_eq!(store.messages().len(), 1);
    let rows = store.log().rows();
    assert_eq!(rows.len(), 7);
    assert_eq!(rows.iter().filter(|row| row.divider).count(), 3, "{rows:?}");
    assert_eq!(&*rows[5].message.message, "§8---- §7vier §8----");
    store.clear_messages();
    assert!(store.log().rows().is_empty());
    say(&mut store, "neu", 0);
    assert_eq!(store.log().rows().len(), 1);

    store.log_mut().set_style(Some(ChatLogStyle {
        keep: false,
        ..STYLE
    }));
    assert!(store.next_session().log().rows().is_empty());
}

#[test]
fn the_oldest_rows_leave_at_the_limit() {
    let mut store = store(STYLE);
    for index in 0..1_050 {
        say(&mut store, &format!("Zeile {index}"), 0);
    }
    assert_eq!(store.log().rows().len(), 1_000);
    assert_eq!(&*store.log().rows()[0].message.message, "Zeile 50");
    store
        .log_mut()
        .set_style(Some(ChatLogStyle { rows: 1, ..STYLE }));
    assert_eq!(store.log().rows().len(), MIN_CHAT_LOG_ROWS);
    let big = "x".repeat(900_000);
    for _ in 0..12 {
        store.log_mut().set_style(Some(ChatLogStyle {
            combine: ChatCombine::Off,
            ..STYLE
        }));
        say(&mut store, &big, 0);
    }
    assert!(store.log().rows().len() < 12);
}
