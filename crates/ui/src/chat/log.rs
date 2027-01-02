//! The chat's lasting history: every shown row with its time of day, kept across servers, and
//! repeats of a message counted in one row. [`super::ChatStore`] stays what observers read.

use std::{
    borrow::Cow,
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use super::{ChatMessage, ChatMessageKind};

pub const MIN_CHAT_LOG_ROWS: usize = 100;
pub const MAX_CHAT_LOG_ROWS: usize = 10_000;
/// Text the log holds at most, whatever its row limit.
pub const MAX_CHAT_LOG_BYTES: usize = 8 * 1_048_576;

const MAX_SERVER_CHARS: usize = 32;

/// How much of a row's time of day shows before it.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChatClock {
    #[default]
    Off,
    Minutes,
    Seconds,
}

/// Which earlier rows a repeated message joins.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ChatCombine {
    #[default]
    Off,
    /// The row right before it.
    Consecutive,
    /// Any row; the joined one moves to the end, which keeps the times in order.
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ChatLogStyle {
    pub rows: usize,
    /// Whether rows outlive their server session.
    pub keep: bool,
    pub clock: ChatClock,
    pub combine: ChatCombine,
}

impl Default for ChatLogStyle {
    fn default() -> Self {
        Self {
            rows: super::MAX_CHAT_MESSAGES,
            keep: false,
            clock: ChatClock::Off,
            combine: ChatCombine::Off,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChatLogRow {
    /// Rises with every new row and never names another one.
    pub id: u64,
    /// The latest of the joined messages.
    pub message: ChatMessage,
    pub repeats: u32,
    /// Seconds since local midnight when the latest one arrived; none where no clock is known.
    pub time: Option<u32>,
    /// A line between two servers rather than a message.
    pub divider: bool,
    /// What joined messages have in common; none for rows that never join.
    key: Option<u64>,
}

impl ChatLogRow {
    /// `text`, which is this row's line, with its time before and its count after it.
    pub fn decorate<'a>(&self, text: &'a str, clock: ChatClock) -> Cow<'a, str> {
        let time = self.time.filter(|_| !self.divider).and_then(|time| {
            let [hours, minutes, seconds] = [time / 3600 % 24, time / 60 % 60, time % 60];
            match clock {
                ChatClock::Off => None,
                ChatClock::Minutes => Some(format!("§7[{hours:02}:{minutes:02}]§r ")),
                ChatClock::Seconds => Some(format!("§7[{hours:02}:{minutes:02}:{seconds:02}]§r ")),
            }
        });
        if time.is_none() && self.repeats < 2 {
            return Cow::Borrowed(text);
        }
        let mut line = time.unwrap_or_default();
        line.push_str(text);
        if self.repeats > 1 {
            line.push_str(&format!("§r §e[x{}]", self.repeats));
        }
        Cow::Owned(line)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ChatLog {
    rows: VecDeque<ChatLogRow>,
    bytes: usize,
    last_id: u64,
    style: ChatLogStyle,
    /// Whether the chat shows this log; it is kept either way.
    shown: bool,
    clock: Option<fn() -> u32>,
    server: Option<Arc<str>>,
    /// A session ended since the last row.
    session_ended: bool,
}

impl ChatLog {
    pub fn rows(&self) -> &VecDeque<ChatLogRow> {
        &self.rows
    }

    /// The style in use while the chat shows the log.
    pub fn shown(&self) -> Option<ChatLogStyle> {
        self.shown.then_some(self.style)
    }

    /// Shows the log in `style`, or hides it. Hiding keeps the rows and the last style, as its
    /// owner may only be away for a moment. Whether the chat shows anything else now.
    pub fn set_style(&mut self, style: Option<ChatLogStyle>) -> bool {
        let before = self.shown();
        self.shown = style.is_some();
        if let Some(style) = style {
            self.style = ChatLogStyle {
                rows: style.rows.clamp(MIN_CHAT_LOG_ROWS, MAX_CHAT_LOG_ROWS),
                ..style
            };
            self.evict();
        }
        before != self.shown()
    }

    /// What gives arriving rows their time of day, in seconds since local midnight.
    pub fn set_clock(&mut self, clock: fn() -> u32) {
        self.clock = Some(clock);
    }

    /// Names the server the next rows come from, as that server words it.
    pub fn set_server(&mut self, name: &str) {
        let (mut plain, mut characters) = (String::new(), name.chars());
        while let Some(character) = characters.next() {
            if character == '§' {
                characters.next();
            } else if !character.is_control() && !invisible(character) {
                plain.push(character);
            }
        }
        let plain: String = plain.trim().chars().take(MAX_SERVER_CHARS).collect();
        self.server = (!plain.is_empty()).then(|| Arc::from(plain));
    }

    pub(super) fn clear(&mut self) {
        self.rows.clear();
        self.bytes = 0;
        self.session_ended = false;
    }

    pub(super) fn end_session(&mut self) {
        if self.style.keep {
            self.session_ended = !self.rows.is_empty();
        } else {
            self.clear();
        }
    }

    pub(super) fn push(&mut self, message: &ChatMessage) {
        if std::mem::take(&mut self.session_ended)
            && self.rows.back().is_some_and(|row| !row.divider)
        {
            let name = self.server.as_deref().unwrap_or_default();
            let line = match name {
                "" => "§8--------".to_owned(),
                name => format!("§8---- §7{name} §8----"),
            };
            self.append(divider(line, message), None, true);
        }
        let key = (self.style.combine != ChatCombine::Off)
            .then(|| key(message))
            .flatten();
        let joined = key.and_then(|key| {
            let same = |row: &ChatLogRow| row.key == Some(key);
            match self.style.combine {
                ChatCombine::Off => None,
                ChatCombine::Consecutive => {
                    let last = self.rows.len().checked_sub(1)?;
                    same(&self.rows[last]).then_some(last)
                }
                ChatCombine::All => self.rows.iter().rposition(same),
            }
        });
        let Some(index) = joined else {
            self.append(message.clone(), key, false);
            return;
        };
        let repeats = self.rows[index].repeats.saturating_add(1);
        let time = self.clock.map(|clock| clock());
        if index + 1 == self.rows.len() {
            let row = &mut self.rows[index];
            self.bytes = self.bytes - row.message.retained_bytes() + message.retained_bytes();
            row.message = message.clone();
            row.repeats = repeats;
            row.time = time;
            self.evict();
        } else {
            if let Some(row) = self.rows.remove(index) {
                self.bytes -= row.message.retained_bytes();
            }
            self.append(message.clone(), key, false);
            if let Some(row) = self.rows.back_mut() {
                row.repeats = repeats;
            }
        }
    }

    fn append(&mut self, message: ChatMessage, key: Option<u64>, divider: bool) {
        self.last_id += 1;
        self.bytes += message.retained_bytes();
        self.rows.push_back(ChatLogRow {
            id: self.last_id,
            message,
            repeats: 1,
            time: self.clock.map(|clock| clock()),
            divider,
            key,
        });
        self.evict();
    }

    /// Drops the oldest rows beyond the limits, never the newest one.
    fn evict(&mut self) {
        while self.rows.len() > self.style.rows
            || (self.bytes > MAX_CHAT_LOG_BYTES && self.rows.len() > 1)
        {
            if let Some(row) = self.rows.pop_front() {
                self.bytes -= row.message.retained_bytes();
            }
        }
    }
}

fn divider(line: String, next: &ChatMessage) -> ChatMessage {
    ChatMessage {
        display_text: None,
        fifo_sequence: next.fifo_sequence,
        received_millis: next.received_millis,
        kind: ChatMessageKind::System,
        source: None,
        message: Arc::from(line),
        parameters: Arc::from([]),
    }
}

/// Identifies a message by its words alone: style codes, invisible characters and spacing,
/// which servers vary to slip past such filters, do not count. Private messages and lines
/// without any word, such as blank or ruled ones that shape a longer text, never join.
fn key(message: &ChatMessage) -> Option<u64> {
    if message.kind == ChatMessageKind::Whisper {
        return None;
    }
    let text = message.display_text.as_ref().unwrap_or(&message.message);
    let mut hasher = DefaultHasher::new();
    (message.kind as u8).hash(&mut hasher);
    let mut words = hash_plain(text, &mut hasher);
    if let Some(source) = &message.source {
        hash_plain(source, &mut hasher);
    }
    for parameter in message.parameters.iter() {
        words |= hash_plain(parameter, &mut hasher);
    }
    words.then(|| hasher.finish())
}

/// Feeds `text` without codes, invisible characters and repeated spaces to `hasher`. Whether it
/// holds a letter or digit.
fn hash_plain(text: &str, hasher: &mut DefaultHasher) -> bool {
    let (mut words, mut gap, mut started) = (false, false, false);
    let mut characters = text.chars();
    while let Some(character) = characters.next() {
        if character == '§' {
            characters.next();
        } else if character.is_whitespace() {
            gap = started;
        } else if !character.is_control() && !invisible(character) {
            if std::mem::take(&mut gap) {
                ' '.hash(hasher);
            }
            character.hash(hasher);
            words |= character.is_alphanumeric();
            started = true;
        }
    }
    u32::MAX.hash(hasher);
    words
}

fn invisible(character: char) -> bool {
    matches!(
        character,
        '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}'
            | '\u{fe00}'..='\u{fe0f}' | '\u{feff}' | '\u{e0000}'..='\u{e007f}'
    )
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
