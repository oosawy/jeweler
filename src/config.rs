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

impl Config {
    /// Parse a config string: `[preset,]key=value,...`
    ///
    /// Examples:
    ///   `rubocop`
    ///   `standard,string_quotes=single,line_length=80`
    ///   `line_length=none,trailing_comma=multiline`
    pub fn parse(s: &str) -> Result<Self, String> {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.is_empty() {
            return Ok(Self::default());
        }

        let (mut config, start) = match parts[0] {
            "rubocop" => (Self::rubocop(), 1),
            "standard" => (Self::standard(), 1),
            _ if parts[0].contains('=') => (Self::default(), 0),
            other => return Err(format!("unknown preset: {other}")),
        };

        for &part in &parts[start..] {
            let (key, val) = part
                .split_once('=')
                .ok_or_else(|| format!("expected key=value: {part}"))?;
            match key {
                "indent_width" => {
                    config.indent_width =
                        val.parse().map_err(|_| format!("bad indent_width: {val}"))?;
                }
                "argument_alignment" => {
                    config.argument_alignment = match val {
                        "fixed" => ArgumentAlignment::Fixed,
                        "aligned" => ArgumentAlignment::Aligned,
                        _ => return Err(format!("bad argument_alignment: {val}")),
                    };
                }
                "method_chain" => {
                    config.method_chain = match val {
                        "indented" => MethodChainStyle::Indented,
                        "aligned" => MethodChainStyle::Aligned,
                        _ => return Err(format!("bad method_chain: {val}")),
                    };
                }
                "method_chain_dot" => {
                    config.method_chain_dot = match val {
                        "leading" => MethodChainDotStyle::Leading,
                        "trailing" => MethodChainDotStyle::Trailing,
                        _ => return Err(format!("bad method_chain_dot: {val}")),
                    };
                }
                "line_length" => {
                    config.line_length = match val {
                        "none" | "off" => None,
                        _ => Some(
                            val.parse()
                                .map_err(|_| format!("bad line_length: {val}"))?,
                        ),
                    };
                }
                "string_quotes" => {
                    config.string_quotes = match val {
                        "preserve" => StringQuotes::Preserve,
                        "single" => StringQuotes::Single,
                        "double" => StringQuotes::Double,
                        _ => return Err(format!("bad string_quotes: {val}")),
                    };
                }
                "frozen_string_literal" => {
                    config.frozen_string_literal = match val {
                        "never" => FrozenStringLiteral::Never,
                        "always" => FrozenStringLiteral::Always,
                        _ => return Err(format!("bad frozen_string_literal: {val}")),
                    };
                }
                "hash_braces" => {
                    config.hash_braces = match val {
                        "space" => HashBraces::Space,
                        "no_space" => HashBraces::NoSpace,
                        _ => return Err(format!("bad hash_braces: {val}")),
                    };
                }
                "hash_syntax" => {
                    config.hash_syntax = match val {
                        "preserve" => HashSyntax::Preserve,
                        "ruby19" => HashSyntax::Ruby19,
                        "hash_rockets" => HashSyntax::HashRockets,
                        _ => return Err(format!("bad hash_syntax: {val}")),
                    };
                }
                "trailing_comma" => {
                    config.trailing_comma = match val {
                        "never" => TrailingComma::Never,
                        "multiline" => TrailingComma::Multiline,
                        _ => return Err(format!("bad trailing_comma: {val}")),
                    };
                }
                "block_delimiters" => {
                    config.block_delimiters = match val {
                        "preserve" => BlockDelimiters::Preserve,
                        "semantic" => BlockDelimiters::Semantic,
                        _ => return Err(format!("bad block_delimiters: {val}")),
                    };
                }
                _ => return Err(format!("unknown key: {key}")),
            }
        }

        Ok(config)
    }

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
