//! Story time: the calendar, the timeline of dated scenes and the lens around one scene.

use serde::{Deserialize, Serialize};
use wa_domain::{PageId, StoryCalendar, StoryDate};

use crate::Call;
use crate::pages::PageSummary;

/// The story calendar and any other versions of it kept by sync.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CalendarView {
    /// The calendar in use; without months, days read "Day 12".
    pub calendar: StoryCalendar,
    /// The page holding it; `None` until it is first saved.
    pub page: Option<PageId>,
    /// Other calendar pages (conflict copies from two devices), for the writer to pick or
    /// throw away. Never used on their own.
    pub others: Vec<OtherCalendar>,
}

/// Another version of the calendar, kept on its own page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct OtherCalendar {
    /// Its page; trashing it throws it away.
    pub page: PageId,
    /// That version.
    pub calendar: StoryCalendar,
}

/// Asks for the story calendar.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetCalendar;

impl Call for GetCalendar {
    const NAME: &'static str = "calendar.get";
    type Reply = CalendarView;
}

/// Saves the story calendar, never dropping a version the writer has not seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetCalendar {
    /// The calendar as edited.
    pub calendar: StoryCalendar,
    /// The exact calendar it was edited from. If the page holds another one, that one is
    /// kept as a conflict copy first.
    #[serde(default)]
    pub base: StoryCalendar,
}

impl Call for SetCalendar {
    const NAME: &'static str = "calendar.set";
    type Reply = CalendarView;
}

/// Puts another version of the calendar in use: only ever the writer's explicit choice.
/// The calendar it replaces is kept as another version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UseCalendar {
    /// The page of that other version.
    pub page: PageId,
}

impl Call for UseCalendar {
    const NAME: &'static str = "calendar.use";
    type Reply = CalendarView;
}

/// One dated page on the timeline.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEntry {
    /// The page.
    pub page: PageSummary,
    /// Its date.
    pub date: StoryDate,
    /// How the date reads in the calendar.
    pub when: String,
    /// Days from the entry before (its start) to this one's start; `None` for the first.
    pub gap: Option<i64>,
}

/// Manuscript pages in story order, then scenes without a date.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Timeline {
    /// Dated manuscript pages, by date, then time of day, then binder order.
    pub dated: Vec<TimelineEntry>,
    /// Scenes without a date, in binder order.
    pub undated: Vec<PageSummary>,
}

/// Asks for the timeline (trashed pages excluded).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetTimeline;

impl Call for GetTimeline {
    const NAME: &'static str = "timeline.list";
    type Reply = Timeline;
}

/// A page next to the one in the lens, in story time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Neighbor {
    /// The page.
    pub page: PageSummary,
    /// How its date reads.
    pub when: String,
    /// Days between the two starts, never negative.
    pub days: i64,
}

/// A dated page (such as a character) linked from the page in the lens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgeAt {
    /// The linked page.
    pub page: PageSummary,
    /// Its age then, in plain words: "31 years", "12 days", "not born yet".
    pub age: String,
}

/// What surrounds one page in story time.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lens {
    /// How the page's own date reads; `None` if it has none (then nothing else is set).
    pub when: Option<String>,
    /// The dated manuscript page just before it on the timeline.
    pub previous: Option<Neighbor>,
    /// The one just after it.
    pub next: Option<Neighbor>,
    /// Ages of the dated pages it links to, at its start.
    pub ages: Vec<AgeAt>,
}

/// Asks for the lens around a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetLens {
    /// The page.
    pub id: PageId,
}

impl Call for GetLens {
    const NAME: &'static str = "timeline.lens";
    type Reply = Lens;
}
