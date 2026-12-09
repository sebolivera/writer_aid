# ADR 0017: Story dates on a custom calendar

- **Status:** accepted (2026-12-08), for backlog item WB-27
- **Context:** The writer works in an invented world: months with their own names and
  lengths, a week of named days, years such as "Year 312 of the Tide". Scenes need a place
  in story time for a timeline, and characters a birth and a death. The calendar may change
  while the book is written, and two devices may edit it at once.
- **Decision:**
  - **A date is a day number.** `PageMeta.story_date` (optional) holds `start` and an
    optional `end`, each `{"day": i64, "time": "…"}`. Day 0 is the first day of the
    calendar's first year. `time` is what the writer typed: a part of the day (dawn,
    morning, noon, evening, night…) or `HH:MM`, sorted by the clock; any other words sort
    with the untimed. A date is only ever *shown* through the calendar, so changing the
    calendar changes how dates read, never which day they are.
  - **The calendar is a page.** One page of kind `calendar` holds `meta.calendar`:
    `months` (name, days), `weekdays`, `first_year`, `year_format` (`#` is the number).
    Without months, a date reads "Day N". A calendar that breaks a limit (a month of 0
    days, over 100 months) is refused on save, and read as plain days if it arrives.
  - **Two devices:** the calendar page is an ordinary page, so it has lineage
    ([ADR 0013](0013-page-lineage.md)): edits on two devices give a conflict copy, never a
    silent loss. `calendar.set` also carries the calendar it was edited from; if the page
    holds another one, that one is kept as a copy first.
  - **The calendar in use never changes on its own.** It is the live calendar page that is
    not another version (tag `conflict`), the oldest `created` first, then the lowest id:
    the same on every device, and a newer arrival never wins. Imported calendar pages and
    a calendar page restored while another could be in use are tagged as other versions.
    With only other versions live, none is in use (plain days) and none is promoted. Only
    `calendar.use`, the writer's choice, switches it, and it keeps the replaced calendar
    on the chosen version's page. Limit: two devices that each create the first calendar
    offline settle on the older one, so the newer device switches once, and shows the other.
  - **Additive** ([ADR 0014](0014-vault-format-2.md)): two optional keys of `PageMeta` and
    two new structs with `extra`. No new format, no new folder, no new file. The kind key
    `calendar` is forever. The plain-text backup writes both keys among the metadata's
    unknown keys (`writer-aid: {"meta": …}`), where 0.3.0 already keeps them.
- **0.3.0 against `format-2-c`:** the code of `ce87fcf` was built outside the repository
  and given `format-2-c` (a dated page, a dated character, a calendar page, unknown keys in
  each) with three scratch tests. It understood all 18 page records; it refused only the
  snapshot marker that `format-2-c` inherits from `format-2-b`, as
  [ADR 0016](0016-snapshot-tombstones.md) says. After a details save and a text edit of the
  dated page and a text edit of the calendar page, both still held their `story_date` or
  `calendar` exactly (unknown keys inside too); every other page record and the marker were
  unchanged. Joined from a folder place, it changed none of the 24 files. Its wiki listed
  the calendar page under a group `calendar`. So 0.3.0 keeps story dates and the calendar,
  and never deletes or overwrites them.
- **Consequences:**
  - 0.3.0 lists the calendar page in its wiki, titled "Story calendar", whose text asks to
    keep it. Trashing it there shows plain days until it is restored; purging it there
    loses the calendar, never a date.
  - An imported backup can bring a second calendar page: it shows as another version.
  - Derived data (timeline order, gaps, ages, the lens) is never stored.
- **Alternatives:** a date as calendar fields (year, month, day: corrupted by any change to
  the months); the calendar in each device file (one writer each, but whose wins?); a new
  file kind (needs a new folder layout older builds would ignore or refuse).
