use crate::ir::Doc;

const LINE_LENGTH: usize = 120;
const INDENT_WIDTH: usize = 2;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

struct PrintCommand<'a> {
    indent: usize,
    mode: Mode,
    doc: &'a Doc,
}

pub fn print(doc: &Doc) -> String {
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
                pos += s.len();
            }
            Doc::Hardline => {
                out.push('\n');
                let spaces = cmd.indent * INDENT_WIDTH;
                for _ in 0..spaces {
                    out.push(' ');
                }
                pos = spaces;
            }
            Doc::Line => {
                if cmd.mode == Mode::Flat {
                    out.push(' ');
                    pos += 1;
                } else {
                    out.push('\n');
                    let spaces = cmd.indent * INDENT_WIDTH;
                    for _ in 0..spaces {
                        out.push(' ');
                    }
                    pos = spaces;
                }
            }
            Doc::Softline => {
                if cmd.mode == Mode::Flat {
                    // nothing
                } else {
                    out.push('\n');
                    let spaces = cmd.indent * INDENT_WIDTH;
                    for _ in 0..spaces {
                        out.push(' ');
                    }
                    pos = spaces;
                }
            }
            Doc::Group(inner) => {
                let flat_len = measure_flat(inner, pos);
                let mode = if flat_len <= LINE_LENGTH {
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
                    indent: cmd.indent + 1,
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
/// Returns a value > LINE_LENGTH if it doesn't fit.
fn measure_flat(doc: &Doc, start: usize) -> usize {
    let mut pos = start;
    let mut stack: Vec<&Doc> = vec![doc];

    while let Some(d) = stack.pop() {
        match d {
            Doc::Text(s) => {
                pos += s.len();
                if pos > LINE_LENGTH {
                    return pos;
                }
            }
            Doc::Line => {
                pos += 1;
            }
            Doc::Softline => {
                // zero width in flat mode
            }
            Doc::Hardline => {
                return LINE_LENGTH + 1;
            }
            Doc::Group(inner) | Doc::Indent(inner) => {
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
