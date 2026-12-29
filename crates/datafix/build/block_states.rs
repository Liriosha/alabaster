use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::java::{Token, matching, read_tokens};

type Props = BTreeMap<String, String>;

enum Expr {
    Str(String),
    Int(i64),
    Name(String),
    Call(String, Vec<Expr>),
}

pub fn generate(datafix: &Path) -> String {
    let tokens = read_tokens(&datafix.join("fixes/BlockStateData.java"));
    let constants = map_constants(&tokens);
    let bodies = bootstrap_bodies(&tokens);
    let mut out = String::new();
    for method in initializer_order(&tokens) {
        let body = bodies
            .get(&method)
            .unwrap_or_else(|| panic!("no body for {method}"));
        for line in registrations(body, &constants) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    assert!(
        out.lines().count() > 1000,
        "BlockStateData: too few registrations"
    );
    out
}

fn map_constants(tokens: &[Token]) -> HashMap<String, Props> {
    let mut constants = HashMap::new();
    for i in 2..tokens.len() {
        if !(tokens[i].ident() == Some("Map")
            && tokens[i + 1].is('<')
            && tokens[i - 1].ident() == Some("final")
            && tokens[i - 2].ident() == Some("static"))
        {
            continue;
        }
        let close = (i + 1..tokens.len())
            .find(|&j| tokens[j].is('>'))
            .expect("generic end");
        let name = tokens[close + 1].ident().expect("constant name").to_owned();
        assert!(tokens[close + 2].is('='), "constant {name} has no value");
        let mut position = close + 3;
        let expr = parse_expr(tokens, &mut position);
        let props = evaluate_map(&expr, &constants);
        constants.insert(name, props);
    }
    constants
}

fn bootstrap_bodies(tokens: &[Token]) -> HashMap<String, &[Token]> {
    let mut bodies = HashMap::new();
    for i in 0..tokens.len().saturating_sub(5) {
        let Some(name) = tokens[i + 1].ident() else {
            continue;
        };
        if tokens[i].ident() == Some("void")
            && name.starts_with("bootstrap")
            && tokens[i + 2].is('(')
            && tokens[i + 3].is(')')
            && tokens[i + 4].is('{')
        {
            let end = matching(tokens, i + 4);
            bodies.insert(name.to_owned(), &tokens[i + 5..end]);
        }
    }
    bodies
}

fn initializer_order(tokens: &[Token]) -> Vec<String> {
    let start = (0..tokens.len() - 1)
        .rev()
        .find(|&i| tokens[i].ident() == Some("static") && tokens[i + 1].is('{'))
        .expect("static initializer");
    let end = matching(tokens, start + 1);
    (start + 2..end)
        .filter(|&i| tokens[i + 1].is('('))
        .filter_map(|i| {
            tokens[i]
                .ident()
                .filter(|name| name.starts_with("bootstrap"))
                .map(str::to_owned)
        })
        .collect()
}

fn registrations(body: &[Token], constants: &HashMap<String, Props>) -> Vec<String> {
    let mut lines = Vec::new();
    let mut i = 0;
    while i < body.len() {
        assert!(
            body[i].ident() == Some("register") && body[i + 1].is('('),
            "unexpected token {:?} in a bootstrap body",
            body[i]
        );
        let mut position = i + 2;
        let args = parse_args(body, &mut position);
        assert!(body[position].is(';'), "register not followed by ';'");
        i = position + 1;
        let Some(Expr::Int(id)) = args.first() else {
            panic!("register without an id")
        };
        let mut fields = vec![id.to_string()];
        for state in &args[1..] {
            let (name, props) = evaluate_create(state, constants);
            fields.push(name);
            fields.push(
                props
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect::<Vec<_>>()
                    .join(";"),
            );
        }
        lines.push(fields.join("\t"));
    }
    lines
}

fn parse_args(tokens: &[Token], position: &mut usize) -> Vec<Expr> {
    let mut args = Vec::new();
    if tokens[*position].is(')') {
        *position += 1;
        return args;
    }
    loop {
        args.push(parse_expr(tokens, position));
        let separator = &tokens[*position];
        *position += 1;
        if separator.is(')') {
            return args;
        }
        assert!(separator.is(','), "expected ',' got {separator:?}");
    }
}

fn parse_expr(tokens: &[Token], position: &mut usize) -> Expr {
    let token = tokens[*position].clone();
    *position += 1;
    match token {
        Token::Str(text) => Expr::Str(text),
        Token::Int(value) => Expr::Int(value),
        Token::Ident(name) if tokens[*position].is('(') => {
            *position += 1;
            Expr::Call(name, parse_args(tokens, position))
        }
        Token::Ident(name) => Expr::Name(name),
        Token::Punct(c) => panic!("unexpected '{c}' in an expression"),
    }
}

fn evaluate_map(expr: &Expr, constants: &HashMap<String, Props>) -> Props {
    match expr {
        Expr::Name(name) => constants
            .get(name)
            .unwrap_or_else(|| panic!("unknown map constant {name}"))
            .clone(),
        Expr::Call(call, args) if call == "Map.of" => args
            .chunks(2)
            .map(|pair| match pair {
                [Expr::Str(key), Expr::Str(value)] => (key.clone(), value.clone()),
                _ => panic!("Map.of with a non-string entry"),
            })
            .collect(),
        _ => panic!("cannot evaluate a map expression"),
    }
}

fn evaluate_create(expr: &Expr, constants: &HashMap<String, Props>) -> (String, Props) {
    let Expr::Call(call, args) = expr else {
        panic!("expected create(...)")
    };
    assert_eq!(call, "create", "expected create(...)");
    let Some(Expr::Str(name)) = args.first() else {
        panic!("create without a name")
    };
    match args.get(1) {
        None => (name.clone(), Props::new()),
        Some(props) => (name.clone(), evaluate_map(props, constants)),
    }
}
