//! Every visual value comes from a named token, read through the [`crate::look::Look`] in force, as every word
//! comes through `words::get`. This test reads the source and fails on a colour or a size written in it.
//!
//! `look/` is exempt: it is where the tokens are read and turned into gpui values. So is test code, whose
//! fixtures draw nothing a person sees, and this file, which names what it looks for.

use std::path::{Path, PathBuf};

/// gpui's own colours.
const COLOURS: [&str; 10] = ["hsla(", "rgb(", "rgba(", "red()", "blue()", "green()", "yellow()", "black()", "white()", "opaque_grey("];

/// gpui's fixed scales, each a size, a radius, a weight or a shadow chosen in code.
const FIXED: [&str; 18] = [
    ".text_xs(", ".text_sm(", ".text_base(", ".text_lg(", ".text_xl(", ".text_2xl(", ".text_3xl(", ".rounded_xs(", ".rounded_sm(", ".rounded_md(", ".rounded_lg(",
    ".rounded_xl(", ".rounded_full(", ".shadow_sm(", ".shadow_md(", ".shadow_lg(", ".font_bold(", "FontWeight::",
];

/// gpui's spacing and size steps, which take their number in the name: `.p_4()`. `_0` is no value at all.
const STEPPED: [&str; 31] = [
    ".p_", ".px_", ".py_", ".pt_", ".pb_", ".pl_", ".pr_", ".m_", ".mx_", ".my_", ".mt_", ".mb_", ".ml_", ".mr_", ".gap_", ".gap_x_", ".gap_y_", ".w_", ".h_",
    ".size_", ".min_w_", ".min_h_", ".max_w_", ".max_h_", ".border_", ".top_", ".bottom_", ".left_", ".right_", ".inset_", ".border_r_",
];

/// Lengths written as numbers.
const LENGTHS: [&str; 2] = ["px(", "rems("];

fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).expect("the source folder reads").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            found.push(path);
        }
    }
}

/// What on one line is a literal colour or size, by the pattern that found it.
fn literals(line: &str) -> Vec<&'static str> {
    let code = line.split("//").next().unwrap_or_default();
    let mut found = Vec::new();
    let after = |at: usize, pattern: &str| code[at + pattern.len()..].to_string();
    let before_is_word = |at: usize| code[..at].chars().last().is_some_and(|ch| ch.is_alphanumeric() || ch == '_');
    for pattern in COLOURS {
        if code.match_indices(pattern).any(|(at, _)| !before_is_word(at)) {
            found.push(pattern);
        }
    }
    for pattern in FIXED {
        if code.contains(pattern) {
            found.push(pattern);
        }
    }
    for pattern in STEPPED {
        let stepped = code.match_indices(pattern).any(|(at, _)| {
            let step: String = after(at, pattern).chars().take_while(|ch| *ch != '(').collect();
            step.starts_with(|ch: char| ch.is_ascii_digit()) && step != "0"
        });
        if stepped {
            found.push(pattern);
        }
    }
    for pattern in LENGTHS {
        let numbered = code.match_indices(pattern).any(|(at, _)| {
            !before_is_word(at) && after(at, pattern).trim_start_matches('-').starts_with(|ch: char| ch.is_ascii_digit() || ch == '.')
        });
        if numbered {
            found.push(pattern);
        }
    }
    // A hex colour in a string: `"#4A9EDB"`.
    let hex = code.match_indices("\"#").any(|(at, _)| {
        let digits: String = code[at + 2..].chars().take_while(char::is_ascii_hexdigit).collect();
        matches!(digits.len(), 3 | 4 | 6 | 8) && code[at + 2 + digits.len()..].starts_with('"')
    });
    if hex {
        found.push("\"#hex\"");
    }
    found
}

#[test]
fn no_colour_or_size_is_written_outside_the_tokens() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for source in ["src", "home/src", "ui/src"] {
        sources(&root.join(source), &mut files);
    }
    let mut written = Vec::new();
    for path in files {
        let shown = path.strip_prefix(&root).unwrap_or(&path).display().to_string();
        // A `tests.rs` is a test module of its own, compiled only for tests.
        if shown.starts_with("src/look") || shown == "ui/src/tokens.rs" || shown == "src/no_literals.rs" || path.file_name().is_some_and(|name| name == "tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).expect("a source file reads");
        for (n, line) in text.lines().enumerate().take_while(|(_, line)| line.trim() != "#[cfg(test)]") {
            for pattern in literals(line) {
                written.push(format!("{shown}:{} {pattern}", n + 1));
            }
        }
    }
    assert!(written.is_empty(), "written in code, not read from a token: {written:?}");
}

#[test]
fn the_scan_finds_each_kind_of_literal() {
    assert_eq!(literals("div().bg(gpui::hsla(0.5, 0.5, 0.5, 1.))"), ["hsla("]);
    assert_eq!(literals("div().w(px(12.))"), ["px("]);
    assert_eq!(literals("div().p_4().text_sm()"), [".text_sm(", ".p_"]);
    assert_eq!(literals("let ink = \"#4A9EDB\";"), ["\"#hex\""]);
    assert!(literals("div().h_0().top_0().px(look.length(token::SPACE_3)).border_color(ink)").is_empty());
    assert!(literals("// a comment may say px(12.)").is_empty());
}
