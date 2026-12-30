use potoo_portugol_interpreter::{SourceRegionKind, editor_regions};

#[test]
fn reports_unicode_ranges_and_unfinished_regions_after_invalid_text() {
    let source = "🦀 \"ação\" // comentário\r\n\"aberto";
    let chars = source.chars().collect::<Vec<_>>();
    let regions = editor_regions(source, &|| false).expect("not cancelled");
    let found = regions
        .iter()
        .map(|region| {
            (
                chars[region.range.clone()].iter().collect::<String>(),
                region.kind,
                region.closed,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(found.len(), 3);
    assert_eq!(
        found[0],
        ("\"ação\"".to_owned(), SourceRegionKind::Literal, true)
    );
    assert_eq!(found[1].1, SourceRegionKind::Comment);
    assert!(!found[1].2);
    assert!(found[1].0.starts_with("// comentário"));
    assert_eq!(
        found[2],
        ("\"aberto".to_owned(), SourceRegionKind::Literal, false)
    );
}

#[test]
fn cancellation_interrupts_long_regions() {
    let count = std::cell::Cell::new(0);
    let source = format!("\"{}", "a".repeat(100_000));
    let cancelled = || {
        count.set(count.get() + 1);
        count.get() > 30
    };
    assert!(editor_regions(&source, &cancelled).is_none());
    assert!(editor_regions("", &|| true).is_none());
}

#[test]
fn tracks_closed_and_unclosed_block_comments() {
    let source = "/* ação */ \"// literal\" /* aberto";
    let chars = source.chars().collect::<Vec<_>>();
    let regions = editor_regions(source, &|| false).unwrap();
    let found = regions
        .iter()
        .map(|region| {
            (
                chars[region.range.clone()].iter().collect::<String>(),
                region.kind,
                region.closed,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        found,
        [
            ("/* ação */".to_owned(), SourceRegionKind::Comment, true),
            ("\"// literal\"".to_owned(), SourceRegionKind::Literal, true),
            ("/* aberto".to_owned(), SourceRegionKind::Comment, false),
        ]
    );
}

#[test]
fn invalid_escape_does_not_turn_literal_contents_into_comments() {
    let source = r#""bad\uX // inside" // outside"#;
    let regions = editor_regions(source, &|| false).unwrap();
    assert_eq!(regions.len(), 2);
    assert_eq!(regions[0].kind, SourceRegionKind::Literal);
    assert!(regions[0].closed);
    assert_eq!(regions[1].kind, SourceRegionKind::Comment);
    assert!(!regions[1].closed);
}

#[test]
fn distinguishes_unclosed_blocks_from_line_comments_and_literals() {
    use potoo_portugol_interpreter::editor_unclosed_block_comment_on_line;
    for (source, line, expected) in [
        ("// comentário", 1, false),
        ("/* comentário */", 1, false),
        ("escreva \"/*\"\n/* aberto", 2, true),
        ("/* aberto\ncontinuação", 1, true),
        ("/* aberto\ncontinuação", 2, false),
    ] {
        assert_eq!(
            editor_unclosed_block_comment_on_line(source, line),
            expected,
            "{source:?}"
        );
    }
}
