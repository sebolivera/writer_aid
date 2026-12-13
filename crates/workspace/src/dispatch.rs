//! Routes a request to the handler of its call, by [`Call::NAME`].

use serde_json::Value;
use wa_api::{
    AddMark, AddWord, AllRelations, AllTitles, ApiError, Appearances, Binder, Call, Capture,
    ClearDictionary, CompileManuscript, Continuity, CreatePage, DeleteMark, EditMark, ExportBackup,
    ExportMarkdown, FileCapture, FreezeDraft, GetBridge, GetCalendar, GetDictionary, GetLens,
    GetPage, GetTimeline, HarvestNames, ImportFiles, LinkMentions, ListDevices, ListInbox,
    ListMarks, ListRelations, ListSnapshots, LockOthers, LooseEnds, MovePage, PageMarks, PeekPage,
    PurgePage, ReadPages, RefreshPage, RemoveRelation, Request, RestorePage, RestoreSnapshot,
    SaveBody, SaveMeta, SaveRelation, SearchText, SearchTitles, SetBridge, SetCalendar,
    SetLastOpen, SetMarkDone, TakeSnapshot, TrashPage, UseCalendar, WeekStats, Wiki, WordTotal,
    decode_args, encode_reply,
};

use crate::calls::{
    backup, continuity, dictionary, find, history, inbox, marks, mentions, names, organize, pages,
    peek, progress, reading, relations, story,
};
use crate::ctx::Ctx;
use crate::devices;
use crate::tree;

/// Answers `request`; calls the app handles itself are [`ApiError::UnknownCall`].
pub(crate) fn handle(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        Binder::NAME => run(request, |Binder| Ok(tree::binder(cx.state))),
        Wiki::NAME => run(request, |Wiki| Ok(pages::wiki(cx.state))),
        GetPage::NAME => run(request, |c: GetPage| pages::get(cx.state, c.id)),
        CreatePage::NAME => run(request, |c: CreatePage| pages::create(cx, &c)),
        RefreshPage::NAME => run(request, |c: RefreshPage| pages::get(cx.state, c.id)),
        SaveBody::NAME => run(request, |c: SaveBody| pages::save_body(cx, c)),
        SaveMeta::NAME => run(request, |c: SaveMeta| pages::save_meta(cx, c)),
        MovePage::NAME => run(request, |c: MovePage| organize::move_page(cx, &c)),
        TrashPage::NAME => run(request, |c: TrashPage| organize::trash(cx, c.id)),
        RestorePage::NAME => run(request, |c: RestorePage| organize::restore(cx, c.id)),
        PurgePage::NAME => run(request, |c: PurgePage| organize::purge(cx, c.id)),
        AllTitles::NAME => run(request, |AllTitles| Ok(organize::titles(cx.state))),
        PeekPage::NAME => run(request, |c: PeekPage| peek::peek(cx.state, c.id)),
        SearchTitles::NAME => run(request, |c: SearchTitles| Ok(find::titles(cx.state, &c))),
        SearchText::NAME => run(request, |c: SearchText| Ok(find::text(cx.state, &c))),
        LooseEnds::NAME => run(request, |LooseEnds| Ok(find::loose_ends(cx.state))),
        Capture::NAME => run(request, |c: Capture| inbox::capture(cx, c.text)),
        ListInbox::NAME => run(request, |ListInbox| Ok(inbox::list(cx.state))),
        FileCapture::NAME => run(request, |c: FileCapture| inbox::file(cx, &c)),
        TakeSnapshot::NAME => run(request, |c: TakeSnapshot| history::take(cx, c.id, c.label)),
        ListSnapshots::NAME => run(request, |c: ListSnapshots| history::list(cx.state, c.id)),
        RestoreSnapshot::NAME => run(request, |c: RestoreSnapshot| {
            history::restore(cx, c.snapshot)
        }),
        FreezeDraft::NAME => run(request, |c: FreezeDraft| history::freeze(cx, &c.label)),
        WeekStats::NAME => run(request, |c: WeekStats| {
            Ok(progress::week(cx, c.utc_offset_minutes))
        }),
        WordTotal::NAME => run(request, |WordTotal| Ok(progress::words(cx.state))),
        GetBridge::NAME => run(request, |GetBridge| Ok(progress::bridge(cx.state))),
        SetBridge::NAME => run(request, |c: SetBridge| {
            progress::set_bridge(cx, c.text, c.page)
        }),
        SetLastOpen::NAME => run(request, |c: SetLastOpen| {
            progress::last_open(cx, c.page, c.cursor)
        }),
        ExportMarkdown::NAME => run(request, |ExportMarkdown| Ok(progress::markdown(cx.state))),
        CompileManuscript::NAME => run(request, |c: CompileManuscript| {
            progress::compile(cx.state, c.root)
        }),
        ExportBackup::NAME => run(request, |c: ExportBackup| {
            backup::export(cx.state, &c.scope, cx.now)
        }),
        ImportFiles::NAME => run(request, |c: ImportFiles| backup::import(cx, &c)),
        _ => story_call(cx, request),
    }
}

/// Answers the calendar, timeline and lens calls.
fn story_call(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        GetCalendar::NAME => run(request, |GetCalendar| Ok(story::get(cx.state))),
        GetDictionary::NAME => run(request, |GetDictionary| Ok(dictionary::get(cx.state))),
        AddWord::NAME => run(request, |c: AddWord| dictionary::add(cx, &c.word)),
        ClearDictionary::NAME => run(request, |ClearDictionary| dictionary::clear(cx)),
        SetCalendar::NAME => run(request, |c: SetCalendar| story::set(cx, c)),
        UseCalendar::NAME => run(request, |c: UseCalendar| story::use_version(cx, c.page)),
        GetTimeline::NAME => run(request, |GetTimeline| Ok(story::timeline(cx.state))),
        GetLens::NAME => run(request, |c: GetLens| story::lens(cx.state, c.id)),
        _ => relation_calls(cx, request),
    }
}

/// Answers the relationship calls; anything else goes on to the mention calls.
fn relation_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ListRelations::NAME => run(request, |c: ListRelations| {
            relations::list(cx.state, c.page)
        }),
        AllRelations::NAME => run(request, |AllRelations| Ok(relations::all(cx.state))),
        SaveRelation::NAME => run(request, |c: SaveRelation| relations::save(cx, c)),
        RemoveRelation::NAME => run(request, |c: RemoveRelation| relations::remove(cx, c.id)),
        _ => mentions_call(cx, request),
    }
}

/// Mentions, the name harvester and the continuity lint; anything else goes on to the mark calls.
fn mentions_call(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        Appearances::NAME => run(request, |c: Appearances| {
            mentions::appearances(cx.state, c.id)
        }),
        LinkMentions::NAME => run(request, |c: LinkMentions| mentions::link(cx, &c)),
        HarvestNames::NAME => run(request, |c: HarvestNames| Ok(names::harvest(cx.state, &c))),
        Continuity::NAME => run(request, |Continuity| Ok(continuity::list(cx.state))),
        _ => mark_calls(cx, request),
    }
}

/// Answers the reading and marking calls; any other name is unknown.
fn mark_calls(cx: &mut Ctx<'_>, request: &Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        ReadPages::NAME => run(request, |c: ReadPages| reading::pages(cx.state, c.root)),
        ListMarks::NAME => run(request, |ListMarks| Ok(reading::queue(cx.state))),
        PageMarks::NAME => run(request, |c: PageMarks| marks::spans(cx.state, c.id)),
        AddMark::NAME => run(request, |c: AddMark| marks::add(cx, &c)),
        EditMark::NAME => run(request, |c: EditMark| marks::edit(cx, &c)),
        SetMarkDone::NAME => run(request, |c: SetMarkDone| marks::done(cx, &c)),
        DeleteMark::NAME => run(request, |c: DeleteMark| marks::delete(cx, c.id)),
        ListDevices::NAME => run(request, |ListDevices| Ok(devices::list(cx.state))),
        LockOthers::NAME => run(request, |LockOthers| devices::lock_others(cx)),
        other => Err(ApiError::UnknownCall(other.to_owned())),
    }
}

/// Decodes the arguments as `C`, runs `handler`, encodes its reply.
fn run<C: Call>(
    request: &Request,
    handler: impl FnOnce(C) -> Result<C::Reply, ApiError>,
) -> Result<Value, ApiError> {
    let call = decode_args::<C>(request)?;
    encode_reply::<C>(&handler(call)?)
}
