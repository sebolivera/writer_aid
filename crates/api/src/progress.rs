//! Gentle goals and the "what happens next?" bridge between sessions.

use serde::{Deserialize, Serialize};
use wa_domain::{BridgeNote, LastOpen, PageId, WeekSummary};

use crate::Call;

/// Asks for this week's progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeekStats {
    /// The writer's UTC offset in minutes, so "today" is their today.
    pub utc_offset_minutes: i32,
}

impl Call for WeekStats {
    const NAME: &'static str = "stats.week";
    type Reply = WeekSummary;
}

/// Asks for the words in every page outside the trash, for a writing sprint's delta.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WordTotal;

impl Call for WordTotal {
    const NAME: &'static str = "stats.words";
    type Reply = u32;
}

/// Asks for the newest bridge note and the last open page across devices.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetBridge;

impl Call for GetBridge {
    const NAME: &'static str = "bridge.get";
    type Reply = (Option<BridgeNote>, Option<LastOpen>);
}

/// Stores the answer to "what happens next?" when stopping for the day.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetBridge {
    /// The answer; empty clears it.
    pub text: String,
    /// The page the writer was on.
    pub page: Option<PageId>,
}

impl Call for SetBridge {
    const NAME: &'static str = "bridge.set";
    type Reply = ();
}

/// Remembers where the writer is, so the next session resumes there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetLastOpen {
    /// The open page.
    pub page: PageId,
    /// Cursor offset in UTF-8 bytes.
    pub cursor: u32,
}

impl Call for SetLastOpen {
    const NAME: &'static str = "bridge.last_open";
    type Reply = ();
}
