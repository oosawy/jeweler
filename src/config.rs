use std::path::{Path, PathBuf};

use serde::Deserialize;

#[derive(Debug, Clone)]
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

    /// Parse a CLI config string: `[preset,]key=value,...`
    #[cfg(test)]
    pub fn parse(s: &str) -> Result<Self, String> {
        let mut config = Self::default();
        config.apply_overrides(s)?;
        Ok(config)
    }

    /// Apply a CLI override string (`[preset,]key=value,...`) on top of `self`.
    ///
    /// If the string starts with a preset name, `self` is replaced with that
    /// preset first, then any key=value pairs are applied.
    pub fn apply_overrides(&mut self, s: &str) -> Result<(), String> {
        let parts: Vec<&str> = s.split(',').collect();
        if parts.is_empty() {
            return Ok(());
        }
        let start = match parts[0] {
            "" => 1,
            "rubocop" => {
                *self = Self::rubocop();
                1
            }
            "standard" => {
                *self = Self::standard();
                1
            }
            p if !p.contains('=') => return Err(format!("unknown preset: {p}")),
            _ => 0,
        };
        for &part in &parts[start..] {
            let (key, val) = part
                .split_once('=')
                .ok_or_else(|| format!("expected key=value: {part}"))?;
            self.apply_option(key, val)?;
        }
        Ok(())
    }

    /// Load config from `.jeweler.toml`, searching from `start_dir` upward.
    /// Returns default config if no file found.
    pub fn load(start_dir: &Path) -> Self {
        if let Some(path) = find_config_file(start_dir) {
            match Self::from_toml_file(&path) {
                Ok(config) => config,
                Err(e) => {
                    eprintln!("warning: failed to load {}: {e}", path.display());
                    Self::default()
                }
            }
        } else {
            Self::default()
        }
    }

    fn from_toml_file(path: &Path) -> Result<Self, String> {
        let content =
            std::fs::read_to_string(path).map_err(|e| format!("read error: {e}"))?;
        let toml: TomlConfig =
            toml::from_str(&content).map_err(|e| format!("parse error: {e}"))?;
        toml.into_config()
    }

    pub fn apply_option(&mut self, key: &str, val: &str) -> Result<(), String> {
        match key {
            "indent_width" => {
                self.indent_width =
                    val.parse().map_err(|_| format!("bad indent_width: {val}"))?;
            }
            "argument_alignment" => {
                self.argument_alignment = match val {
                    "fixed" => ArgumentAlignment::Fixed,
                    "aligned" => ArgumentAlignment::Aligned,
                    _ => return Err(format!("bad argument_alignment: {val}")),
                };
            }
            "method_chain" => {
                self.method_chain = match val {
                    "indented" => MethodChainStyle::Indented,
                    "aligned" => MethodChainStyle::Aligned,
                    _ => return Err(format!("bad method_chain: {val}")),
                };
            }
            "method_chain_dot" => {
                self.method_chain_dot = match val {
                    "leading" => MethodChainDotStyle::Leading,
                    "trailing" => MethodChainDotStyle::Trailing,
                    _ => return Err(format!("bad method_chain_dot: {val}")),
                };
            }
            "line_length" => {
                self.line_length = match val {
                    "none" | "off" => None,
                    _ => Some(
                        val.parse()
                            .map_err(|_| format!("bad line_length: {val}"))?,
                    ),
                };
            }
            "string_quotes" => {
                self.string_quotes = match val {
                    "preserve" => StringQuotes::Preserve,
                    "single" => StringQuotes::Single,
                    "double" => StringQuotes::Double,
                    _ => return Err(format!("bad string_quotes: {val}")),
                };
            }
            "frozen_string_literal" => {
                self.frozen_string_literal = match val {
                    "never" => FrozenStringLiteral::Never,
                    "always" => FrozenStringLiteral::Always,
                    _ => return Err(format!("bad frozen_string_literal: {val}")),
                };
            }
            "hash_braces" => {
                self.hash_braces = match val {
                    "space" => HashBraces::Space,
                    "no_space" => HashBraces::NoSpace,
                    _ => return Err(format!("bad hash_braces: {val}")),
                };
            }
            "hash_syntax" => {
                self.hash_syntax = match val {
                    "preserve" => HashSyntax::Preserve,
                    "ruby19" => HashSyntax::Ruby19,
                    "hash_rockets" => HashSyntax::HashRockets,
                    _ => return Err(format!("bad hash_syntax: {val}")),
                };
            }
            "trailing_comma" => {
                self.trailing_comma = match val {
                    "never" => TrailingComma::Never,
                    "multiline" => TrailingComma::Multiline,
                    _ => return Err(format!("bad trailing_comma: {val}")),
                };
            }
            "block_delimiters" => {
                self.block_delimiters = match val {
                    "preserve" => BlockDelimiters::Preserve,
                    "semantic" => BlockDelimiters::Semantic,
                    _ => return Err(format!("bad block_delimiters: {val}")),
                };
            }
            _ => return Err(format!("unknown key: {key}")),
        }
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Config file discovery
// ---------------------------------------------------------------------------

const CONFIG_FILE_NAME: &str = ".jeweler.toml";

fn find_config_file(start_dir: &Path) -> Option<PathBuf> {
    let mut dir = start_dir.to_path_buf();
    loop {
        let candidate = dir.join(CONFIG_FILE_NAME);
        if candidate.is_file() {
            return Some(candidate);
        }
        if !dir.pop() {
            return None;
        }
    }
}

// ---------------------------------------------------------------------------
// TOML deserialization
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(default)]
struct TomlConfig {
    preset: Option<String>,
    indent_width: Option<usize>,
    argument_alignment: Option<String>,
    method_chain: Option<String>,
    method_chain_dot: Option<String>,
    line_length: Option<TomlLineLength>,
    string_quotes: Option<String>,
    frozen_string_literal: Option<String>,
    hash_braces: Option<String>,
    hash_syntax: Option<String>,
    trailing_comma: Option<String>,
    block_delimiters: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TomlLineLength {
    Num(usize),
    Str(String),
}

impl TomlConfig {
    fn into_config(self) -> Result<Config, String> {
        let mut config = match self.preset.as_deref() {
            Some("rubocop") | None => Config::rubocop(),
            Some("standard") => Config::standard(),
            Some(other) => return Err(format!("unknown preset: {other}")),
        };

        if let Some(v) = self.indent_width {
            config.indent_width = v;
        }
        if let Some(v) = &self.argument_alignment {
            config.apply_option("argument_alignment", v)?;
        }
        if let Some(v) = &self.method_chain {
            config.apply_option("method_chain", v)?;
        }
        if let Some(v) = &self.method_chain_dot {
            config.apply_option("method_chain_dot", v)?;
        }
        if let Some(v) = self.line_length {
            config.line_length = match v {
                TomlLineLength::Num(n) => Some(n),
                TomlLineLength::Str(s) if s == "none" || s == "off" => None,
                TomlLineLength::Str(s) => return Err(format!("bad line_length: {s}")),
            };
        }
        if let Some(v) = &self.string_quotes {
            config.apply_option("string_quotes", v)?;
        }
        if let Some(v) = &self.frozen_string_literal {
            config.apply_option("frozen_string_literal", v)?;
        }
        if let Some(v) = &self.hash_braces {
            config.apply_option("hash_braces", v)?;
        }
        if let Some(v) = &self.hash_syntax {
            config.apply_option("hash_syntax", v)?;
        }
        if let Some(v) = &self.trailing_comma {
            config.apply_option("trailing_comma", v)?;
        }
        if let Some(v) = &self.block_delimiters {
            config.apply_option("block_delimiters", v)?;
        }

        Ok(config)
    }
}

// ---------------------------------------------------------------------------
// Enums
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArgumentAlignment {
    Fixed,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodChainStyle {
    Indented,
    Aligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MethodChainDotStyle {
    Leading,
    Trailing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringQuotes {
    Preserve,
    Single,
    Double,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrozenStringLiteral {
    Never,
    Always,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashBraces {
    NoSpace,
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashSyntax {
    Preserve,
    Ruby19,
    HashRockets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrailingComma {
    Never,
    Multiline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockDelimiters {
    Preserve,
    Semantic,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_preset_rubocop() {
        let c = Config::parse("rubocop").unwrap();
        assert_eq!(c.string_quotes, StringQuotes::Single);
        assert_eq!(c.line_length, Some(120));
        assert_eq!(c.argument_alignment, ArgumentAlignment::Aligned);
    }

    #[test]
    fn parse_preset_standard() {
        let c = Config::parse("standard").unwrap();
        assert_eq!(c.string_quotes, StringQuotes::Double);
        assert_eq!(c.line_length, None);
        assert_eq!(c.trailing_comma, TrailingComma::Multiline);
        assert_eq!(c.hash_braces, HashBraces::NoSpace);
        assert_eq!(c.method_chain_dot, MethodChainDotStyle::Trailing);
    }

    #[test]
    fn parse_override() {
        let c = Config::parse("rubocop,line_length=80,string_quotes=double").unwrap();
        assert_eq!(c.line_length, Some(80));
        assert_eq!(c.string_quotes, StringQuotes::Double);
        // Other fields remain rubocop defaults
        assert_eq!(c.hash_braces, HashBraces::Space);
    }

    #[test]
    fn parse_no_preset() {
        let c = Config::parse("line_length=none").unwrap();
        assert_eq!(c.line_length, None);
        // Base is rubocop default
        assert_eq!(c.string_quotes, StringQuotes::Single);
    }

    #[test]
    fn parse_unknown_preset() {
        assert!(Config::parse("unknown").is_err());
    }

    #[test]
    fn parse_unknown_key() {
        assert!(Config::parse("foo=bar").is_err());
    }

    #[test]
    fn parse_bad_value() {
        assert!(Config::parse("string_quotes=triple").is_err());
    }

    #[test]
    fn parse_empty() {
        let c = Config::parse("").unwrap();
        assert_eq!(c.line_length, Some(120)); // default
    }
}
