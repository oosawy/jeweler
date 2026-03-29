mod config;
mod format;
mod ir;
mod printer;

use std::fs;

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

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();

    let (config, path) = if args.len() >= 3 && args[0] == "-C" {
        let config = Config::parse(&args[1]).unwrap_or_else(|e| {
            eprintln!("bad -C value: {e}");
            std::process::exit(1);
        });
        (config, &args[2])
    } else if args.len() == 1 {
        (Config::default(), &args[0])
    } else {
        eprintln!("Usage: jeweler [-C config] <file.rb>");
        std::process::exit(1);
    };

    let source = fs::read(path).expect("Failed to read file");

    let parsed = ruby_prism::parse(&source);
    for error in parsed.errors() {
        eprintln!("Parse error: {}", error.message());
    }

    let output = format_source(&source, &config);
    print!("{output}");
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

        // Idempotency: formatting the output again should produce the same result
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
}
