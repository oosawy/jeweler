mod format;
mod ir;
mod printer;

use std::fs;

fn main() {
    let path = std::env::args().nth(1).expect("Usage: jeweler <file.rb>");
    let source = fs::read(&path).expect("Failed to read file");

    let parsed = ruby_prism::parse(&source);
    for error in parsed.errors() {
        eprintln!("Parse error: {}", error.message());
    }

    let comments: Vec<format::CommentInfo> = parsed
        .comments()
        .map(|c| format::CommentInfo {
            start: c.location().start_offset(),
            end: c.location().end_offset(),
            text: String::from_utf8_lossy(c.text()).into_owned(),
        })
        .collect();

    let ctx = format::FormatContext {
        source: &source,
        comments,
    };

    let doc = format::format_node(&parsed.node(), &ctx);
    let output = printer::print(&doc);
    print!("{output}");
}
