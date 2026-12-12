use ra_ap_rustc_lexer::{TokenKind, tokenize};
use std::{fs, path::Path};

const REVIEWED: &[(&str, &str)] = &[
    (
        "src/log.rs",
        "// A truncated log can grow past the old offset between polls.",
    ),
    (
        "src/feed.rs",
        "// The history endpoint can lag behind a direct match lookup.",
    ),
    (
        "src/feed.rs",
        "// Deadlock API limits Steam fallback to 3 requests per hour per IP.",
    ),
];

#[test]
fn no_comments() {
    let mut violations = Vec::new();
    scan(Path::new("src"), &mut violations);
    violations.sort();
    assert!(
        violations.is_empty(),
        "Remove these comments. Express the intent in names or tests instead:\n{}",
        violations.join("\n")
    );
}

fn scan(dir: &Path, violations: &mut Vec<String>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        if entry.file_type().unwrap().is_dir() {
            scan(&path, violations);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            let source = fs::read_to_string(&path).unwrap();
            for line in offending_lines(&path, &source) {
                violations.push(format!("{}:{line}", path.display()));
            }
        }
    }
}

fn offending_lines(path: &Path, mut source: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    let mut line = 1;
    let mut header = true;
    for token in tokenize(source) {
        let (text, rest) = source.split_at(token.len as usize);
        source = rest;
        match token.kind {
            TokenKind::LineComment { doc_style: None }
            | TokenKind::BlockComment {
                doc_style: None, ..
            } => {
                let comment = text.trim_end_matches('\r');
                let body = comment[2..]
                    .strip_suffix("*/")
                    .unwrap_or(&comment[2..])
                    .trim();
                let reviewed = REVIEWED
                    .iter()
                    .any(|&(file, note)| path == Path::new(file) && comment == note);
                if !(reviewed
                    || header && legal_header(body)
                    || body.split_whitespace().any(reference_link))
                {
                    lines.push(line);
                }
            }
            TokenKind::Whitespace => {}
            _ => header = false,
        }
        line += text.matches('\n').count();
    }
    lines
}

fn legal_header(body: &str) -> bool {
    let body = body.trim_start_matches('*').trim_start();
    [
        "Copyright ",
        "SPDX-License-Identifier:",
        "SPDX-FileCopyrightText:",
        "Licensed under ",
    ]
    .iter()
    .any(|prefix| body.starts_with(prefix))
}

fn reference_link(word: &str) -> bool {
    let Some(url) = word
        .trim_start_matches(['<', '('])
        .strip_prefix("https://")
        .or_else(|| word.strip_prefix("http://"))
    else {
        return false;
    };
    [
        "/issues/",
        "/rfc/rfc",
        "/doc/html/rfc",
        "/rfcs/text/",
        "/rfcs/blob/master/text/",
    ]
    .iter()
    .any(|marker| {
        url.split_once(marker).is_some_and(|(host, id)| {
            !host.is_empty() && id.starts_with(|c: char| c.is_ascii_digit())
        })
    })
}

#[test]
fn ignores_literals_and_docs_but_reports_each_ordinary_comment() {
    let source = r##"//! module
/// item
/** docs */
fn f() {
    let s = r#"// not a comment
    /* still a string */"#; // first
    /* second
       /* nested */ */ let x = "https://example.com"; // third
    //// not a doc
}"##;
    assert_eq!(offending_lines(Path::new("src/f.rs"), source), [6, 7, 8, 9]);
}

#[test]
fn allows_legal_headers_and_reference_links_only() {
    let source = "// Copyright 2026 Deadlock Lab
/* SPDX-License-Identifier: MIT */
fn f() {}
// See https://github.com/org/repo/issues/123
/* https://www.rfc-editor.org/rfc/rfc9110.html */
// https://example.com/issues/open
// Copyright is not a header here
// TODO: cite an RFC";
    assert_eq!(offending_lines(Path::new("src/f.rs"), source), [6, 7, 8]);
}

#[test]
fn reviewed_comments_require_both_path_and_text() {
    for &(file, note) in REVIEWED {
        assert!(offending_lines(Path::new(file), note).is_empty());
        assert_eq!(offending_lines(Path::new("src/other.rs"), note), [1]);
        assert_eq!(
            offending_lines(Path::new(file), &format!("{note} edited")),
            [1]
        );
    }
}
