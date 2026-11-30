# Add a call

A call is one thing the UI asks the backend for: a struct in `wa-api`, answered by
`wa-workspace` (content) or `wa-app` (vault, sync, settings, files). Example below:
`page.duplicate`, answering the new page's id.

```mermaid
flowchart LR
    A["1. wa-api: struct + impl Call"] --> B{"Who answers?"}
    B -- "pages, search, history, inbox, progress" --> C["2a. wa-workspace: handler + dispatch arm"]
    B -- "vault, sync, settings, folders" --> D["2b. wa-app: answers before the workspace"]
    C --> E["3. wa-ui: typed client"]
    D --> E
    E --> F["4. JSON test + cargo xtask quick"]
```

## Steps

1. **Define it** in the right family file of `crates/api/src` (≤ 250 lines; split if needed):

   ```rust
   /// Copies a page right after itself.
   #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
   pub struct DuplicatePage {
       /// The page to copy.
       pub id: PageId,
   }

   impl Call for DuplicatePage {
       const NAME: &'static str = "page.duplicate";
       type Reply = PageId;
   }
   ```

   Re-export it in `lib.rs`. A `NAME` is never reused for another shape: change = new name.
2. **Handle it** (content calls) in `crates/workspace`:
   - a free function in `src/calls/<family>.rs`; readers take `&State`, writers take
     `&mut Ctx<'_>` and save with `cx.put_page(page)?` (store first, then memory, index,
     backlinks and titles);
   - one arm in `src/dispatch.rs`:
     `DuplicatePage::NAME => run(request, |c: DuplicatePage| organize::duplicate(cx, c.id)),`
   - `ApiError::NotFound` for unknown ids, `invalid("fixed message")` for broken rules.
     Never put a title or any writing in an error.

   Vault, sync and settings calls are answered in `crates/app` before it calls `handle`.
3. **Use it from the UI** through the typed backend client in `crates/ui`. The browser demo
   runs this same workspace, so it gets the call for free.
4. **Test it** in `crates/workspace/src/tests/<family>.rs` with the `call`/`ok` helpers:
   JSON in, JSON out, plus `ws.store().writes` to check one file per changed page.
   If it changes the tree, `tests/props.rs` must still pass. Run `cargo xtask quick`.
5. **Document it** in the family table of `crates/api/AGENTS.md`.

## Checklist

| Check | Why |
|---|---|
| Reply is plain data, no passphrase | Replies cross the bridge to the WebView |
| Store written before memory changes | A failed write must leave memory as it was |
| One file per changed page or device | Sync and "one writer per file" |
| Handler ≤ 50 lines, file ≤ 250 | Clippy and `cargo xtask sizes` fail otherwise |
