use ruby_prism::Node;
use unicode_width::UnicodeWidthStr;

use crate::config::{
    ArgumentAlignment, BlockDelimiters, Config, FrozenStringLiteral, HashBraces, HashSyntax,
    MethodChainDotStyle, MethodChainStyle, StringQuotes, TrailingComma,
};
use crate::ir::Doc;

pub struct CommentInfo {
    pub start: usize,
    pub end: usize,
    pub text: String,
}

#[allow(dead_code)]
pub struct FormatContext<'a> {
    pub source: &'a [u8],
    pub comments: Vec<CommentInfo>,
    pub config: &'a Config,
}

impl FormatContext<'_> {
    fn comments_in_range(&self, from: usize, to: usize) -> Vec<&CommentInfo> {
        self.comments
            .iter()
            .filter(|c| c.start >= from && c.end <= to)
            .collect()
    }
}

pub fn format_node(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    match node {
        Node::ProgramNode { .. } => {
            let node = node.as_program_node().unwrap();
            let body = node.statements().body();
            let mut parts = Vec::new();

            // frozen_string_literal magic comment
            if ctx.config.frozen_string_literal == FrozenStringLiteral::Always {
                let already_has = ctx
                    .comments
                    .iter()
                    .any(|c| c.text.contains("frozen_string_literal"));
                if !already_has {
                    parts.push(Doc::Text("# frozen_string_literal: true".into()));
                    parts.push(Doc::Hardline);
                    if body.first().is_some() || !ctx.comments.is_empty() {
                        parts.push(Doc::Hardline);
                    }
                }
            }

            if let Some(first) = body.first() {
                emit_leading_gap(&mut parts, 0, first.location().start_offset(), ctx);
            }
            parts.push(format_statements(&body, ctx));
            Doc::Concat(parts)
        }
        Node::StatementsNode { .. } => {
            let node = node.as_statements_node().unwrap();
            format_statements(&node.body(), ctx)
        }
        Node::ClassNode { .. } => format_class(node, ctx),
        Node::ModuleNode { .. } => format_module(node, ctx),
        Node::SingletonClassNode { .. } => format_singleton_class(node, ctx),
        Node::DefNode { .. } => format_def(node, ctx),
        Node::CallNode { .. } => format_call(node, ctx),
        Node::BeginNode { .. } => format_begin(node, ctx),
        Node::RescueNode { .. } => format_rescue(node, ctx),
        Node::EnsureNode { .. } => format_ensure(node, ctx),
        Node::BlockNode { .. } => format_block(node, ctx),
        Node::CaseNode { .. } => format_case(node, ctx),
        Node::CaseMatchNode { .. } => format_case_match(node, ctx),
        Node::WhenNode { .. } => format_when(node, ctx),
        Node::InNode { .. } => format_in(node, ctx),
        Node::LocalVariableWriteNode { .. } => format_local_variable_write(node, ctx),
        Node::InstanceVariableWriteNode { .. } => format_instance_variable_write(node, ctx),
        Node::ClassVariableWriteNode { .. } => format_variable_write(node, ctx),
        Node::GlobalVariableWriteNode { .. } => format_variable_write(node, ctx),
        Node::ConstantWriteNode { .. } => format_variable_write(node, ctx),
        Node::MultiWriteNode { .. } => format_multi_write(node, ctx),
        Node::IfNode { .. } => format_if(node, ctx),
        Node::UnlessNode { .. } => format_unless(node, ctx),
        Node::WhileNode { .. } => format_while(node, ctx),
        Node::UntilNode { .. } => format_until(node, ctx),
        Node::ForNode { .. } => format_for(node, ctx),
        Node::LambdaNode { .. } => format_lambda(node, ctx),
        Node::ArrayNode { .. } => format_array(node, ctx),
        Node::HashNode { .. } => format_hash(node, ctx),
        Node::AssocNode { .. } => format_assoc(node, ctx),
        Node::StringNode { .. } => format_string(node, ctx),
        Node::InterpolatedStringNode { .. } => format_interpolated_string(node, ctx),
        Node::ParenthesesNode { .. } => format_parentheses(node, ctx),
        Node::RangeNode { .. } => format_range(node, ctx),
        Node::AndNode { .. } => format_and_or(node, ctx),
        Node::OrNode { .. } => format_and_or(node, ctx),
        Node::ReturnNode { .. } => format_keyword_with_args(node, "return", ctx),
        Node::BreakNode { .. } => format_keyword_with_args(node, "break", ctx),
        Node::NextNode { .. } => format_keyword_with_args(node, "next", ctx),
        Node::YieldNode { .. } => format_yield(node, ctx),
        Node::SuperNode { .. } => format_super(node, ctx),
        Node::RescueModifierNode { .. } => format_rescue_modifier(node, ctx),
        // Compound assignments: ||=, &&=, +=, etc.
        Node::LocalVariableOrWriteNode { .. }
        | Node::LocalVariableAndWriteNode { .. }
        | Node::LocalVariableOperatorWriteNode { .. }
        | Node::InstanceVariableOrWriteNode { .. }
        | Node::InstanceVariableAndWriteNode { .. }
        | Node::InstanceVariableOperatorWriteNode { .. }
        | Node::ClassVariableOrWriteNode { .. }
        | Node::ClassVariableAndWriteNode { .. }
        | Node::ClassVariableOperatorWriteNode { .. }
        | Node::GlobalVariableOrWriteNode { .. }
        | Node::GlobalVariableAndWriteNode { .. }
        | Node::GlobalVariableOperatorWriteNode { .. }
        | Node::ConstantOperatorWriteNode { .. }
        | Node::ConstantOrWriteNode { .. }
        | Node::ConstantAndWriteNode { .. } => format_compound_assign(node, ctx),
        // defined?
        Node::DefinedNode { .. } => format_defined(node, ctx),
        // retry
        Node::RetryNode { .. } => Doc::Text("retry".into()),
        // Constant path: Foo::Bar::Baz
        Node::ConstantPathNode { .. } => format_constant_path(node, ctx),
        // Splat: *args, **kwargs, &block
        Node::SplatNode { .. } | Node::AssocSplatNode { .. } => format_splat(node, ctx),
        _ => Doc::Text(source_text(node)),
    }
}

fn source_text(node: &Node<'_>) -> String {
    let loc = node.location();
    String::from_utf8_lossy(loc.as_slice()).into_owned()
}

// ---------------------------------------------------------------------------
// Gap helpers — emit Hardlines and comments between two source offsets
// ---------------------------------------------------------------------------

/// Emit a Hardline, plus an extra one if there was a blank line in source.
fn emit_newlines(parts: &mut Vec<Doc>, from: usize, to: usize, ctx: &FormatContext) {
    if from >= to {
        parts.push(Doc::Hardline);
        return;
    }
    let between = &ctx.source[from..to];
    let newline_count = between.iter().filter(|&&b| b == b'\n').count();
    parts.push(Doc::Hardline);
    if newline_count > 1 {
        parts.push(Doc::Hardline);
    }
}

/// Emit comments in a gap between two positions.
/// Always emits at least one Hardline (as a separator before the next item).
/// Trailing comments (on the same line as the previous item) are emitted
/// before the Hardline with a space prefix.
fn emit_gap(parts: &mut Vec<Doc>, from: usize, to: usize, ctx: &FormatContext) {
    if from >= to {
        parts.push(Doc::Hardline);
        return;
    }
    let comments = ctx.comments_in_range(from, to);
    let mut last = from;
    for comment in &comments {
        let between = &ctx.source[last..comment.start];
        if !between.contains(&b'\n') {
            // Trailing comment: same line as previous item
            parts.push(Doc::Text(format!(" {}", comment.text)));
        } else {
            emit_newlines(parts, last, comment.start, ctx);
            parts.push(Doc::Text(comment.text.clone()));
        }
        last = comment.end;
    }
    emit_newlines(parts, last, to, ctx);
}

/// Emit leading comments before the first item (no initial Hardline).
fn emit_leading_gap(parts: &mut Vec<Doc>, from: usize, to: usize, ctx: &FormatContext) {
    let comments = ctx.comments_in_range(from, to);
    if comments.is_empty() {
        return;
    }
    let mut last = from;
    for (i, comment) in comments.iter().enumerate() {
        if i > 0 {
            emit_newlines(parts, last, comment.start, ctx);
        }
        parts.push(Doc::Text(comment.text.clone()));
        last = comment.end;
    }
    emit_newlines(parts, last, to, ctx);
}

/// Emit trailing comments after the last item (Hardline before each comment).
fn emit_trailing_gap(parts: &mut Vec<Doc>, from: usize, to: usize, ctx: &FormatContext) {
    let comments = ctx.comments_in_range(from, to);
    let mut last = from;
    for comment in &comments {
        let between = &ctx.source[last..comment.start];
        if !between.contains(&b'\n') {
            parts.push(Doc::Text(format!(" {}", comment.text)));
        } else {
            emit_newlines(parts, last, comment.start, ctx);
            parts.push(Doc::Text(comment.text.clone()));
        }
        last = comment.end;
    }
}

// ---------------------------------------------------------------------------
// Node formatters
// ---------------------------------------------------------------------------

fn format_statements(body: &ruby_prism::NodeList<'_>, ctx: &FormatContext) -> Doc {
    let nodes: Vec<_> = body.iter().collect();
    if nodes.is_empty() {
        return Doc::Concat(vec![]);
    }
    let mut parts: Vec<Doc> = Vec::new();
    for (i, node) in nodes.iter().enumerate() {
        if i > 0 {
            emit_gap(
                &mut parts,
                nodes[i - 1].location().end_offset(),
                node.location().start_offset(),
                ctx,
            );
        }
        parts.push(format_node(node, ctx));
    }
    Doc::Concat(parts)
}

fn format_body(
    parts: &mut Vec<Doc>,
    body: Option<Node<'_>>,
    header_end: usize,
    end_kw_start: usize,
    ctx: &FormatContext,
) {
    if let Some(body) = body {
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            body.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&body, ctx));
        emit_trailing_gap(
            &mut body_parts,
            body.location().end_offset(),
            end_kw_start,
            ctx,
        );
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    } else {
        // No body — still emit comments (e.g. `class Foo; # TODO; end`)
        let comments = ctx.comments_in_range(header_end, end_kw_start);
        if !comments.is_empty() {
            let mut body_parts = Vec::new();
            let mut last = header_end;
            for comment in &comments {
                emit_newlines(&mut body_parts, last, comment.start, ctx);
                body_parts.push(Doc::Text(comment.text.clone()));
                last = comment.end;
            }
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
    }
}

fn format_class(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let class = node.as_class_node().unwrap();
    let name = source_text(&class.constant_path());

    let mut header = format!("class {name}");
    if let Some(superclass) = class.superclass() {
        header.push_str(&format!(" < {}", source_text(&superclass)));
    }

    let header_end = class
        .superclass()
        .map(|s| s.location().end_offset())
        .unwrap_or_else(|| class.constant_path().location().end_offset());
    let end_kw_start = class.end_keyword_loc().start_offset();

    let mut parts = vec![Doc::Text(header)];
    format_body(&mut parts, class.body(), header_end, end_kw_start, ctx);
    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_singleton_class(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let sc = node.as_singleton_class_node().unwrap();
    let expr = source_text(&sc.expression());
    let header_end = sc.expression().location().end_offset();
    let end_kw_start = sc.end_keyword_loc().start_offset();

    let mut parts = vec![Doc::Text(format!("class << {expr}"))];
    format_body(&mut parts, sc.body(), header_end, end_kw_start, ctx);
    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_module(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let module = node.as_module_node().unwrap();
    let name = source_text(&module.constant_path());
    let header_end = module.constant_path().location().end_offset();
    let end_kw_start = module.end_keyword_loc().start_offset();

    let mut parts = vec![Doc::Text(format!("module {name}"))];
    format_body(&mut parts, module.body(), header_end, end_kw_start, ctx);
    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_def(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let def = node.as_def_node().unwrap();
    let name = String::from_utf8_lossy(def.name().as_slice()).into_owned();

    let mut header = format!("def {name}");

    if let Some(params) = def.parameters() {
        header.push('(');
        header.push_str(&format_params(&params));
        header.push(')');
    }

    let header_end = def
        .rparen_loc()
        .map(|l| l.end_offset())
        .or_else(|| def.parameters().map(|p| p.location().end_offset()))
        .unwrap_or_else(|| def.name_loc().end_offset());

    let mut parts = vec![Doc::Text(header)];

    if let Some(end_kw) = def.end_keyword_loc() {
        format_body(
            &mut parts,
            def.body(),
            header_end,
            end_kw.start_offset(),
            ctx,
        );
        parts.push(Doc::Hardline);
        parts.push(Doc::Text("end".into()));
    } else if let Some(body) = def.body() {
        // Endless method: def foo = expr
        parts.push(Doc::Text(" = ".into()));
        parts.push(format_node(&body, ctx));
    }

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

fn format_call(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let call = node.as_call_node().unwrap();
    let name = String::from_utf8_lossy(call.name().as_slice()).into_owned();

    // Unary operators: !x, -x, ~x, +x, not x
    // Detected by: has receiver, no arguments, no call operator
    if call.receiver().is_some() && call.arguments().is_none() && call.call_operator_loc().is_none()
    {
        let receiver = call.receiver().unwrap();
        let src = node.location().as_slice();
        if src.starts_with(b"not ") || src.starts_with(b"not(") {
            return Doc::Concat(vec![Doc::Text("not ".into()), format_node(&receiver, ctx)]);
        }
        let op_str = match name.as_str() {
            "-@" => "-",
            "+@" => "+",
            _ => &name,
        };
        // Check if this is truly a prefix operator (operator before receiver in source)
        if let Some(msg_loc) = call.message_loc()
            && msg_loc.start_offset() < receiver.location().start_offset()
        {
            return Doc::Concat(vec![Doc::Text(op_str.into()), format_node(&receiver, ctx)]);
        }
        // No message_loc unary (shouldn't happen but fallback)
        if call.message_loc().is_none() {
            return Doc::Concat(vec![Doc::Text(op_str.into()), format_node(&receiver, ctx)]);
        }
    }

    // Binary operators: a + b, a == b, etc. (no call operator, has receiver, has arguments)
    if call.call_operator_loc().is_none()
        && call.receiver().is_some()
        && call.arguments().is_some()
        && call.message_loc().is_some()
    {
        return format_operator_call(&call, &name, ctx);
    }

    // Other no-message-loc fallback
    if call.message_loc().is_none() {
        return Doc::Text(source_text(node));
    }

    // Method chain: collect chain segments and wrap in Group
    if call.call_operator_loc().is_some() && call.receiver().is_some() {
        return format_method_chain(node, ctx);
    }

    let mut parts: Vec<Doc> = Vec::new();

    if let Some(receiver) = call.receiver() {
        parts.push(format_node(&receiver, ctx));
    }

    parts.push(Doc::Text(name.clone()));
    let call_width = measure_doc_width(&parts);
    format_call_args_and_block(&call, &mut parts, call_width, ctx);

    Doc::Concat(parts)
}

/// Append arguments (with parens or space-separated) and block to parts.
/// `call_width`: chars before the opening paren (for aligned mode).
fn format_call_args_and_block(
    call: &ruby_prism::CallNode<'_>,
    parts: &mut Vec<Doc>,
    call_width: usize,
    ctx: &FormatContext,
) {
    if let Some(args) = call.arguments() {
        let has_parens = call.opening_loc().is_some();
        let arg_docs: Vec<Doc> = args
            .arguments()
            .iter()
            .map(|a| format_node(&a, ctx))
            .collect();

        if has_parens {
            parts.push(format_paren_args(&arg_docs, call_width, ctx));
        } else {
            parts.push(Doc::Text(" ".into()));
            parts.push(Doc::Group(Box::new(format_arg_list(&arg_docs))));
        }
    } else if call.opening_loc().is_some() {
        parts.push(Doc::Text("()".into()));
    }

    if let Some(block) = call.block() {
        parts.push(Doc::Text(" ".into()));
        parts.push(format_node(&block, ctx));
    }
}

/// Collect a method chain (a.b.c.d) and format with Group so it can break.
fn format_method_chain(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    struct ChainSegment {
        op: String,
        name: String,
        call_doc: Vec<Doc>,
    }

    // Walk the chain recursively, collecting segments deepest-first
    fn collect_chain<'a>(
        node: &Node<'a>,
        segments: &mut Vec<ChainSegment>,
        ctx: &FormatContext,
    ) -> Doc {
        let Some(call) = node.as_call_node() else {
            return format_node(node, ctx);
        };
        if call.call_operator_loc().is_none() || call.receiver().is_none() {
            return format_node(node, ctx);
        }

        let op = call
            .call_operator_loc()
            .map(|loc| String::from_utf8_lossy(loc.as_slice()).into_owned())
            .unwrap_or_else(|| ".".into());
        let name = String::from_utf8_lossy(call.name().as_slice()).into_owned();

        let mut call_doc = Vec::new();
        format_call_args_and_block(&call, &mut call_doc, name.len(), ctx);

        let receiver = call.receiver().unwrap();
        let receiver_doc = collect_chain(&receiver, segments, ctx);

        segments.push(ChainSegment { op, name, call_doc });

        receiver_doc
    }

    let mut segments: Vec<ChainSegment> = Vec::new();
    let receiver_doc = collect_chain(node, &mut segments, ctx);

    // Build: receiver.method1(args) \n .method2(args) ...
    let mut chain_parts: Vec<Doc> = Vec::new();

    // Single call: no grouping needed
    if segments.len() == 1 {
        let seg = &segments[0];
        let mut parts = vec![receiver_doc];
        parts.push(Doc::Text(seg.op.clone()));
        parts.push(Doc::Text(seg.name.clone()));
        parts.extend(seg.call_doc.clone());
        return Doc::Concat(parts);
    }

    // First segment stays inline with receiver
    let first = &segments[0];
    let mut receiver_parts = vec![receiver_doc];
    receiver_parts.push(Doc::Text(first.op.clone()));
    receiver_parts.push(Doc::Text(first.name.clone()));
    receiver_parts.extend(first.call_doc.clone());

    let dot_leading = ctx.config.method_chain_dot == MethodChainDotStyle::Leading;

    for seg in &segments[1..] {
        if dot_leading {
            // .method on new line
            chain_parts.push(Doc::Softline);
            chain_parts.push(Doc::Text(seg.op.clone()));
        } else {
            // method. on previous line, name on new line
            chain_parts.push(Doc::Text(seg.op.clone()));
            chain_parts.push(Doc::Softline);
        }
        chain_parts.push(Doc::Text(seg.name.clone()));
        chain_parts.extend(seg.call_doc.clone());
    }

    let wrap: Box<dyn Fn(Doc) -> Doc> = match ctx.config.method_chain {
        MethodChainStyle::Indented => Box::new(|d| Doc::Indent(Box::new(d))),
        MethodChainStyle::Aligned => {
            // Align to the receiver width (where the first `.` is)
            let receiver_width = measure_doc_width(&receiver_parts);
            Box::new(move |d| Doc::Align(receiver_width, Box::new(d)))
        }
    };

    Doc::Concat(vec![
        Doc::Concat(receiver_parts),
        Doc::Group(Box::new(wrap(Doc::Concat(chain_parts)))),
    ])
}

/// Estimate the flat width of a list of Doc nodes (for alignment).
fn measure_doc_width(docs: &[Doc]) -> usize {
    let mut w = 0;
    for d in docs {
        match d {
            Doc::Text(s) => w += if s.is_ascii() { s.len() } else { UnicodeWidthStr::width(s.as_str()) },
            Doc::Concat(inner) => w += measure_doc_width(inner),
            _ => {}
        }
    }
    w
}

fn format_operator_call(call: &ruby_prism::CallNode<'_>, name: &str, ctx: &FormatContext) -> Doc {
    let receiver = format_node(&call.receiver().unwrap(), ctx);
    let mut parts = vec![receiver, Doc::Text(format!(" {name} "))];

    if let Some(args) = call.arguments() {
        let arg_list: Vec<Doc> = args
            .arguments()
            .iter()
            .map(|a| format_node(&a, ctx))
            .collect();
        if let Some(first) = arg_list.into_iter().next() {
            parts.push(first);
        }
    }

    Doc::Concat(parts)
}

fn format_arg_list(args: &[Doc]) -> Doc {
    format_arg_list_with_trailing(args, false)
}

/// Space-separated list for %w/%i arrays.
fn format_space_separated_list(args: &[Doc]) -> Doc {
    let mut parts: Vec<Doc> = Vec::with_capacity(args.len() * 2 - 1);
    for (i, arg) in args.iter().enumerate() {
        if i > 0 {
            parts.push(Doc::Line);
        }
        parts.push(arg.clone());
    }
    Doc::Concat(parts)
}

fn format_arg_list_with_trailing(args: &[Doc], trailing_comma: bool) -> Doc {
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
    if trailing_comma {
        parts.push(Doc::IfBreak {
            flat: Box::new(Doc::Concat(vec![])),
            break_: Box::new(Doc::Text(",".into())),
        });
    }
    Doc::Concat(parts)
}

/// Format parenthesized arguments: `(arg1, arg2)` or multi-line with indentation.
/// `call_width`: number of chars before the `(`, used for aligned style.
fn format_paren_args(arg_docs: &[Doc], call_width: usize, ctx: &FormatContext) -> Doc {
    let tc = ctx.config.trailing_comma == TrailingComma::Multiline;
    let inner = format_arg_list_with_trailing(arg_docs, tc);

    match ctx.config.argument_alignment {
        ArgumentAlignment::Fixed => Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Text("(".into()),
            Doc::Indent(Box::new(Doc::Concat(vec![Doc::Softline, inner]))),
            Doc::Softline,
            Doc::Text(")".into()),
        ]))),
        ArgumentAlignment::Aligned => {
            // Align to column after "("
            let col = call_width + 1; // +1 for "("
            Doc::Group(Box::new(Doc::Concat(vec![
                Doc::Text("(".into()),
                Doc::Align(col, Box::new(inner)),
                Doc::Text(")".into()),
            ])))
        }
    }
}

fn format_case(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let case = node.as_case_node().unwrap();

    let mut parts = Vec::new();
    parts.push(Doc::Text("case".into()));
    if let Some(pred) = case.predicate() {
        parts.push(Doc::Text(" ".into()));
        parts.push(format_node(&pred, ctx));
    }

    let conditions = case.conditions();
    let mut last_end = case
        .predicate()
        .map(|p| p.location().end_offset())
        .unwrap_or_else(|| case.case_keyword_loc().end_offset());

    for cond in &conditions {
        emit_gap(&mut parts, last_end, cond.location().start_offset(), ctx);
        parts.push(format_node(&cond, ctx));
        last_end = cond.location().end_offset();
    }

    if let Some(else_clause) = case.else_clause() {
        emit_gap(
            &mut parts,
            last_end,
            else_clause.else_keyword_loc().start_offset(),
            ctx,
        );
        parts.push(Doc::Text("else".into()));
        if let Some(stmts) = else_clause.statements() {
            let else_kw_end = else_clause.else_keyword_loc().end_offset();
            let mut body_parts = Vec::new();
            emit_gap(
                &mut body_parts,
                else_kw_end,
                stmts.location().start_offset(),
                ctx,
            );
            body_parts.push(format_node(&stmts.as_node(), ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
        last_end = else_clause
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| else_clause.else_keyword_loc().end_offset());
    }

    emit_gap(
        &mut parts,
        last_end,
        case.end_keyword_loc().start_offset(),
        ctx,
    );
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_when(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let when = node.as_when_node().unwrap();

    let mut parts = Vec::new();
    parts.push(Doc::Text("when ".into()));

    // when conditions (comma-separated)
    let conds: Vec<Doc> = when
        .conditions()
        .iter()
        .map(|c| format_node(&c, ctx))
        .collect();
    for (i, cond) in conds.into_iter().enumerate() {
        if i > 0 {
            parts.push(Doc::Text(", ".into()));
        }
        parts.push(cond);
    }

    if let Some(stmts) = when.statements() {
        let header_end = when
            .then_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| when.conditions().last().unwrap().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    Doc::Concat(parts)
}

fn format_begin(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let begin = node.as_begin_node().unwrap();
    let mut parts = Vec::new();

    let has_begin_kw = begin.begin_keyword_loc().is_some();
    if has_begin_kw {
        parts.push(Doc::Text("begin".into()));
    }

    let mut last_end = begin
        .begin_keyword_loc()
        .map(|l| l.end_offset())
        .unwrap_or_else(|| node.location().start_offset());

    if let Some(stmts) = begin.statements() {
        if has_begin_kw {
            let mut body_parts = Vec::new();
            emit_gap(
                &mut body_parts,
                last_end,
                stmts.location().start_offset(),
                ctx,
            );
            body_parts.push(format_node(&stmts.as_node(), ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        } else {
            parts.push(format_node(&stmts.as_node(), ctx));
        }
        last_end = stmts.location().end_offset();
    }

    if let Some(rescue) = begin.rescue_clause() {
        emit_gap(
            &mut parts,
            last_end,
            rescue.keyword_loc().start_offset(),
            ctx,
        );
        parts.push(format_rescue(&rescue.as_node(), ctx));
        last_end = rescue.location().end_offset();
    }

    if let Some(else_clause) = begin.else_clause() {
        emit_gap(
            &mut parts,
            last_end,
            else_clause.else_keyword_loc().start_offset(),
            ctx,
        );
        parts.push(Doc::Text("else".into()));
        if let Some(stmts) = else_clause.statements() {
            let else_kw_end = else_clause.else_keyword_loc().end_offset();
            let mut body_parts = Vec::new();
            emit_gap(
                &mut body_parts,
                else_kw_end,
                stmts.location().start_offset(),
                ctx,
            );
            body_parts.push(format_node(&stmts.as_node(), ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
        last_end = else_clause
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| else_clause.else_keyword_loc().end_offset());
    }

    if let Some(ensure) = begin.ensure_clause() {
        emit_gap(
            &mut parts,
            last_end,
            ensure.ensure_keyword_loc().start_offset(),
            ctx,
        );
        parts.push(format_ensure(&ensure.as_node(), ctx));
        last_end = ensure
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| ensure.ensure_keyword_loc().end_offset());
    }

    if let Some(end_kw) = begin.end_keyword_loc() {
        emit_gap(&mut parts, last_end, end_kw.start_offset(), ctx);
        parts.push(Doc::Text("end".into()));
    }

    Doc::Concat(parts)
}

fn format_rescue(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let rescue = node.as_rescue_node().unwrap();
    let mut parts = Vec::new();

    parts.push(Doc::Text("rescue".into()));

    let exceptions: Vec<Doc> = rescue
        .exceptions()
        .iter()
        .map(|e| format_node(&e, ctx))
        .collect();
    if !exceptions.is_empty() {
        parts.push(Doc::Text(" ".into()));
        for (i, exc) in exceptions.into_iter().enumerate() {
            if i > 0 {
                parts.push(Doc::Text(", ".into()));
            }
            parts.push(exc);
        }
    }

    if let Some(reference) = rescue.reference() {
        parts.push(Doc::Text(" => ".into()));
        parts.push(format_node(&reference, ctx));
    }

    if let Some(stmts) = rescue.statements() {
        let header_end = rescue
            .then_keyword_loc()
            .map(|l| l.end_offset())
            .or_else(|| rescue.reference().map(|r| r.location().end_offset()))
            .unwrap_or_else(|| {
                rescue
                    .exceptions()
                    .last()
                    .map(|e| e.location().end_offset())
                    .unwrap_or_else(|| rescue.keyword_loc().end_offset())
            });
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    // Chain: rescue A => e; rescue B => e2
    if let Some(subsequent) = rescue.subsequent() {
        let last_end = rescue
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| rescue.keyword_loc().end_offset());
        emit_gap(
            &mut parts,
            last_end,
            subsequent.keyword_loc().start_offset(),
            ctx,
        );
        parts.push(format_rescue(&subsequent.as_node(), ctx));
    }

    Doc::Concat(parts)
}

fn format_ensure(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let ensure = node.as_ensure_node().unwrap();
    let mut parts = vec![Doc::Text("ensure".into())];

    if let Some(stmts) = ensure.statements() {
        let kw_end = ensure.ensure_keyword_loc().end_offset();
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            kw_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    Doc::Concat(parts)
}

fn format_case_match(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let case = node.as_case_match_node().unwrap();

    let mut parts = Vec::new();
    parts.push(Doc::Text("case".into()));
    if let Some(pred) = case.predicate() {
        parts.push(Doc::Text(" ".into()));
        parts.push(format_node(&pred, ctx));
    }

    let conditions = case.conditions();
    let mut last_end = case
        .predicate()
        .map(|p| p.location().end_offset())
        .unwrap_or_else(|| case.case_keyword_loc().end_offset());

    for cond in &conditions {
        emit_gap(&mut parts, last_end, cond.location().start_offset(), ctx);
        parts.push(format_node(&cond, ctx));
        last_end = cond.location().end_offset();
    }

    if let Some(else_clause) = case.else_clause() {
        emit_gap(
            &mut parts,
            last_end,
            else_clause.else_keyword_loc().start_offset(),
            ctx,
        );
        parts.push(Doc::Text("else".into()));
        if let Some(stmts) = else_clause.statements() {
            let else_kw_end = else_clause.else_keyword_loc().end_offset();
            let mut body_parts = Vec::new();
            emit_gap(
                &mut body_parts,
                else_kw_end,
                stmts.location().start_offset(),
                ctx,
            );
            body_parts.push(format_node(&stmts.as_node(), ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
        last_end = else_clause
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| else_clause.else_keyword_loc().end_offset());
    }

    emit_gap(
        &mut parts,
        last_end,
        case.end_keyword_loc().start_offset(),
        ctx,
    );
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_in(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let in_node = node.as_in_node().unwrap();

    let mut parts = Vec::new();
    parts.push(Doc::Text("in ".into()));
    parts.push(format_node(&in_node.pattern(), ctx));

    if let Some(stmts) = in_node.statements() {
        let header_end = in_node
            .then_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| in_node.pattern().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    Doc::Concat(parts)
}

fn format_block(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let block = node.as_block_node().unwrap();
    let original_opening = String::from_utf8_lossy(block.opening_loc().as_slice()).into_owned();
    let original_is_do_end = original_opening == "do";

    // Determine if we should use do...end or braces
    let use_do_end = match ctx.config.block_delimiters {
        BlockDelimiters::Preserve => original_is_do_end,
        BlockDelimiters::Semantic => {
            // Multi-statement or no body → do...end; single expression → braces
            match block.body() {
                None => original_is_do_end,
                Some(ref body) => {
                    if let Some(stmts) = body.as_statements_node() {
                        stmts.body().len() > 1
                    } else {
                        true
                    }
                }
            }
        }
    };

    let mut parts = Vec::new();

    if use_do_end {
        parts.push(Doc::Text("do".into()));
        if let Some(params) = block.parameters() {
            parts.push(Doc::Text(format!(" {}", source_text(&params))));
        }
        let header_end = block
            .parameters()
            .map(|p| p.location().end_offset())
            .unwrap_or_else(|| block.opening_loc().end_offset());
        let end_kw_start = block.closing_loc().start_offset();
        format_body(&mut parts, block.body(), header_end, end_kw_start, ctx);
        parts.push(Doc::Hardline);
        parts.push(Doc::Text("end".into()));
    } else {
        parts.push(Doc::Text("{".into()));
        if let Some(params) = block.parameters() {
            parts.push(Doc::Text(format!(" {}", source_text(&params))));
        }
        if let Some(body) = block.body() {
            parts.push(Doc::Text(" ".into()));
            parts.push(format_node(&body, ctx));
            parts.push(Doc::Text(" ".into()));
        }
        parts.push(Doc::Text("}".into()));
    }

    Doc::Concat(parts)
}

fn format_local_variable_write(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let write = node.as_local_variable_write_node().unwrap();
    let name = String::from_utf8_lossy(write.name().as_slice()).into_owned();
    let value = format_node(&write.value(), ctx);

    Doc::Concat(vec![Doc::Text(format!("{name} = ")), value])
}

fn format_instance_variable_write(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let write = node.as_instance_variable_write_node().unwrap();
    let name = String::from_utf8_lossy(write.name().as_slice()).into_owned();
    let value = format_node(&write.value(), ctx);

    Doc::Concat(vec![Doc::Text(format!("{name} = ")), value])
}

/// Generic name = value formatter for @@var, $var, CONST
fn format_variable_write(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let (name, value) = match node {
        Node::ClassVariableWriteNode { .. } => {
            let w = node.as_class_variable_write_node().unwrap();
            (
                String::from_utf8_lossy(w.name().as_slice()).into_owned(),
                w.value(),
            )
        }
        Node::GlobalVariableWriteNode { .. } => {
            let w = node.as_global_variable_write_node().unwrap();
            (
                String::from_utf8_lossy(w.name().as_slice()).into_owned(),
                w.value(),
            )
        }
        Node::ConstantWriteNode { .. } => {
            let w = node.as_constant_write_node().unwrap();
            (
                String::from_utf8_lossy(w.name().as_slice()).into_owned(),
                w.value(),
            )
        }
        _ => unreachable!(),
    };

    Doc::Concat(vec![
        Doc::Text(format!("{name} = ")),
        format_node(&value, ctx),
    ])
}

fn format_multi_write(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let mw = node.as_multi_write_node().unwrap();

    let mut targets: Vec<Doc> = Vec::new();
    for left in &mw.lefts() {
        targets.push(format_node(&left, ctx));
    }
    if let Some(rest) = mw.rest() {
        targets.push(format_node(&rest, ctx));
    }
    for right in &mw.rights() {
        targets.push(format_node(&right, ctx));
    }

    let mut parts = Vec::new();
    for (i, t) in targets.into_iter().enumerate() {
        if i > 0 {
            parts.push(Doc::Text(", ".into()));
        }
        parts.push(t);
    }
    parts.push(Doc::Text(" = ".into()));
    parts.push(format_node(&mw.value(), ctx));

    Doc::Concat(parts)
}

fn format_if(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let if_node = node.as_if_node().unwrap();

    // Ternary operator: condition ? then : else
    if if_node.if_keyword_loc().is_none() {
        return format_ternary(&if_node, ctx);
    }

    // Postfix: `expr if cond`
    if if_node.end_keyword_loc().is_none()
        && let Some(stmts) = if_node.statements()
    {
        let predicate = format_node(&if_node.predicate(), ctx);
        return Doc::Concat(vec![
            format_node(&stmts.as_node(), ctx),
            Doc::Text(" if ".into()),
            predicate,
        ]);
    }

    let predicate = format_node(&if_node.predicate(), ctx);

    let mut parts = vec![Doc::Text("if ".into()), predicate];

    if let Some(stmts) = if_node.statements() {
        let gap_start = if_node
            .then_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| if_node.predicate().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            gap_start,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    if let Some(subsequent) = if_node.subsequent() {
        let gap_from = if_node
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| if_node.predicate().location().end_offset());
        emit_gap(
            &mut parts,
            gap_from,
            subsequent.location().start_offset(),
            ctx,
        );

        match &subsequent {
            Node::ElseNode { .. } => {
                let else_node = subsequent.as_else_node().unwrap();
                parts.push(Doc::Text("else".into()));
                if let Some(stmts) = else_node.statements() {
                    let else_kw_end = else_node.else_keyword_loc().end_offset();
                    let mut body_parts = Vec::new();
                    emit_gap(
                        &mut body_parts,
                        else_kw_end,
                        stmts.location().start_offset(),
                        ctx,
                    );
                    body_parts.push(format_node(&stmts.as_node(), ctx));
                    parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
                }
            }
            Node::IfNode { .. } => {
                let elsif = format_if(&subsequent, ctx);
                if let Doc::Concat(mut inner) = elsif {
                    if let Some(Doc::Text(t)) = inner.first_mut()
                        && t.starts_with("if ")
                    {
                        *t = format!("els{t}");
                    }
                    // Remove trailing "end" from elsif chain
                    if let Some(Doc::Text(t)) = inner.last()
                        && t == "end"
                    {
                        inner.pop();
                        if let Some(Doc::Hardline) = inner.last() {
                            inner.pop();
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

fn format_ternary(if_node: &ruby_prism::IfNode<'_>, ctx: &FormatContext) -> Doc {
    let predicate = format_node(&if_node.predicate(), ctx);

    let then_doc = if let Some(stmts) = if_node.statements() {
        let body = stmts.body();
        if body.len() == 1 {
            format_node(&body.iter().next().unwrap(), ctx)
        } else {
            Doc::Text(source_text(&stmts.as_node()))
        }
    } else {
        Doc::Text("nil".into())
    };

    let else_doc = if let Some(subsequent) = if_node.subsequent() {
        let else_node = subsequent.as_else_node().unwrap();
        if let Some(stmts) = else_node.statements() {
            let body = stmts.body();
            if body.len() == 1 {
                format_node(&body.iter().next().unwrap(), ctx)
            } else {
                Doc::Text(source_text(&stmts.as_node()))
            }
        } else {
            Doc::Text("nil".into())
        }
    } else {
        Doc::Text("nil".into())
    };

    Doc::Concat(vec![
        predicate,
        Doc::Text(" ? ".into()),
        then_doc,
        Doc::Text(" : ".into()),
        else_doc,
    ])
}

fn format_unless(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let unless = node.as_unless_node().unwrap();
    let predicate = format_node(&unless.predicate(), ctx);

    // Postfix: `expr unless cond`
    if unless.end_keyword_loc().is_none()
        && let Some(stmts) = unless.statements()
    {
        return Doc::Concat(vec![
            format_node(&stmts.as_node(), ctx),
            Doc::Text(" unless ".into()),
            predicate,
        ]);
    }

    let mut parts = vec![Doc::Text("unless ".into()), predicate];

    if let Some(stmts) = unless.statements() {
        let gap_start = unless
            .then_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| unless.predicate().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            gap_start,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    if let Some(else_clause) = unless.else_clause() {
        let gap_from = unless
            .statements()
            .map(|s| s.location().end_offset())
            .unwrap_or_else(|| unless.predicate().location().end_offset());
        emit_gap(
            &mut parts,
            gap_from,
            else_clause.else_keyword_loc().start_offset(),
            ctx,
        );
        parts.push(Doc::Text("else".into()));
        if let Some(stmts) = else_clause.statements() {
            let else_kw_end = else_clause.else_keyword_loc().end_offset();
            let mut body_parts = Vec::new();
            emit_gap(
                &mut body_parts,
                else_kw_end,
                stmts.location().start_offset(),
                ctx,
            );
            body_parts.push(format_node(&stmts.as_node(), ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
    }

    if unless.end_keyword_loc().is_some() {
        parts.push(Doc::Hardline);
        parts.push(Doc::Text("end".into()));
    }

    Doc::Concat(parts)
}

fn format_while(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let w = node.as_while_node().unwrap();
    let predicate = format_node(&w.predicate(), ctx);

    // Postfix: `expr while cond` (no closing_loc)
    if w.closing_loc().is_none()
        && let Some(stmts) = w.statements()
    {
        return Doc::Concat(vec![
            format_node(&stmts.as_node(), ctx),
            Doc::Text(" while ".into()),
            predicate,
        ]);
    }

    let mut parts = vec![Doc::Text("while ".into()), predicate];

    if let Some(stmts) = w.statements() {
        let header_end = w
            .do_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| w.predicate().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_until(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let u = node.as_until_node().unwrap();
    let predicate = format_node(&u.predicate(), ctx);

    // Postfix: `expr until cond`
    if u.closing_loc().is_none()
        && let Some(stmts) = u.statements()
    {
        return Doc::Concat(vec![
            format_node(&stmts.as_node(), ctx),
            Doc::Text(" until ".into()),
            predicate,
        ]);
    }

    let mut parts = vec![Doc::Text("until ".into()), predicate];

    if let Some(stmts) = u.statements() {
        let header_end = u
            .do_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| u.predicate().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_lambda(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let lambda = node.as_lambda_node().unwrap();
    let opening = String::from_utf8_lossy(lambda.opening_loc().as_slice()).into_owned();
    let closing = String::from_utf8_lossy(lambda.closing_loc().as_slice()).into_owned();
    let is_do_end = opening == "do";

    let mut parts = vec![Doc::Text("->".into())];

    if let Some(params) = lambda.parameters() {
        parts.push(Doc::Text(source_text(&params)));
    }

    if is_do_end {
        parts.push(Doc::Text(" do".into()));
        let do_end = lambda.opening_loc().end_offset();
        if let Some(body) = lambda.body() {
            let mut body_parts = Vec::new();
            emit_gap(&mut body_parts, do_end, body.location().start_offset(), ctx);
            body_parts.push(format_node(&body, ctx));
            parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
        }
        parts.push(Doc::Hardline);
        parts.push(Doc::Text(closing));
    } else {
        parts.push(Doc::Text(" { ".into()));
        if let Some(body) = lambda.body() {
            parts.push(format_node(&body, ctx));
            parts.push(Doc::Text(" ".into()));
        }
        parts.push(Doc::Text(closing));
    }

    Doc::Concat(parts)
}

fn format_array(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let array = node.as_array_node().unwrap();

    // No brackets: implicit array (e.g. RHS of multi-assign)
    if array.opening_loc().is_none() {
        let elements: Vec<Doc> = array
            .elements()
            .iter()
            .map(|e| format_node(&e, ctx))
            .collect();
        return Doc::Group(Box::new(format_arg_list(&elements)));
    }

    let opening = String::from_utf8_lossy(array.opening_loc().unwrap().as_slice()).into_owned();
    let closing = array
        .closing_loc()
        .map(|l| String::from_utf8_lossy(l.as_slice()).into_owned())
        .unwrap_or_default();

    let elements: Vec<Doc> = array
        .elements()
        .iter()
        .map(|e| format_node(&e, ctx))
        .collect();
    if elements.is_empty() {
        return Doc::Text(format!("{opening}{closing}"));
    }

    // %w, %i, %W, %I: space-separated word/symbol arrays
    let is_word_array = opening.starts_with("%w")
        || opening.starts_with("%W")
        || opening.starts_with("%i")
        || opening.starts_with("%I");

    let inner = if is_word_array {
        format_space_separated_list(&elements)
    } else {
        let tc = ctx.config.trailing_comma == TrailingComma::Multiline;
        format_arg_list_with_trailing(&elements, tc)
    };
    Doc::Concat(vec![
        Doc::Text(opening),
        Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Indent(Box::new(Doc::Concat(vec![Doc::Softline, inner]))),
            Doc::Softline,
        ]))),
        Doc::Text(closing),
    ])
}

fn format_hash(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let hash = node.as_hash_node().unwrap();
    let elements: Vec<Doc> = hash
        .elements()
        .iter()
        .map(|e| format_node(&e, ctx))
        .collect();

    if elements.is_empty() {
        return Doc::Text("{}".into());
    }

    let tc = ctx.config.trailing_comma == TrailingComma::Multiline;
    let inner = format_arg_list_with_trailing(&elements, tc);
    let space = ctx.config.hash_braces == HashBraces::Space;
    let sep = if space { Doc::Line } else { Doc::Softline };
    Doc::Concat(vec![
        Doc::Text("{".into()),
        Doc::Group(Box::new(Doc::Concat(vec![
            Doc::Indent(Box::new(Doc::Concat(vec![sep.clone(), inner]))),
            sep,
        ]))),
        Doc::Text("}".into()),
    ])
}

fn format_assoc(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let assoc = node.as_assoc_node().unwrap();
    let key_node = assoc.key();
    let value = format_node(&assoc.value(), ctx);
    let has_rocket = assoc.operator_loc().is_some();

    match ctx.config.hash_syntax {
        HashSyntax::Preserve => {
            let key = format_node(&key_node, ctx);
            if has_rocket {
                Doc::Concat(vec![key, Doc::Text(" => ".into()), value])
            } else {
                Doc::Concat(vec![key, Doc::Text(" ".into()), value])
            }
        }
        HashSyntax::Ruby19 => {
            // Convert :key => value to key: value (only for simple symbol keys)
            if has_rocket && let Some(sym) = key_node.as_symbol_node() {
                let name = String::from_utf8_lossy(sym.unescaped());
                // Only convert if the symbol name is a valid identifier
                if is_valid_identifier(&name) {
                    return Doc::Concat(vec![
                        Doc::Text(format!("{name}:")),
                        Doc::Text(" ".into()),
                        value,
                    ]);
                }
            }
            let key = format_node(&key_node, ctx);
            if has_rocket {
                Doc::Concat(vec![key, Doc::Text(" => ".into()), value])
            } else {
                Doc::Concat(vec![key, Doc::Text(" ".into()), value])
            }
        }
        HashSyntax::HashRockets => {
            // Convert key: value to :key => value
            if !has_rocket && let Some(sym) = key_node.as_symbol_node() {
                let name = String::from_utf8_lossy(sym.unescaped());
                return Doc::Concat(vec![
                    Doc::Text(format!(":{name}")),
                    Doc::Text(" => ".into()),
                    value,
                ]);
            }
            let key = format_node(&key_node, ctx);
            if has_rocket {
                Doc::Concat(vec![key, Doc::Text(" => ".into()), value])
            } else {
                Doc::Concat(vec![key, Doc::Text(" ".into()), value])
            }
        }
    }
}

fn is_valid_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn format_string(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let string = node.as_string_node().unwrap();

    let Some(opening_loc) = string.opening_loc() else {
        return Doc::Text(source_text(node));
    };
    let opening = String::from_utf8_lossy(opening_loc.as_slice()).into_owned();

    // Heredoc: preserve content, force surrounding Group to break
    if opening.starts_with("<<") {
        let content = String::from_utf8_lossy(string.content_loc().as_slice()).into_owned();
        let closing = string
            .closing_loc()
            .map(|l| String::from_utf8_lossy(l.as_slice()).into_owned())
            .unwrap_or_default();
        return Doc::Concat(vec![
            Doc::Text(opening),
            Doc::BreakParent,
            Doc::Align(
                0,
                Box::new(Doc::Concat(vec![
                    Doc::Hardline,
                    Doc::Text(content),
                    Doc::Text(closing.trim_end_matches('\n').to_string()),
                ])),
            ),
        ]);
    }

    // Only handle regular quoted strings (not %q, etc.)
    if opening != "\"" && opening != "'" {
        return Doc::Text(source_text(node));
    }

    let content = String::from_utf8_lossy(string.content_loc().as_slice()).into_owned();
    let unescaped = String::from_utf8_lossy(string.unescaped()).into_owned();

    match ctx.config.string_quotes {
        StringQuotes::Preserve => Doc::Text(source_text(node)),
        StringQuotes::Single => {
            // Convert to single quotes if safe:
            // - no single quotes in content
            // - no special escapes (content == unescaped, except for \' which won't appear)
            if opening == "'" {
                return Doc::Text(source_text(node));
            }
            // If unescaped content contains single quote, keep double
            if unescaped.contains('\'') {
                return Doc::Text(source_text(node));
            }
            // If content has escape sequences (backslash followed by something
            // other than backslash or single quote), keep double quotes
            if has_special_escapes(&content) {
                return Doc::Text(source_text(node));
            }
            // Safe to convert: re-escape backslashes for single-quote context
            let single_content = content.replace("\\'", "'").replace("\\\"", "\"");
            Doc::Text(format!("'{single_content}'"))
        }
        StringQuotes::Double => {
            if opening == "\"" {
                return Doc::Text(source_text(node));
            }
            // Convert from single to double: need to escape embedded double quotes
            // and interpret single-quote escapes
            let double_content = content.replace('"', "\\\"").replace("\\'", "'");
            Doc::Text(format!("\"{double_content}\""))
        }
    }
}

/// Check if a string content has special escape sequences (beyond \\ and \')
fn has_special_escapes(content: &str) -> bool {
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() {
            match bytes[i + 1] {
                b'\\' | b'\'' => i += 2,
                _ => return true,
            }
        } else {
            i += 1;
        }
    }
    false
}

fn format_interpolated_string(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let interp = node.as_interpolated_string_node().unwrap();

    // Heredoc: preserve content, force surrounding Group to break
    if let Some(opening) = interp.opening_loc() {
        let opening_str = String::from_utf8_lossy(opening.as_slice()).into_owned();
        if opening_str.starts_with("<<") {
            let mut content_parts = vec![Doc::Hardline];
            for part in &interp.parts() {
                content_parts.push(Doc::Text(source_text(&part)));
            }
            if let Some(closing) = interp.closing_loc() {
                content_parts.push(Doc::Text(
                    String::from_utf8_lossy(closing.as_slice())
                        .trim_end_matches('\n')
                        .to_string(),
                ));
            }
            return Doc::Concat(vec![
                Doc::Text(opening_str),
                Doc::BreakParent,
                Doc::Align(0, Box::new(Doc::Concat(content_parts))),
            ]);
        }
    }

    let mut parts = Vec::new();
    if let Some(opening) = interp.opening_loc() {
        parts.push(Doc::Text(
            String::from_utf8_lossy(opening.as_slice()).into_owned(),
        ));
    }

    for part in &interp.parts() {
        match &part {
            Node::StringNode { .. } => {
                // Literal string segment — preserve as-is (includes escapes)
                parts.push(Doc::Text(source_text(&part)));
            }
            Node::EmbeddedStatementsNode { .. } => {
                let embedded = part.as_embedded_statements_node().unwrap();
                parts.push(Doc::Text("#{".into()));
                if let Some(stmts) = embedded.statements() {
                    let body = stmts.body();
                    if body.len() == 1 {
                        parts.push(format_node(&body.iter().next().unwrap(), ctx));
                    } else {
                        parts.push(Doc::Text(source_text(&stmts.as_node())));
                    }
                }
                parts.push(Doc::Text("}".into()));
            }
            _ => {
                parts.push(Doc::Text(source_text(&part)));
            }
        }
    }

    if let Some(closing) = interp.closing_loc() {
        parts.push(Doc::Text(
            String::from_utf8_lossy(closing.as_slice()).into_owned(),
        ));
    }

    Doc::Concat(parts)
}

fn format_parentheses(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let paren = node.as_parentheses_node().unwrap();
    let mut parts = vec![Doc::Text("(".into())];
    if let Some(body) = paren.body() {
        parts.push(format_node(&body, ctx));
    }
    parts.push(Doc::Text(")".into()));
    Doc::Concat(parts)
}

fn format_range(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let range = node.as_range_node().unwrap();
    let op = if range.is_exclude_end() { "..." } else { ".." };
    let mut parts = Vec::new();
    if let Some(left) = range.left() {
        parts.push(format_node(&left, ctx));
    }
    parts.push(Doc::Text(op.into()));
    if let Some(right) = range.right() {
        parts.push(format_node(&right, ctx));
    }
    Doc::Concat(parts)
}

fn format_keyword_with_args(node: &Node<'_>, keyword: &str, ctx: &FormatContext) -> Doc {
    let args = match node {
        Node::ReturnNode { .. } => node.as_return_node().unwrap().arguments(),
        Node::BreakNode { .. } => node.as_break_node().unwrap().arguments(),
        Node::NextNode { .. } => node.as_next_node().unwrap().arguments(),
        _ => unreachable!(),
    };

    let mut parts = vec![Doc::Text(keyword.into())];
    if let Some(args) = args {
        let arg_docs: Vec<Doc> = args
            .arguments()
            .iter()
            .map(|a| format_node(&a, ctx))
            .collect();
        parts.push(Doc::Text(" ".into()));
        parts.push(Doc::Group(Box::new(format_arg_list(&arg_docs))));
    }
    Doc::Concat(parts)
}

fn format_yield(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let y = node.as_yield_node().unwrap();
    let mut parts = vec![Doc::Text("yield".into())];

    if let Some(args) = y.arguments() {
        let arg_docs: Vec<Doc> = args
            .arguments()
            .iter()
            .map(|a| format_node(&a, ctx))
            .collect();
        if y.lparen_loc().is_some() {
            parts.push(Doc::Text("(".into()));
            parts.push(Doc::Group(Box::new(format_arg_list(&arg_docs))));
            parts.push(Doc::Text(")".into()));
        } else {
            parts.push(Doc::Text(" ".into()));
            parts.push(format_arg_list(&arg_docs));
        }
    } else if y.lparen_loc().is_some() {
        parts.push(Doc::Text("()".into()));
    }

    Doc::Concat(parts)
}

fn format_super(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let s = node.as_super_node().unwrap();
    let mut parts = vec![Doc::Text("super".into())];

    if let Some(args) = s.arguments() {
        let arg_docs: Vec<Doc> = args
            .arguments()
            .iter()
            .map(|a| format_node(&a, ctx))
            .collect();
        if s.lparen_loc().is_some() {
            parts.push(Doc::Text("(".into()));
            parts.push(Doc::Group(Box::new(format_arg_list(&arg_docs))));
            parts.push(Doc::Text(")".into()));
        } else {
            parts.push(Doc::Text(" ".into()));
            parts.push(format_arg_list(&arg_docs));
        }
    } else if s.lparen_loc().is_some() {
        parts.push(Doc::Text("()".into()));
    }

    if let Some(block) = s.block() {
        parts.push(Doc::Text(" ".into()));
        parts.push(format_node(&block, ctx));
    }

    Doc::Concat(parts)
}

fn format_rescue_modifier(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let rm = node.as_rescue_modifier_node().unwrap();
    Doc::Concat(vec![
        format_node(&rm.expression(), ctx),
        Doc::Text(" rescue ".into()),
        format_node(&rm.rescue_expression(), ctx),
    ])
}

fn format_and_or(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let (left, right, op) = match node {
        Node::AndNode { .. } => {
            let n = node.as_and_node().unwrap();
            let op = String::from_utf8_lossy(n.operator_loc().as_slice()).into_owned();
            (n.left(), n.right(), op)
        }
        Node::OrNode { .. } => {
            let n = node.as_or_node().unwrap();
            let op = String::from_utf8_lossy(n.operator_loc().as_slice()).into_owned();
            (n.left(), n.right(), op)
        }
        _ => unreachable!(),
    };

    Doc::Concat(vec![
        format_node(&left, ctx),
        Doc::Text(format!(" {op} ")),
        format_node(&right, ctx),
    ])
}

fn format_for(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let f = node.as_for_node().unwrap();
    let index = source_text(&f.index());
    let collection = format_node(&f.collection(), ctx);

    let mut parts = vec![Doc::Text(format!("for {index} in ")), collection];

    if let Some(stmts) = f.statements() {
        let header_end = f
            .do_keyword_loc()
            .map(|l| l.end_offset())
            .unwrap_or_else(|| f.collection().location().end_offset());
        let mut body_parts = Vec::new();
        emit_gap(
            &mut body_parts,
            header_end,
            stmts.location().start_offset(),
            ctx,
        );
        body_parts.push(format_node(&stmts.as_node(), ctx));
        parts.push(Doc::Indent(Box::new(Doc::Concat(body_parts))));
    }

    parts.push(Doc::Hardline);
    parts.push(Doc::Text("end".into()));

    Doc::Concat(parts)
}

fn format_compound_assign(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let value_node = extract_compound_assign_value(node);
    let name_loc = extract_compound_assign_name_loc(node);
    let op_loc = extract_compound_assign_op_loc(node);

    if let (Some(value), Some(name_loc), Some(op_loc)) = (value_node, name_loc, op_loc) {
        let name = String::from_utf8_lossy(name_loc.as_slice()).into_owned();
        let op = String::from_utf8_lossy(op_loc.as_slice()).into_owned();
        Doc::Concat(vec![
            Doc::Text(format!("{name} {op} ")),
            format_node(&value, ctx),
        ])
    } else {
        Doc::Text(source_text(node))
    }
}

fn extract_compound_assign_name_loc<'a>(node: &Node<'a>) -> Option<ruby_prism::Location<'a>> {
    match node {
        Node::LocalVariableOrWriteNode { .. } => {
            Some(node.as_local_variable_or_write_node().unwrap().name_loc())
        }
        Node::LocalVariableAndWriteNode { .. } => {
            Some(node.as_local_variable_and_write_node().unwrap().name_loc())
        }
        Node::LocalVariableOperatorWriteNode { .. } => Some(
            node.as_local_variable_operator_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::InstanceVariableOrWriteNode { .. } => Some(
            node.as_instance_variable_or_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::InstanceVariableAndWriteNode { .. } => Some(
            node.as_instance_variable_and_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::InstanceVariableOperatorWriteNode { .. } => Some(
            node.as_instance_variable_operator_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::ClassVariableOrWriteNode { .. } => {
            Some(node.as_class_variable_or_write_node().unwrap().name_loc())
        }
        Node::ClassVariableAndWriteNode { .. } => {
            Some(node.as_class_variable_and_write_node().unwrap().name_loc())
        }
        Node::ClassVariableOperatorWriteNode { .. } => Some(
            node.as_class_variable_operator_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::GlobalVariableOrWriteNode { .. } => {
            Some(node.as_global_variable_or_write_node().unwrap().name_loc())
        }
        Node::GlobalVariableAndWriteNode { .. } => {
            Some(node.as_global_variable_and_write_node().unwrap().name_loc())
        }
        Node::GlobalVariableOperatorWriteNode { .. } => Some(
            node.as_global_variable_operator_write_node()
                .unwrap()
                .name_loc(),
        ),
        Node::ConstantOperatorWriteNode { .. } => {
            Some(node.as_constant_operator_write_node().unwrap().name_loc())
        }
        Node::ConstantOrWriteNode { .. } => {
            Some(node.as_constant_or_write_node().unwrap().name_loc())
        }
        Node::ConstantAndWriteNode { .. } => {
            Some(node.as_constant_and_write_node().unwrap().name_loc())
        }
        _ => None,
    }
}

fn extract_compound_assign_op_loc<'a>(node: &Node<'a>) -> Option<ruby_prism::Location<'a>> {
    match node {
        Node::LocalVariableOrWriteNode { .. } => Some(
            node.as_local_variable_or_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::LocalVariableAndWriteNode { .. } => Some(
            node.as_local_variable_and_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::LocalVariableOperatorWriteNode { .. } => Some(
            node.as_local_variable_operator_write_node()
                .unwrap()
                .binary_operator_loc(),
        ),
        Node::InstanceVariableOrWriteNode { .. } => Some(
            node.as_instance_variable_or_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::InstanceVariableAndWriteNode { .. } => Some(
            node.as_instance_variable_and_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::InstanceVariableOperatorWriteNode { .. } => Some(
            node.as_instance_variable_operator_write_node()
                .unwrap()
                .binary_operator_loc(),
        ),
        Node::ClassVariableOrWriteNode { .. } => Some(
            node.as_class_variable_or_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::ClassVariableAndWriteNode { .. } => Some(
            node.as_class_variable_and_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::ClassVariableOperatorWriteNode { .. } => Some(
            node.as_class_variable_operator_write_node()
                .unwrap()
                .binary_operator_loc(),
        ),
        Node::GlobalVariableOrWriteNode { .. } => Some(
            node.as_global_variable_or_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::GlobalVariableAndWriteNode { .. } => Some(
            node.as_global_variable_and_write_node()
                .unwrap()
                .operator_loc(),
        ),
        Node::GlobalVariableOperatorWriteNode { .. } => Some(
            node.as_global_variable_operator_write_node()
                .unwrap()
                .binary_operator_loc(),
        ),
        Node::ConstantOperatorWriteNode { .. } => Some(
            node.as_constant_operator_write_node()
                .unwrap()
                .binary_operator_loc(),
        ),
        Node::ConstantOrWriteNode { .. } => {
            Some(node.as_constant_or_write_node().unwrap().operator_loc())
        }
        Node::ConstantAndWriteNode { .. } => {
            Some(node.as_constant_and_write_node().unwrap().operator_loc())
        }
        _ => None,
    }
}

fn extract_compound_assign_value<'a>(node: &Node<'a>) -> Option<Node<'a>> {
    match node {
        Node::LocalVariableOrWriteNode { .. } => {
            Some(node.as_local_variable_or_write_node().unwrap().value())
        }
        Node::LocalVariableAndWriteNode { .. } => {
            Some(node.as_local_variable_and_write_node().unwrap().value())
        }
        Node::LocalVariableOperatorWriteNode { .. } => Some(
            node.as_local_variable_operator_write_node()
                .unwrap()
                .value(),
        ),
        Node::InstanceVariableOrWriteNode { .. } => {
            Some(node.as_instance_variable_or_write_node().unwrap().value())
        }
        Node::InstanceVariableAndWriteNode { .. } => {
            Some(node.as_instance_variable_and_write_node().unwrap().value())
        }
        Node::InstanceVariableOperatorWriteNode { .. } => Some(
            node.as_instance_variable_operator_write_node()
                .unwrap()
                .value(),
        ),
        Node::ClassVariableOrWriteNode { .. } => {
            Some(node.as_class_variable_or_write_node().unwrap().value())
        }
        Node::ClassVariableAndWriteNode { .. } => {
            Some(node.as_class_variable_and_write_node().unwrap().value())
        }
        Node::ClassVariableOperatorWriteNode { .. } => Some(
            node.as_class_variable_operator_write_node()
                .unwrap()
                .value(),
        ),
        Node::GlobalVariableOrWriteNode { .. } => {
            Some(node.as_global_variable_or_write_node().unwrap().value())
        }
        Node::GlobalVariableAndWriteNode { .. } => {
            Some(node.as_global_variable_and_write_node().unwrap().value())
        }
        Node::GlobalVariableOperatorWriteNode { .. } => Some(
            node.as_global_variable_operator_write_node()
                .unwrap()
                .value(),
        ),
        Node::ConstantOperatorWriteNode { .. } => {
            Some(node.as_constant_operator_write_node().unwrap().value())
        }
        Node::ConstantOrWriteNode { .. } => Some(node.as_constant_or_write_node().unwrap().value()),
        Node::ConstantAndWriteNode { .. } => {
            Some(node.as_constant_and_write_node().unwrap().value())
        }
        _ => None,
    }
}

fn format_defined(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    let defined = node.as_defined_node().unwrap();
    Doc::Concat(vec![
        Doc::Text("defined?(".into()),
        format_node(&defined.value(), ctx),
        Doc::Text(")".into()),
    ])
}

fn format_constant_path(node: &Node<'_>, _ctx: &FormatContext) -> Doc {
    let cp = node.as_constant_path_node().unwrap();
    let mut parts = Vec::new();
    if let Some(parent) = cp.parent() {
        parts.push(Doc::Text(source_text(&parent)));
    }
    parts.push(Doc::Text("::".into()));
    let name = String::from_utf8_lossy(cp.name_loc().as_slice()).into_owned();
    parts.push(Doc::Text(name));
    Doc::Concat(parts)
}

fn format_splat(node: &Node<'_>, ctx: &FormatContext) -> Doc {
    match node {
        Node::SplatNode { .. } => {
            let splat = node.as_splat_node().unwrap();
            if let Some(expr) = splat.expression() {
                Doc::Concat(vec![Doc::Text("*".into()), format_node(&expr, ctx)])
            } else {
                Doc::Text("*".into())
            }
        }
        Node::AssocSplatNode { .. } => {
            let splat = node.as_assoc_splat_node().unwrap();
            if let Some(expr) = splat.value() {
                Doc::Concat(vec![Doc::Text("**".into()), format_node(&expr, ctx)])
            } else {
                Doc::Text("**".into())
            }
        }
        _ => Doc::Text(source_text(node)),
    }
}
