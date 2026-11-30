# Add a page kind

A kind (scene, character, place…) is defined by a **template page**: a page of kind
`template` whose `TemplateSpec` names the kind's key, behavior, sheet fields and icon, and
whose body is the skeleton for new pages. Pages point at kinds by key, so renaming a kind
only edits its template's title. Example below: a built-in `timeline` kind.

```mermaid
flowchart TD
    K["builtin::TIMELINE = timeline"] --> T["starter template page: TemplateSpec"]
    T --> F["fields: sheet above the body"]
    T --> S["body: skeleton of new pages"]
    T --> B{"behavior"}
    B -- "manuscript" --> M["binder, draft.freeze, export.compile"]
    B -- "bible or note" --> W["wiki group, loose ends"]
    B -- "capture" --> I["inbox"]
    B -- "template" --> G["Templates group"]
```

## Steps

1. **Key** in `crates/domain/src/kind.rs`, module `builtin`:
   `pub const TIMELINE: &str = "timeline";` (a-z, 0-9 and `-`, at most 32 characters).
2. **Starter template** in `crates/domain/src/starter.rs`: add a `Starter` with the plural
   title (shown as the wiki label), behavior, a Material Symbols icon name and the skeleton
   body; add its fields in `fields()`. Update the starter tests.
3. **Fallback behavior** in `crates/workspace/src/state.rs` (`builtin_behavior`), used when a
   vault has no template for the key (older vaults, deleted templates).
4. **Export**: `crates/domain/src/export` files bible and note pages under the template
   title; for a manuscript kind, check its heading level in `export/compile.rs`.
5. **Tests**: `wiki_lists_bible_note_and_template_kinds` in `crates/workspace/src/tests/pages.rs`
   lists the wiki labels in order; the demo binder snapshot changes only for manuscript kinds
   (`INSTA_UPDATE=always cargo test -p wa-workspace --all-features --locked`, then review).
6. **Demo** (optional): add pages of the kind to `crates/workspace/fixtures/demo/demo.json`;
   link them with `[[#key]]` and `#key` field values.

## Where a kind shows up

| Behavior | Binder | Wiki | Inbox | Loose ends | `draft.freeze` |
|---|---|---|---|---|---|
| `manuscript` | yes | no | no | yes, binder order | yes |
| `bible`, `note` | no | yes, by title | no | yes | no |
| `capture` | no | no | newest first | no | no |
| `template` | no | "Templates" group | no | no | no |

New pages start from the template body; new scenes start with status "idea".

## Existing vaults

Starter templates are written only by `Workspace::create_new`. A vault made before the new
kind has no template for it: its pages get the fallback behavior and the wiki labels them
with the bare key until a template page is added.
