//! The part of a long history the chat screen binds. Layout costs grow with the bound rows, so
//! only some around the visible ones are bound, and more follow as the player scrolls.

use std::borrow::Cow;

use ui::{
    ChatMessage,
    chat_log::{ChatClock, ChatLogRow},
};

use super::{ChatInput, MAX_MESSAGES, ScrollMetrics};

/// Rows taken in at one end, and left out at the other, in one step.
const STEP: usize = 25;
/// The share of the scroll range at either end from which further rows are bound.
const MARGIN: f64 = 0.2;

/// Where the player last scrolled. Only that end grows, so a step at one end never causes one
/// at the other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Heading {
    #[default]
    Newer,
    Older,
}

/// Which rows are bound: the newest, or those ending at a row while older ones are read.
#[derive(Default)]
pub(super) struct Window {
    end: Option<u64>,
    pub(super) heading: Heading,
    /// The identity of the last row bound, and whether newer ones are left out.
    last: u64,
    pub(super) newer: bool,
}

impl Window {
    /// The rows of `input` to bind, after the scroll position of the last frame.
    pub(super) fn lines(
        &mut self,
        input: &ChatInput<'_>,
        scroll: Option<(&ScrollMetrics, f64)>,
    ) -> Vec<Line> {
        let Some((log, style)) = input.log.and_then(|log| Some((log, log.shown()?))) else {
            *self = Self::default();
            let start = input.messages.len().saturating_sub(MAX_MESSAGES);
            let first = input.first_message_id.saturating_add(start as u64);
            return (first..)
                .zip(input.messages.iter().skip(start))
                .map(|(id, message)| Line::Received(id, message.clone()))
                .collect();
        };
        let rows = log.rows();
        let index = |id: u64| rows.partition_point(|row| row.id <= id);
        let from_bottom = scroll.map_or(0.0, |(_, from_bottom)| from_bottom);
        let mut end = match self.end {
            Some(id) => index(id),
            // New rows stay below the ones being read.
            None if from_bottom > 0.0 => index(self.last),
            None => rows.len(),
        };
        if let Some((metrics, from_bottom)) = scroll {
            let margin = metrics.max_offset() * MARGIN;
            if self.heading == Heading::Older && metrics.max_offset() - from_bottom <= margin {
                end = end.saturating_sub(STEP);
            } else if self.heading == Heading::Newer && from_bottom <= margin {
                end += STEP;
            }
        }
        // The first rows fill the screen too, also after older ones were dropped.
        end = end.max(MAX_MESSAGES).min(rows.len());
        self.newer = end < rows.len();
        self.end = (self.newer || from_bottom > 0.0)
            .then(|| rows.get(end.wrapping_sub(1)).map(|row| row.id))
            .flatten();
        self.last = rows.back().map_or(0, |row| row.id);
        rows.iter()
            .take(end)
            .skip(end.saturating_sub(MAX_MESSAGES))
            .map(|row| Line::Logged(row.clone(), style.clock))
            .collect()
    }
}

/// One bound row.
#[derive(Clone, PartialEq)]
pub(super) enum Line {
    Received(u64, ChatMessage),
    /// With how its time shows.
    Logged(ChatLogRow, ChatClock),
}

impl Line {
    pub(super) fn id(&self) -> u64 {
        match self {
            Self::Received(id, _) => *id,
            Self::Logged(row, _) => row.id,
        }
    }

    pub(super) fn message(&self) -> &ChatMessage {
        match self {
            Self::Received(_, message) => message,
            Self::Logged(row, _) => &row.message,
        }
    }

    /// `text` with what the log adds to it.
    pub(super) fn decorate<'a>(&self, text: &'a str) -> Cow<'a, str> {
        match self {
            Self::Received(..) => Cow::Borrowed(text),
            Self::Logged(row, clock) => row.decorate(text, *clock),
        }
    }
}
