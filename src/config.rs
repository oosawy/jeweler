#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Config {
    // Indentation
    pub indent_width: usize,
    pub argument_alignment: ArgumentAlignment,
    pub method_chain: MethodChainStyle,
    pub method_chain_dot: MethodChainDotStyle,

    // Line
    pub line_length: Option<usize>,

    // Strings
    pub string_quotes: StringQuotes,
    pub frozen_string_literal: FrozenStringLiteral,

    // Hash
    pub hash_braces: HashBraces,
    pub hash_syntax: HashSyntax,

    // Trailing comma
    pub trailing_comma: TrailingComma,

    // Block
    pub block_delimiters: BlockDelimiters,
}

/// Default: RuboCop defaults
impl Default for Config {
    fn default() -> Self {
        Self::rubocop()
    }
}

#[allow(dead_code)]
impl Config {
    /// RuboCop default configuration
    pub fn rubocop() -> Self {
        Self {
            indent_width: 2,
            argument_alignment: ArgumentAlignment::Aligned,
            method_chain: MethodChainStyle::Indented,
            method_chain_dot: MethodChainDotStyle::Leading,
            line_length: Some(120),
            string_quotes: StringQuotes::Single,
            frozen_string_literal: FrozenStringLiteral::Never,
            hash_braces: HashBraces::Space,
            hash_syntax: HashSyntax::Ruby19,
            trailing_comma: TrailingComma::Never,
            block_delimiters: BlockDelimiters::Semantic,
        }
    }

    /// Standard Ruby (standardrb) configuration
    pub fn standard() -> Self {
        Self {
            indent_width: 2,
            argument_alignment: ArgumentAlignment::Fixed,
            method_chain: MethodChainStyle::Indented,
            method_chain_dot: MethodChainDotStyle::Trailing,
            line_length: None,
            string_quotes: StringQuotes::Double,
            frozen_string_literal: FrozenStringLiteral::Never,
            hash_braces: HashBraces::NoSpace,
            hash_syntax: HashSyntax::Ruby19,
            trailing_comma: TrailingComma::Multiline,
            block_delimiters: BlockDelimiters::Semantic,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum ArgumentAlignment {
    Fixed,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MethodChainStyle {
    Indented,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum MethodChainDotStyle {
    /// `.method` on the new line (RuboCop default)
    Leading,
    /// `.` on the previous line, `method` on the new line
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum StringQuotes {
    Preserve,
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum FrozenStringLiteral {
    Never,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HashBraces {
    NoSpace,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum HashSyntax {
    Preserve,
    Ruby19,
    HashRockets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum TrailingComma {
    Never,
    Multiline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum BlockDelimiters {
    Preserve,
    Semantic,
}
