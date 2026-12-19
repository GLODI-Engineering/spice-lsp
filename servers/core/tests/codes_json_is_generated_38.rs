//! `docs/contract/codes.json` is generated from this crate's own mapping, and lists nothing else
//! (spice-lsp#38).
//!
//! `gsim-core` and `general-simulator` each publish the codes they raise, generated from their own
//! source, and `gsim-core/docs/contract/codes.json` states the rule for all of them: "The
//! vocabulary is their union, and no code is in two files." This crate's share of that union is
//! generated here.
//!
//! Hand-writing it is the thing being prevented. `.agents/skills/write-a-gate/SKILL.md` rule 1 is
//! blunt about it -- `omni-schematics` hand-listed 32 block types of which 21 did not exist -- and
//! a catalogue of diagnostics would go the same way at the first code added.
//!
//! **This test is the generator.** It reads [`Code::ALL`] for the list, each code's own
//! [`Code::stage`] and [`Code::severity`] for its classification, and the variants' doc comments
//! in `servers/core/src/diagnostic.rs` for their summaries. It renders the file and fails when the
//! committed bytes differ. To regenerate:
//!
//! ```text
//! SPICE_LSP_REGENERATE_CODES=1 cargo test -p general-spice-core --test codes_json_is_generated_38
//! ```
//!
//! The summaries come from the doc comments rather than a table here because a table here would be
//! the second source of truth rule 1 forbids: the sentence a reader of the enum sees and the
//! sentence the catalogue publishes are then the same sentence by construction, and a variant
//! documented with nothing fails this test rather than publishing an empty summary.
//!
//! `Code::ALL`'s own completeness is not this test's job -- `diagnostic.rs`'s
//! `all_lists_every_variant` matches exhaustively, so a variant missing from `ALL` does not
//! compile. What this adds is the other half: a code the enum declares is a code the published
//! file declares, with the same stage and severity, and the reverse.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use general_spice_core::diagnostic::Code;

/// Bumped by the rule `gsim-core`'s file states: a code added leaves it unchanged, a code removed
/// or respelled bumps it. 1 since the file's first commit.
const SCHEMA_VERSION: u32 = 1;

const REGENERATE: &str = "SPICE_LSP_REGENERATE_CODES";

/// Where the enum lives, as the published file reports it and as this test reads it.
const SOURCE: &str = "servers/core/src/diagnostic.rs (Code)";

fn repo_root() -> PathBuf {
    // `CARGO_MANIFEST_DIR` is `servers/core`; the published file is two levels up. Named rather
    // than discovered, so running the test from elsewhere cannot write the file somewhere else.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("servers/core sits two levels below the repository root")
        .to_path_buf()
}

/// Every `Code` variant's doc comment, by variant name, read from the enum's own source.
///
/// A line-walk rather than a regex: the crate has no dependencies, and the shape being read is
/// `/// ...` lines followed by `    VariantName,` between `pub enum Code {` and its closing brace.
fn summaries(source: &str) -> BTreeMap<String, String> {
    let mut found = BTreeMap::new();
    let mut doc: Vec<String> = Vec::new();
    let mut inside = false;
    for line in source.lines() {
        if line.starts_with("pub enum Code {") {
            inside = true;
            continue;
        }
        if !inside {
            continue;
        }
        if line == "}" {
            break;
        }
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("/// ") {
            doc.push(rest.trim().to_string());
        } else if trimmed == "///" {
            doc.push(String::new());
        } else if let Some(name) = trimmed.strip_suffix(',') {
            if !name.is_empty()
                && name.chars().next().is_some_and(char::is_uppercase)
                && name.chars().all(|c| c.is_alphanumeric())
            {
                // Only the first paragraph: the rest of a doc comment is for a reader of the
                // enum, and a catalogue entry is one sentence.
                let first: Vec<String> =
                    doc.iter().take_while(|l| !l.is_empty()).cloned().collect();
                found.insert(name.to_string(), first.join(" "));
            }
            doc.clear();
        } else if !trimmed.is_empty() && !trimmed.starts_with("//") {
            doc.clear();
        }
    }
    found
}

/// JSON, by hand, because the crate has no dependencies and this is the only place that needs it.
/// Only the two characters a doc comment can hold that JSON cannot take raw.
fn quote(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const COMMENT: &[&str] = &[
    "The diagnostic codes general-spice-core raises, and only those.",
    "",
    "Generated, never edited by hand: servers/core/tests/codes_json_is_generated_38.rs derives",
    "every entry from the Code enum in servers/core/src/diagnostic.rs -- the list from Code::ALL,",
    "the stage and severity from the enum's own mapping, the summary from each variant's doc",
    "comment -- and fails when this file differs. Regenerate with",
    "  SPICE_LSP_REGENERATE_CODES=1 cargo test -p general-spice-core --test codes_json_is_generated_38",
    "",
    "Each producer publishes the codes it raises, generated from its own code; gsim-core's are in",
    "its docs/contract/codes.json and the engine's in general-simulator's docs/contract/. The",
    "vocabulary is their union, and no code is in two files.",
    "",
    "schema_version follows the rule gsim-core's file states: a code added leaves it unchanged; a",
    "code removed or respelled bumps it.",
    "",
    "A code here is not a promise that some input reaches it. tests/diagnostic_codes.rs sorts all",
    "of them into the ones a test provokes, the ones that need a filesystem harness, and the two",
    "defensive guards no netlist reaches, and says which is which.",
];

fn render(summaries: &BTreeMap<String, String>) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"schema_version\": {SCHEMA_VERSION},\n"));
    out.push_str("  \"producer\": \"general-spice-core\",\n");
    out.push_str("  \"comment\": [\n");
    for (i, line) in COMMENT.iter().enumerate() {
        let comma = if i + 1 < COMMENT.len() { "," } else { "" };
        out.push_str(&format!("    {}{comma}\n", quote(line)));
    }
    out.push_str("  ],\n");

    out.push_str("  \"codes\": {\n");
    let ordered: BTreeMap<&str, &Code> = Code::ALL.iter().map(|c| (c.as_str(), c)).collect();
    for (i, (name, code)) in ordered.iter().enumerate() {
        let variant = format!("{code:?}");
        let summary = summaries
            .get(&variant)
            .unwrap_or_else(|| panic!("{variant} has no doc comment to publish as its summary"));
        let comma = if i + 1 < ordered.len() { "," } else { "" };
        out.push_str(&format!(
            "    {}: {{ \"severity\": {}, \"stage\": {}, \"summary\": {} }}{comma}\n",
            quote(name),
            quote(code.severity().as_str()),
            quote(code.stage().as_str()),
            quote(summary),
        ));
    }
    out.push_str("  },\n");

    out.push_str("  \"stages\": {\n");
    let mut by_stage: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for code in Code::ALL {
        by_stage
            .entry(code.stage().as_str())
            .or_default()
            .push(code.as_str());
    }
    for (i, (stage, mut codes)) in by_stage.clone().into_iter().enumerate() {
        codes.sort_unstable();
        let comma = if i + 1 < by_stage.len() { "," } else { "" };
        out.push_str(&format!("    {}: {{\n", quote(stage)));
        out.push_str("      \"codes\": [\n");
        for (j, code) in codes.iter().enumerate() {
            let inner = if j + 1 < codes.len() { "," } else { "" };
            out.push_str(&format!("        {}{inner}\n", quote(code)));
        }
        out.push_str("      ],\n");
        out.push_str(&format!("      \"source\": {}\n", quote(SOURCE)));
        out.push_str(&format!("    }}{comma}\n"));
    }
    out.push_str("  }\n");
    out.push_str("}\n");
    out
}

#[test]
fn codes_json_matches_the_enum_that_declares_the_codes() {
    let root = repo_root();
    let enum_source = std::fs::read_to_string(root.join("servers/core/src/diagnostic.rs"))
        .expect("the enum's own source is in the repository");
    let summaries = summaries(&enum_source);

    // Vacuity, both ways: a walk that found no variants, or an enum with no codes, would render a
    // file that matches nothing and passes. `write-a-gate`: "If it found nothing to check, that is
    // a failure."
    assert!(
        !Code::ALL.is_empty(),
        "there are no codes to publish, so this gate checked nothing"
    );
    assert_eq!(
        summaries.len(),
        Code::ALL.len(),
        "read {} doc comments for {} codes -- the enum's shape changed and this walk no longer \
         reads it\nhint: the walk expects `/// ...` lines above `    VariantName,` inside \
         `pub enum Code {{`",
        summaries.len(),
        Code::ALL.len(),
    );
    for code in Code::ALL {
        let variant = format!("{code:?}");
        let summary = summaries
            .get(&variant)
            .unwrap_or_else(|| panic!("{variant} is in Code::ALL and not in the enum's source"));
        assert!(
            !summary.is_empty(),
            "{variant} has an empty summary, so the catalogue would publish nothing for {code}\
             \nhint: give the variant a doc comment; it is what the catalogue publishes"
        );
    }

    let rendered = render(&summaries);
    let path = root.join("docs/contract/codes.json");

    if std::env::var_os(REGENERATE).is_some() {
        std::fs::write(&path, &rendered).expect("docs/contract is in the repository");
        return;
    }

    let committed = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "docs/contract/codes.json is not readable ({error}), and it is published\
             \nhint: regenerate it with {REGENERATE}=1 cargo test -p general-spice-core --test \
             codes_json_is_generated_38"
        )
    });

    if committed != rendered {
        let first_difference = committed
            .lines()
            .zip(rendered.lines())
            .position(|(a, b)| a != b)
            .map_or_else(
                || {
                    format!(
                        "line {} (one file is longer)",
                        committed.lines().count() + 1
                    )
                },
                |line| {
                    format!(
                        "line {}\n  committed: {}\n  generated: {}",
                        line + 1,
                        committed.lines().nth(line).unwrap_or(""),
                        rendered.lines().nth(line).unwrap_or(""),
                    )
                },
            );
        panic!(
            "docs/contract/codes.json and the Code enum disagree, first at {first_difference}\
             \nhint: regenerate it with {REGENERATE}=1 cargo test -p general-spice-core --test \
             codes_json_is_generated_38"
        );
    }
}
