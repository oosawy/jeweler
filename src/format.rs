use ruby_prism::Node;

use crate::ir::Doc;

pub fn format_node(node: &Node<'_>, source: &[u8]) -> Doc {
    match node {
        Node::ProgramNode { .. } => {
            let node = node.as_program_node().unwrap();
            format_statements(&node.statements().body(), source)
        }
        Node::StatementsNode { .. } => {
            let node = node.as_statements_node().unwrap();
            format_statements(&node.body(), source)
        }
        Node::ClassNode { .. } => format_class(node, source),
        Node::DefNode { .. } => format_def(node, source),
        Node::CallNode { .. } => format_call(node, source),
        Node::LocalVariableWriteNode { .. } => format_local_variable_write(node, source),
        Node::IfNode { .. } => format_if(node, source),
        _ => Doc::Text(source_text(node)),
    }
}

fn source_text(node: &Node<'_>) -> String {
    let loc = node.location();
    String::from_utf8_lossy(loc.as_slice()).into_owned()
}

fn format_statements(body: &ruby_prism::NodeList<'_>, source: &[u8]) -> Doc {
    let nodes: Vec<_> = body.iter().collect();
    if nodes.is_empty() {
        return Doc::Concat(vec![]);
    }
    let mut parts: Vec<Doc> = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        if i > 0 {
            let prev_end = nodes[i - 1].location().end_offset();
            let cur_start = node.location().start_offset();
            let between = &source[prev_end..cur_start];
            let newline_count = between.iter().filter(|&&b| b == b'\n').count();
            parts.push(Doc::Hardline);
            if newline_count > 1 {
                parts.push(Doc::Hardline);
            }
        }
        parts.push(format_node(node, source));
    }
    Doc::Concat(parts)
}

fn format_class(node: &Node<'_>, source: &[u8]) -> Doc {
    let class = node.as_class_node().unwrap();
    let name = source_text(&class.constant_path());

    let mut header = format!("class {name}");
    if let Some(superclass) = class.superclass() {
        header.push_str(&format!(" < {}", source_text(&superclass)));
    }

    let mut parts = vec![Doc::Text(header)];

    if let Some(body) = class.body() {
        parts.push(Doc::Indent(Box::new(Doc::Concat(vec![
            Doc::Hardline,
            format_node(&body, source),
        ]))));
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_def(node: &Node<'_>, source: &[u8]) -> Doc {
    let def = node.as_def_node().unwrap();
    let name = String::from_utf8_lossy(def.name().as_slice()).into_owned();

    let mut header = format!("def {name}");

    if let Some(params) = def.parameters() {
        header.push('(');
        header.push_str(&format_params(&params));
        header.push(')');
    }

    let mut parts = vec![Doc::Text(header)];

    if let Some(body) = def.body() {
        parts.push(Doc::Indent(Box::new(Doc::Concat(vec![
            Doc::Hardline,
            format_node(&body, source),
        ]))));
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_params(params: &ruby_prism::ParametersNode<'_>) -> String {
    let mut names: Vec<String> = Vec::new();
    for req in &params.requireds() {
        names.push(source_text(&req));
    }
    for opt in &params.optionals() {
        names.push(source_text(&opt));
    }
    if let Some(rest) = params.rest() {
        names.push(source_text(&rest));
    }
    for post in &params.posts() {
        names.push(source_text(&post));
    }
    for kw in &params.keywords() {
        names.push(source_text(&kw));
    }
    if let Some(kw_rest) = params.keyword_rest() {
        names.push(source_text(&kw_rest));
    }
    names.join(", ")
}

fn format_call(node: &Node<'_>, source: &[u8]) -> Doc {
    let call = node.as_call_node().unwrap();
    let name = String::from_utf8_lossy(call.name().as_slice()).into_owned();

    // Operators like +, -, ==, etc. (no call operator, has receiver)
    if call.call_operator_loc().is_none() && call.receiver().is_some() && call.message_loc().is_some() {
        return format_operator_call(&call, &name, source);
    }

    // No message_loc means something like `!x` or `~x`
    if call.message_loc().is_none() {
        return Doc::Text(source_text(node));
    }

    let mut parts: Vec<Doc> = Vec::new();

    // receiver.method or method
    if let Some(receiver) = call.receiver() {
        parts.push(format_node(&receiver, source));
        let op = call
            .call_operator_loc()
            .map(|loc| String::from_utf8_lossy(loc.as_slice()).into_owned())
            .unwrap_or_else(|| ".".into());
        parts.push(Doc::Text(op));
    }

    parts.push(Doc::Text(name));

    // Arguments
    if let Some(args) = call.arguments() {
        let has_parens = call.opening_loc().is_some();
        let arg_docs: Vec<Doc> = args.arguments().iter().map(|a| format_node(&a, source)).collect();

        if has_parens {
            parts.push(format_paren_args(&arg_docs));
        } else {
            parts.push(Doc::Text(" ".into()));
            parts.push(Doc::Group(Box::new(format_arg_list(&arg_docs))));
        }
    } else if call.opening_loc().is_some() {
        // Empty parens: foo()
        parts.push(Doc::Text("()".into()));
    }

    // Block
    if let Some(block) = call.block() {
        parts.push(Doc::Text(" ".into()));
        parts.push(Doc::Text(source_text(&block)));
    }

    Doc::Concat(parts)
}

fn format_operator_call(call: &ruby_prism::CallNode<'_>, name: &str, source: &[u8]) -> Doc {
    let receiver = format_node(&call.receiver().unwrap(), source);
    let mut parts = vec![receiver, Doc::Text(format!(" {name} "))];

    if let Some(args) = call.arguments() {
        let arg_list: Vec<Doc> = args.arguments().iter().map(|a| format_node(&a, source)).collect();
        if let Some(first) = arg_list.into_iter().next() {
            parts.push(first);
        }
    }

    Doc::Concat(parts)
}

fn format_arg_list(args: &[Doc]) -> Doc {
    if args.is_empty() {
        return Doc::Concat(vec![]);
    }
    let mut parts: Vec<Doc> = Vec::with_capacity(args.len() * 2 - 1);
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            parts.push(Doc::Text(",".into()));
            parts.push(Doc::Line);
        }
        parts.push(arg.clone());
    }
    Doc::Concat(parts)
}

/// Format parenthesized arguments: `(arg1, arg2)` or multi-line with indentation.
fn format_paren_args(arg_docs: &[Doc]) -> Doc {
    let inner = format_arg_list(arg_docs);
    Doc::Group(Box::new(Doc::Concat(vec![
        Doc::Text("(".into()),
        Doc::Indent(Box::new(Doc::Concat(vec![Doc::Softline, inner]))),
        Doc::Softline,
        Doc::Text(")".into()),
    ])))
}

fn format_local_variable_write(node: &Node<'_>, source: &[u8]) -> Doc {
    let write = node.as_local_variable_write_node().unwrap();
    let name = String::from_utf8_lossy(write.name().as_slice()).into_owned();
    let value = format_node(&write.value(), source);

    Doc::Concat(vec![
        Doc::Text(format!("{name} = ")),
        value,
    ])
}

fn format_if(node: &Node<'_>, source: &[u8]) -> Doc {
    let if_node = node.as_if_node().unwrap();

    let predicate = format_node(&if_node.predicate(), source);

    let mut parts = vec![
        Doc::Text("if ".into()),
        predicate,
    ];

    if let Some(stmts) = if_node.statements() {
        parts.push(Doc::Indent(Box::new(Doc::Concat(vec![
            Doc::Hardline,
            format_node(&stmts.as_node(), source),
        ]))));
    }

    if let Some(subsequent) = if_node.subsequent() {
        parts.push(Doc::Hardline);
        match &subsequent {
            Node::ElseNode { .. } => {
                let else_node = subsequent.as_else_node().unwrap();
                parts.push(Doc::Text("else".into()));
                if let Some(stmts) = else_node.statements() {
                    parts.push(Doc::Indent(Box::new(Doc::Concat(vec![
                        Doc::Hardline,
                        format_node(&stmts.as_node(), source),
                    ]))));
                }
            }
            Node::IfNode { .. } => {
                // elsif
                let elsif = format_if(&subsequent, source);
                // Replace leading "if" with "elsif"
                if let Doc::Concat(mut inner) = elsif {
                    if let Some(Doc::Text(t)) = inner.first_mut() {
                        if t.starts_with("if ") {
                            *t = format!("els{t}");
                        }
                    }
                    // Remove trailing "end" from elsif chain
                    if let Some(Doc::Text(t)) = inner.last() {
                        if t == "end" {
                            inner.pop();
                            // Also remove the Hardline before "end"
                            if let Some(Doc::Hardline) = inner.last() {
                                inner.pop();
                            }
                        }
                    }
                    parts.push(Doc::Concat(inner));
                }
            }
            _ => {
                parts.push(Doc::Text(source_text(&subsequent)));
            }
        }
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}
