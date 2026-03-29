mod config;
mod format;
mod ir;
mod printer;

use std::io::{self, Read};
use std::{fs, process};

use config::Config;

fn format_source(source: &[u8], config: &Config) -> String {
    let parsed = ruby_prism::parse(source);

    let comments: Vec<format::CommentInfo> = parsed
        .comments()
        .map(|c| format::CommentInfo {
            start: c.location().start_offset(),
            end: c.location().end_offset(),
            text: String::from_utf8_lossy(c.text()).into_owned(),
        })
        .collect();

    let ctx = format::FormatContext {
        source,
        comments,
        config,
    };

    let doc = format::format_node(&parsed.node(), &ctx);
    printer::print(&doc, config)
}

#[derive(Default)]
struct Opts {
    write: bool,
    check: bool,
    config_str: Option<String>,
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
            "--help" | "-h" => {
                eprintln!("Usage: jeweler [options] [files...]");
                eprintln!();
                eprintln!("Options:");
                eprintln!("  -w, --write    Write formatted output back to files");
                eprintln!("  -c, --check    Exit with 1 if any file would change (CI mode)");
                eprintln!("  -C <config>    Config string: [preset,]key=value,...");
                eprintln!("  -h, --help     Show this help");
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
    if let Some(ref s) = opts.config_str {
        Config::parse(s).unwrap_or_else(|e| {
            eprintln!("error: bad -C value: {e}");
            process::exit(1);
        })
    } else {
        let cwd = std::env::current_dir().unwrap_or_else(|_| ".".into());
        Config::load(&cwd)
    }
}

fn expand_globs(patterns: &[String]) -> Vec<String> {
    let mut paths = Vec::new();
    for pattern in patterns {
        if pattern == "-" {
            paths.push("-".to_string());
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
                    // Not a glob, treat as literal path
                    paths.push(pattern.clone());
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

fn main() {
    let opts = parse_args();
    let config = resolve_config(&opts);
    let files = expand_globs(&opts.files);

    let mut any_changed = false;
    let mut any_error = false;

    for file in &files {
        if file == "-" {
            // stdin mode
            let mut source = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut source) {
                eprintln!("error: stdin: {e}");
                any_error = true;
                continue;
            }
            let output = format_source(&source, &config);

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

        let source = match fs::read(file) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("error: {file}: {e}");
                any_error = true;
                continue;
            }
        };

        let output = format_source(&source, &config);

        if opts.check {
            if output.as_bytes() != source {
                any_changed = true;
                eprintln!("{file}: would reformat");
            }
            continue;
        }

        if opts.write {
            if output.as_bytes() != source {
                if let Err(e) = fs::write(file, &output) {
                    eprintln!("error: {file}: {e}");
                    any_error = true;
                }
            }
        } else {
            print!("{output}");
        }
    }

    if any_error {
        process::exit(2);
    }
    if opts.check && any_changed {
        process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn snapshot_test(fixture: &str) {
        let config = Config::default();
        let input_path = Path::new("fixtures").join(fixture);
        let expect_path = input_path.with_extension("rb.expect");

        let input = fs::read(&input_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", input_path.display()));
        let expected = fs::read_to_string(&expect_path)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", expect_path.display()));

        let output = format_source(&input, &config);
        assert_eq!(output, expected, "snapshot mismatch for {fixture}");

        let output2 = format_source(output.as_bytes(), &config);
        assert_eq!(output2, output, "idempotency failure for {fixture}");
    }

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
}
