use wa_api::MarkSpan;
use wa_domain::{LinkTarget, MarkId, MarkKind, PageId};

use super::text::{Block, BlockKind, blocks};

fn none(_: &LinkTarget) -> Option<String> {
    None
}

/// The shown text of each block.
fn shown(blocks: &[Block]) -> Vec<String> {
    blocks
        .iter()
        .map(|block| {
            block
                .pieces
                .iter()
                .map(|piece| piece.text.as_str())
                .collect()
        })
        .collect()
}

#[test]
fn lines_become_blocks_without_markup() {
    let body = "# Night\n\nShe *ran*, **fast**.\n%%a note%%\n* * *\nsnake_case_word stays";
    let found = blocks(body, &[], &none);
    let kinds: Vec<BlockKind> = found.iter().map(|block| block.kind).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Heading(1),
            BlockKind::Para,
            BlockKind::Break,
            BlockKind::Para
        ]
    );
    assert_eq!(
        shown(&found),
        ["Night", "She ran, fast.", "", "snake_case_word stays"]
    );
    let ran = &found[1].pieces[1];
    assert!(ran.look.italic && !ran.look.bold, "italic");
    assert_eq!(
        body.get(ran.at..ran.at + ran.len),
        Some("ran"),
        "tied to its bytes"
    );
}

#[test]
fn every_shown_piece_is_its_bytes_except_links() {
    let id = PageId::from_bytes([1; 16]);
    let body = format!("Zoë met [[@{id}]] and [[Ann|her]] by *the é sea*.");
    let title = |target: &LinkTarget| match target {
        LinkTarget::Page(_) => Some("Bob".to_owned()),
        LinkTarget::Title(_) => None,
    };
    let found = blocks(&body, &[], &title);
    assert_eq!(shown(&found), ["Zoë met Bob and her by the é sea."]);
    for piece in &found[0].pieces {
        let bytes = body.get(piece.at..piece.at + piece.len).unwrap();
        if piece.atomic {
            assert!(
                bytes.starts_with("[[") && bytes.ends_with("]]"),
                "a whole link"
            );
        } else {
            assert_eq!(bytes, piece.text, "verbatim");
        }
    }
}

#[test]
fn marks_split_pieces_and_tag_them() {
    let body = "The rain fell on the harbour.";
    let id = MarkId::from_bytes([2; 16]);
    let span = MarkSpan {
        id,
        kind: MarkKind::Cut,
        note: String::new(),
        from: 4,
        to: 13,
    };
    let found = blocks(body, &[span], &none);
    let texts: Vec<(&str, bool)> = found[0]
        .pieces
        .iter()
        .map(|piece| (piece.text.as_str(), piece.mark.is_some()))
        .collect();
    assert_eq!(
        texts,
        [
            ("The ", false),
            ("rain fell", true),
            (" on the harbour.", false)
        ]
    );
}

#[test]
fn unpaired_markers_stay_as_typed() {
    let found = blocks("2 * 3 = 6 and a_b", &[], &none);
    assert_eq!(shown(&found), ["2 * 3 = 6 and a_b"]);
}
