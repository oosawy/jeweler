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

    let doc = format::format_node(&parsed.node(), &source);
    let output = printer::print(&doc);
    print!("{output}");
}
