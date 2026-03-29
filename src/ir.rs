#[derive(Debug, Clone)]
pub enum Doc {
    Text(String),
    Hardline,
    /// In flat mode: space. In break mode: newline + indent.
    Line,
    /// In flat mode: nothing. In break mode: newline + indent.
    Softline,
    /// In flat mode: flat_doc. In break mode: break_doc.
    IfBreak {
        flat: Box<Doc>,
        break_: Box<Doc>,
    },
    /// Forces the enclosing Group into break mode. Emits nothing.
    BreakParent,
    Group(Box<Doc>),
    Indent(Box<Doc>),
    /// Indent to an absolute column position.
    Align(usize, Box<Doc>),
    Concat(Vec<Doc>),
}
