#[derive(Debug, Clone)]
pub enum Doc {
    Text(String),
    Hardline,
    /// In flat mode: space. In break mode: newline + indent.
    Line,
    /// In flat mode: nothing. In break mode: newline + indent.
    Softline,
    Group(Box<Doc>),
    Indent(Box<Doc>),
    Concat(Vec<Doc>),
}
