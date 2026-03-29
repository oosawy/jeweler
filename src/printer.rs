use unicode_width::UnicodeWidthStr;

use crate::config::Config;
use crate::ir::Doc;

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
    let line_length = config.line_length.unwrap_or(usize::MAX);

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
                pos += s.width();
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
                // No-op at print time; forces break via measure_flat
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
                pos += s.width();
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
