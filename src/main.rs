mod config;
mod format;
mod ir;
mod printer;

use std::io::{self, Read};
use std::{fs, process};

use config::Config;

#[tracing::instrument(skip_all, fields(bytes = source.len()))]
fn format_source(source: &[u8], config: &Config) -> Result<String, Vec<String>> {
    let parsed = {
        let _span = tracing::info_span!("parse").entered();
        ruby_prism::parse(source)
    };

    // Reject structural parse errors ("expected X", "unexpected X") that cause
    // Prism to synthesize missing nodes, which would result in the formatter
    // producing output structurally different from the input.
    // Semantic context errors ("Invalid X without Y") are skipped: Prism still
    // builds correct AST nodes for them, so the formatter output is safe.
    let errors: Vec<String> = parsed
        .errors()
        .filter(|e| !e.message().starts_with("Invalid"))
        .map(|e| format!("{}: {}", e.location().start_offset(), e.message()))
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }

    let (ctx, node) = {
        let _span = tracing::info_span!("build_context").entered();
        let comments: Vec<format::CommentInfo> = parsed
            .comments()
            .map(|c| format::CommentInfo {
                start: c.location().start_offset(),
                end: c.location().end_offset(),
                text: String::from_utf8_lossy(c.text()).into_owned(),
            })
            .collect();
        let node = parsed.node();
        let ctx = format::FormatContext {
            source,
            comments,
            config,
        };
        (ctx, node)
    };

    let doc = {
        let _span = tracing::info_span!("format").entered();
        format::format_node(&node, &ctx)
    };

    let _span = tracing::info_span!("print").entered();
    let mut output = printer::print(&doc, config);

    // Preserve __END__ and everything after it verbatim.
    if let Some(data_loc) = parsed.data_loc() {
        let data_section = String::from_utf8_lossy(parsed.as_slice(&data_loc)).into_owned();
        // Ensure there is exactly one newline before __END__.
        if !output.ends_with('\n') {
            output.push('\n');
        }
        output.push_str(&data_section);
    }

    Ok(output)
}

#[derive(Default)]
struct Opts {
    write: bool,
    check: bool,
    config_str: Option<String>,
    trace: Option<String>,
    files: Vec<String>,
}

fn parse_args() -> Opts {
    let mut opts = Opts::default();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--write" | "-w" => opts.write = true,
            "--check" | "-c" => opts.check = true,
            "-C" => {
                opts.config_str = Some(args.next().unwrap_or_else(|| {
                    eprintln!("error: -C requires a value");
                    process::exit(1);
                }));
            }
            "--trace" => {
                opts.trace = Some(args.next().unwrap_or_else(|| {
                    eprintln!("error: --trace requires a file path");
                    process::exit(1);
                }));
            }
            "--help" | "-h" => {
                eprintln!("Usage: jeweler [options] [files...]");
                eprintln!();
                eprintln!("Options:");
                eprintln!("  -w, --write        Write formatted output back to files");
                eprintln!("  -c, --check        Exit with 1 if any file would change (CI mode)");
                eprintln!("  -C <config>        Config string: [preset,]key=value,...");
                eprintln!("  --trace <file>     Write Chrome trace JSON to file");
                eprintln!("  -h, --help         Show this help");
                eprintln!();
                eprintln!("Files:");
                eprintln!("  -              Read from stdin, write to stdout");
                eprintln!("  *.rb           Ruby files (glob patterns supported)");
                eprintln!();
                eprintln!("Config file: .jeweler.toml (searched from cwd upward)");
                process::exit(0);
            }
            _ => opts.files.push(arg),
        }
    }

    if opts.files.is_empty() {
        eprintln!("error: no files specified (use - for stdin)");
        process::exit(1);
    }

    opts
}

fn resolve_config(opts: &Opts) -> Config {
    // Determine the config search directory.
    // Prefer the first non-stdin file's directory so that running
    //   jeweler /project/lib/a.rb
    // from outside the repo still picks up /project/.jeweler.toml.
    let search_dir = opts
        .files
        .iter()
        .find(|f| f.as_str() != "-")
        .and_then(|f| {
            let p = std::path::Path::new(f.as_str());
            let resolved = if p.is_absolute() {
                p.to_path_buf()
            } else {
                std::env::current_dir().ok()?.join(p)
            };
            // If it's a directory use it directly; otherwise use its parent.
            if resolved.is_dir() {
                Some(resolved)
            } else {
                resolved.parent().map(|p| p.to_path_buf())
            }
        })
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| ".".into()));

    // Load .jeweler.toml (or fall back to default).
    let mut config = Config::load(&search_dir);

    // Apply -C overrides on top.
    // If -C starts with a preset name, that preset replaces the base config;
    // remaining key=value pairs are then applied over it.
    if let Some(ref s) = opts.config_str {
        config.apply_overrides(s).unwrap_or_else(|e| {
            eprintln!("error: bad -C value: {e}");
            process::exit(1);
        });
    }

    config
}

fn expand_globs(patterns: &[String]) -> Vec<String> {
    let mut paths = Vec::new();
    for pattern in patterns {
        if pattern == "-" {
            paths.push("-".to_string());
            continue;
        }

        // If the argument is an existing directory, expand it to all .rb files
        // beneath it so that `jeweler lib/` works as expected.
        if std::path::Path::new(pattern).is_dir() {
            let dir_pattern = format!("{}/**/*.rb", pattern.trim_end_matches('/'));
            match glob::glob(&dir_pattern) {
                Ok(entries) => {
                    let mut matched = false;
                    for entry in entries {
                        match entry {
                            Ok(path) => {
                                paths.push(path.to_string_lossy().into_owned());
                                matched = true;
                            }
                            Err(e) => eprintln!("error: glob: {e}"),
                        }
                    }
                    if !matched {
                        eprintln!("warning: no .rb files found in: {pattern}");
                    }
                }
                Err(e) => eprintln!("error: bad pattern {dir_pattern}: {e}"),
            }
            continue;
        }

        match glob::glob(pattern) {
            Ok(entries) => {
                let mut matched = false;
                for entry in entries {
                    match entry {
                        Ok(path) => {
                            paths.push(path.to_string_lossy().into_owned());
                            matched = true;
                        }
                        Err(e) => eprintln!("error: glob: {e}"),
                    }
                }
                if !matched {
                    if pattern.contains('*') || pattern.contains('?') {
                        eprintln!("warning: no files matched: {pattern}");
                    } else {
                        // Not a glob pattern, treat as literal file path
                        paths.push(pattern.clone());
                    }
                }
            }
            Err(e) => {
                eprintln!("error: bad pattern {pattern}: {e}");
                paths.push(pattern.clone());
            }
        }
    }
    paths
}

fn run(opts: Opts) -> i32 {
    let config = resolve_config(&opts);
    let files = expand_globs(&opts.files);

    let mut any_changed = false;
    let mut any_error = false;
    let mut ok_count: usize = 0;
    let mut error_count: usize = 0;
    let mut file_count: usize = 0; // non-stdin files

    for file in &files {
        let _file_span = tracing::info_span!("file", path = file.as_str()).entered();

        if file == "-" {
            let mut source = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut source) {
                eprintln!("error: stdin: {e}");
                any_error = true;
                continue;
            }
            let output = match format_source(&source, &config) {
                Ok(s) => s,
                Err(errors) => {
                    for e in &errors {
                        eprintln!("<stdin>:{e}");
                    }
                    any_error = true;
                    continue;
                }
            };

            if opts.check {
                if output.as_bytes() != source {
                    any_changed = true;
                    eprintln!("<stdin>: would reformat");
                }
            } else {
                print!("{output}");
            }
            continue;
        }

        file_count += 1;

        let source = match fs::read(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: {file}: {e}");
                any_error = true;
                error_count += 1;
                continue;
            }
        };

        let output = match format_source(&source, &config) {
            Ok(s) => s,
            Err(errors) => {
                for e in &errors {
                    eprintln!("{file}:{e}");
                }
                any_error = true;
                error_count += 1;
                continue;
            }
        };

        if opts.check {
            if output.as_bytes() != source {
                any_changed = true;
                error_count += 1;
                eprintln!("{file}: would reformat");
            } else {
                ok_count += 1;
            }
            continue;
        }

        if opts.write {
            if output.as_bytes() != source {
                if let Err(e) = fs::write(file, &output) {
                    eprintln!("error: {file}: {e}");
                    any_error = true;
                    error_count += 1;
                } else {
                    ok_count += 1;
                }
            } else {
                ok_count += 1;
            }
        } else {
            print!("{output}");
            ok_count += 1;
        }
    }

    if file_count > 0 {
        if error_count > 0 {
            eprintln!("{ok_count} ok, {error_count} error");
        } else {
            eprintln!("{ok_count} ok");
        }
    }

    if any_error {
        2
    } else if opts.check && any_changed {
        1
    } else {
        0
    }
}

fn main() {
    let opts = parse_args();

    // Initialize tracing if --trace is specified.
    // _guard must live until main returns to flush the trace file.
    let _guard = opts.trace.as_ref().map(|path| {
        let (chrome_layer, guard) = tracing_chrome::ChromeLayerBuilder::new().file(path).build();
        use tracing_subscriber::layer::SubscriberExt;
        tracing::subscriber::set_global_default(tracing_subscriber::registry().with(chrome_layer))
            .expect("failed to set tracing subscriber");
        guard
    });

    let code = run(opts);
    process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    const FIXTURES_DIR: &str = "tests/fixtures";

    fn snapshot_test(fixture: &str) {
        snapshot_test_with_config(fixture, Config::default());
    }

    fn snapshot_test_with_config(fixture: &str, config: Config) {
        let input_path = Path::new(FIXTURES_DIR).join(fixture);
        let expect_path = input_path.with_extension("rb.expect");

        let input = fs::read(&input_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", input_path.display()));
        let expected = fs::read_to_string(&expect_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", expect_path.display()));

        let output = format_source(&input, &config)
            .unwrap_or_else(|e| panic!("parse errors in {fixture}: {e:?}"));
        assert_eq!(output, expected, "snapshot mismatch for {fixture}");

        let output2 = format_source(output.as_bytes(), &config)
            .unwrap_or_else(|e| panic!("idempotency parse errors in {fixture}: {e:?}"));
        assert_eq!(output2, output, "idempotency failure for {fixture}");
    }

    /// Format with a config and check idempotency only (no expect file).
    fn idempotency_test(source: &str, config: &Config) {
        let output = format_source(source.as_bytes(), config)
            .unwrap_or_else(|e| panic!("parse errors: {e:?}"));
        let output2 = format_source(output.as_bytes(), config)
            .unwrap_or_else(|e| panic!("idempotency parse errors: {e:?}"));
        assert_eq!(output2, output, "idempotency failure for source:\n{source}");
    }

    // -----------------------------------------------------------------------
    // Default (RuboCop) snapshots
    // -----------------------------------------------------------------------

    #[test]
    fn snapshot_sample() {
        snapshot_test("sample.rb");
    }
    #[test]
    fn snapshot_comments() {
        snapshot_test("comments.rb");
    }
    #[test]
    fn snapshot_block() {
        snapshot_test("block.rb");
    }
    #[test]
    fn snapshot_case_when() {
        snapshot_test("case_when.rb");
    }
    #[test]
    fn snapshot_unless() {
        snapshot_test("unless.rb");
    }
    #[test]
    fn snapshot_ternary() {
        snapshot_test("ternary.rb");
    }
    #[test]
    fn snapshot_method_chain() {
        snapshot_test("method_chain.rb");
    }
    #[test]
    fn snapshot_module() {
        snapshot_test("module.rb");
    }
    #[test]
    fn snapshot_singleton_class() {
        snapshot_test("singleton_class.rb");
    }
    #[test]
    fn snapshot_case_in() {
        snapshot_test("case_in.rb");
    }
    #[test]
    fn snapshot_begin_rescue() {
        snapshot_test("begin_rescue.rb");
    }
    #[test]
    fn snapshot_while_until() {
        snapshot_test("while_until.rb");
    }
    #[test]
    fn snapshot_for() {
        snapshot_test("for.rb");
    }
    #[test]
    fn snapshot_lambda() {
        snapshot_test("lambda.rb");
    }
    #[test]
    fn snapshot_ivar_write() {
        snapshot_test("ivar_write.rb");
    }
    #[test]
    fn snapshot_postfix_if() {
        snapshot_test("postfix_if.rb");
    }
    #[test]
    fn snapshot_trailing_comment() {
        snapshot_test("trailing_comment.rb");
    }
    #[test]
    fn snapshot_array_hash() {
        snapshot_test("array_hash.rb");
    }
    #[test]
    fn snapshot_literals() {
        snapshot_test("literals.rb");
    }
    #[test]
    fn snapshot_and_or() {
        snapshot_test("and_or.rb");
    }
    #[test]
    fn snapshot_control_flow() {
        snapshot_test("control_flow.rb");
    }
    #[test]
    fn snapshot_assignments() {
        snapshot_test("assignments.rb");
    }
    #[test]
    fn snapshot_layout_cops() {
        snapshot_test("layout_cops.rb");
    }
    #[test]
    fn snapshot_heredoc() {
        snapshot_test("heredoc.rb");
    }
    #[test]
    fn snapshot_misc_nodes() {
        snapshot_test("misc_nodes.rb");
    }
    #[test]
    fn snapshot_misc2() {
        snapshot_test("misc2.rb");
    }

    // -----------------------------------------------------------------------
    // Config-specific idempotency tests
    // -----------------------------------------------------------------------

    #[test]
    fn config_string_quotes_double() {
        let config = Config::parse("standard").unwrap();
        idempotency_test(
            r#"x = "hello"
y = 'world'
z = "has #{interpolation}"
"#,
            &config,
        );
        let output = format_source(b"x = 'hello'", &config).unwrap();
        assert!(
            output.contains("\"hello\""),
            "should convert to double quotes"
        );
    }

    #[test]
    fn config_string_quotes_single() {
        let config = Config::parse("rubocop").unwrap();
        let output = format_source(b"x = \"hello\"", &config).unwrap();
        assert!(
            output.contains("'hello'"),
            "should convert to single quotes"
        );
    }

    #[test]
    fn config_trailing_comma_multiline() {
        // Use line_length=40 to force multiline
        let config = Config::parse("standard,line_length=40").unwrap();
        idempotency_test("x = [1, 2, 3]\n", &config);
        // Long array that forces multiline
        let long = format!(
            "x = [{}]\n",
            (1..=30)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        let output = format_source(long.as_bytes(), &config).unwrap();
        // In multiline mode, last element should have trailing comma
        assert!(
            output.contains(",\n]"),
            "should have trailing comma before ]"
        );
    }

    #[test]
    fn config_hash_syntax_ruby19() {
        let config = Config::parse("rubocop").unwrap();
        let output = format_source(b"{ :foo => 1, :bar => 2 }", &config).unwrap();
        assert!(output.contains("foo: 1"), "should convert to ruby19 syntax");
    }

    #[test]
    fn config_hash_syntax_rockets() {
        let config = Config::parse("rubocop,hash_syntax=hash_rockets").unwrap();
        let output = format_source(b"{ foo: 1, bar: 2 }", &config).unwrap();
        assert!(
            output.contains(":foo =>"),
            "should convert to hash rocket syntax"
        );
    }

    #[test]
    fn config_block_delimiters_semantic() {
        let config = Config::parse("rubocop").unwrap();
        // Single-expression do...end → braces
        let output = format_source(b"items.each do |x| puts x end", &config).unwrap();
        assert!(
            output.contains("{ |x|"),
            "single-expr block should use braces"
        );
    }

    #[test]
    fn config_hash_braces_no_space() {
        let config = Config::parse("standard").unwrap();
        let output = format_source(b"{ a: 1 }", &config).unwrap();
        assert!(
            output.contains("{a: 1}"),
            "should have no space inside braces"
        );
    }

    #[test]
    fn config_frozen_string_literal() {
        let config = Config::parse("rubocop,frozen_string_literal=always").unwrap();
        let output = format_source(b"x = 1\n", &config).unwrap();
        assert!(
            output.starts_with("# frozen_string_literal: true\n"),
            "should insert magic comment"
        );
        // Idempotency
        let output2 = format_source(output.as_bytes(), &config).unwrap();
        assert_eq!(output, output2, "should be idempotent with magic comment");
    }

    #[test]
    fn config_line_length_none() {
        let config = Config::parse("standard").unwrap();
        let long = format!(
            "foo({})\n",
            (1..=50)
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join(", ")
        );
        let output = format_source(long.as_bytes(), &config).unwrap();
        // With line_length=none, should stay on one line
        let lines: Vec<_> = output.trim().lines().collect();
        assert_eq!(lines.len(), 1, "should not break with no line length limit");
    }

    // -----------------------------------------------------------------------
    // Fallback round-trip tests
    // -----------------------------------------------------------------------

    #[test]
    fn fallback_unknown_nodes_idempotent() {
        let config = Config::default();
        // Regexp, symbols, integers — all fallback to source_text
        idempotency_test("/regex/\n:symbol\n42\n3.14\n", &config);
    }

    #[test]
    fn fallback_multiline_in_context() {
        let config = Config::default();
        // Unknown node inside indented context
        idempotency_test(
            "class Foo\n  PATTERN = /\n    foo\n    bar\n  /x\nend\n",
            &config,
        );
    }
}
