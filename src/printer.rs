use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::ir::Doc;

/// Fast display-width calculation.
/// ASCII strings (the common case for Ruby source) use O(1) `len()`;
/// non-ASCII falls back to the full Unicode width table.
#[inline]
fn display_width(s: &str) -> usize {
    if s.is_ascii() {
        s.len()
    } else {
        UnicodeWidthStr::width(s)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

struct PrintCommand<'a> {
    /// Indentation in number of spaces (not levels).
    indent: usize,
    mode: Mode,
    doc: &'a Doc,
}

pub fn print(doc: &Doc, config: &Config) -> String {
    let indent_width = config.indent_width;
    let line_length = config.line_length.unwrap_or(u32::MAX as usize);

    let mut out = String::new();
    let mut pos: usize = 0;
    let mut cmds: Vec<PrintCommand> = vec![PrintCommand {
        indent: 0,
        mode: Mode::Break,
        doc,
    }];

    while let Some(cmd) = cmds.pop() {
        match cmd.doc {
            Doc::Text(s) => {
                out.push_str(s);
                pos += display_width(s);
            }
            Doc::Hardline => {
                out.push('\n');
                for _ in 0..cmd.indent {
                    out.push(' ');
                }
                pos = cmd.indent;
            }
            Doc::Line => {
                if cmd.mode == Mode::Flat {
                    out.push(' ');
                    pos += 1;
                } else {
                    out.push('\n');
                    for _ in 0..cmd.indent {
                        out.push(' ');
                    }
                    pos = cmd.indent;
                }
            }
            Doc::Softline => {
                if cmd.mode == Mode::Flat {
                    // nothing
                } else {
                    out.push('\n');
                    for _ in 0..cmd.indent {
                        out.push(' ');
                    }
                    pos = cmd.indent;
                }
            }
            Doc::BreakParent => {
                // No-op at print time. Forces the enclosing Group into
                // break mode by returning > line_length in measure_flat.
            }
            Doc::IfBreak { flat, break_ } => {
                let chosen = if cmd.mode == Mode::Flat { flat } else { break_ };
                cmds.push(PrintCommand {
                    indent: cmd.indent,
                    mode: cmd.mode,
                    doc: chosen,
                });
            }
            Doc::Group(inner) => {
                let flat_len = measure_flat(inner, pos, line_length);
                let mode = if flat_len <= line_length {
                    Mode::Flat
                } else {
                    Mode::Break
                };
                cmds.push(PrintCommand {
                    indent: cmd.indent,
                    mode,
                    doc: inner,
                });
            }
            Doc::Indent(inner) => {
                cmds.push(PrintCommand {
                    indent: cmd.indent + indent_width,
                    mode: cmd.mode,
                    doc: inner,
                });
            }
            Doc::Align(col, inner) => {
                cmds.push(PrintCommand {
                    indent: *col,
                    mode: cmd.mode,
                    doc: inner,
                });
            }
            Doc::Concat(docs) => {
                for d in docs.iter().rev() {
                    cmds.push(PrintCommand {
                        indent: cmd.indent,
                        mode: cmd.mode,
                        doc: d,
                    });
                }
            }
        }
    }

    // Strip trailing whitespace from each line
    let out = out
        .split('\n')
        .map(|line| line.trim_end())
        .collect::<Vec<_>>()
        .join("\n");

    // Ensure trailing newline
    if out.ends_with('\n') {
        out
    } else {
        format!("{out}\n")
    }
}

/// Measure the width if the doc were printed entirely flat.
/// Returns a value > line_length if it doesn't fit.
fn measure_flat(doc: &Doc, start: usize, line_length: usize) -> usize {
    let mut pos = start;
    let mut stack: Vec<&Doc> = vec![doc];

    while let Some(d) = stack.pop() {
        match d {
            Doc::Text(s) => {
                pos += display_width(s);
                if pos > line_length {
                    return pos;
                }
            }
            Doc::Line => {
                pos += 1;
            }
            Doc::Softline => {
                // zero width in flat mode
            }
            Doc::Hardline | Doc::BreakParent => {
                return line_length + 1;
            }
            Doc::IfBreak { flat, .. } => {
                stack.push(flat);
            }
            Doc::Group(inner) | Doc::Indent(inner) | Doc::Align(_, inner) => {
                stack.push(inner);
            }
            Doc::Concat(docs) => {
                for d in docs.iter().rev() {
                    stack.push(d);
                }
            }
        }
    }

    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    // -----------------------------------------------------------------------
    // measure_flat unit tests
    // -----------------------------------------------------------------------

    #[test]
    fn measure_flat_text() {
        let doc = Doc::Text("hello".into());
        assert_eq!(measure_flat(&doc, 0, 120), 5);
        assert_eq!(measure_flat(&doc, 10, 120), 15);
    }

    #[test]
    fn measure_flat_line_counts_as_space() {
        let doc = Doc::Concat(vec![
            Doc::Text("a".into()),
            Doc::Line,
            Doc::Text("b".into()),
        ]);
        assert_eq!(measure_flat(&doc, 0, 120), 3); // "a" + " " + "b"
    }

    #[test]
    fn measure_flat_softline_zero_width() {
        let doc = Doc::Concat(vec![
            Doc::Text("a".into()),
            Doc::Softline,
            Doc::Text("b".into()),
        ]);
        assert_eq!(measure_flat(&doc, 0, 120), 2); // "a" + "" + "b"
    }

    #[test]
    fn measure_flat_hardline_forces_break() {
        let doc = Doc::Concat(vec![
            Doc::Text("a".into()),
            Doc::Hardline,
            Doc::Text("b".into()),
        ]);
        assert!(measure_flat(&doc, 0, 120) > 120);
    }

    #[test]
    fn measure_flat_break_parent_forces_break() {
        let doc = Doc::Concat(vec![Doc::Text("a".into()), Doc::BreakParent]);
        assert!(measure_flat(&doc, 0, 120) > 120);
    }

    #[test]
    fn measure_flat_if_break_uses_flat() {
        let doc = Doc::IfBreak {
            flat: Box::new(Doc::Text("".into())),
            break_: Box::new(Doc::Text(",".into())),
        };
        assert_eq!(measure_flat(&doc, 0, 120), 0); // flat branch is empty
    }

    #[test]
    fn measure_flat_early_exit() {
        let doc = Doc::Concat(vec![
            Doc::Text("x".repeat(50).into()),
            Doc::Text("y".repeat(50).into()),
            Doc::Text("z".repeat(50).into()), // should not be reached
        ]);
        let result = measure_flat(&doc, 0, 80);
        assert!(result > 80);
    }

    // -----------------------------------------------------------------------
    // line_length boundary tests
    // -----------------------------------------------------------------------

    fn make_config(line_length: Option<usize>) -> Config {
        Config {
            line_length,
            ..Config::default()
        }
    }

    #[test]
    fn line_length_exact_fit_stays_flat() {
        // Group content is exactly line_length → stays flat
        let doc = Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Text("a".into()),
            Doc::Line,
            Doc::Text("b".into()),
        ])));
        let output = print(&doc, &make_config(Some(3))); // "a b" = 3
        assert_eq!(output, "a b\n");
    }

    #[test]
    fn line_length_one_over_breaks() {
        // Group content is line_length+1 → breaks
        let doc = Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Text("ab".into()),
            Doc::Line,
            Doc::Text("cd".into()),
        ])));
        let output = print(&doc, &make_config(Some(4))); // "ab cd" = 5 > 4
        assert_eq!(output, "ab\ncd\n");
    }

    #[test]
    fn line_length_none_never_breaks() {
        let doc = Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Text("a".repeat(200).into()),
            Doc::Line,
            Doc::Text("b".into()),
        ])));
        let output = print(&doc, &make_config(None));
        assert_eq!(output.lines().count(), 1);
    }

    #[test]
    fn line_length_with_indent() {
        // At indent level 1 (2 spaces), content "abcde" = 5+2 = 7 > 6
        let doc = Doc::Indent(Box::new(Doc::Concat(vec![
            Doc::Hardline,
            Doc::Group(Box::new(Doc::Concat(vec![
                Doc::Text("abc".into()),
                Doc::Line,
                Doc::Text("de".into()),
            ]))),
        ])));
        let config = make_config(Some(8)); // "  abc de" = 8, fits
        let output = print(&doc, &config);
        assert_eq!(output, "\n  abc de\n");

        let config = make_config(Some(7)); // "  abc de" = 8 > 7, breaks
        let output = print(&doc, &config);
        assert_eq!(output, "\n  abc\n  de\n");
    }

    #[test]
    fn line_length_cjk_width() {
        // "あ" is 2 display width
        let doc = Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Text("あ".into()),
            Doc::Line,
            Doc::Text("い".into()),
        ])));
        // flat: "あ い" = 2+1+2 = 5
        let output = print(&doc, &make_config(Some(5)));
        assert_eq!(output, "あ い\n");

        let output = print(&doc, &make_config(Some(4)));
        assert_eq!(output, "あ\nい\n");
    }
}
