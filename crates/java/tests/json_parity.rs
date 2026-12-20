use calcite_java::json::{JsonElement, JsonError, parse_lenient, parse_strict, parse_strict_all};
use calcite_parity::{compare_lines, run_java};

const CASES: &[&str] = &[
    "",
    "   \n\t ",
    "{}",
    "[]",
    "null",
    "null x",
    "true",
    "false",
    "tru",
    "TRUE",
    "nul",
    "\"text\"",
    "{\"a\":1,\"b\":[1,2,3],\"c\":{\"d\":null}}",
    "{\"a\":1,\"a\":2,\"b\":3}",
    "{ \"pools\" : [ { \"rolls\" : 1.0 , \"entries\" : [ ] } ] }",
    "[1,-0,0.5,-1.25e10,1E+3,2e-7,9223372036854775807,9223372036854775808,-9223372036854775808,-9223372036854775809]",
    "[01]",
    "[-]",
    "[1.]",
    "[.5]",
    "[1e]",
    "[1e+]",
    "[--1]",
    "[1-2]",
    "[1/2]",
    "[1#2]",
    "[1x]",
    "[NaN]",
    "[Infinity]",
    "{\"a\"}",
    "{\"a\":}",
    "{\"a\" 1}",
    "{\"a\"=1}",
    "{\"a\":1,}",
    "{\"a\":1 \"b\":2}",
    "{\"a\":1;\"b\":2}",
    "{a:1}",
    "{'a':1}",
    "{,}",
    "[1,]",
    "[,1]",
    "[1;2]",
    "[1 2]",
    "['a']",
    "[}",
    "{]",
    "{",
    "[",
    "[1",
    "{\"a\"",
    "{\"a\":",
    "{\"a\":[1,{\"b\":",
    "\"unterminated",
    "\"tab\there\"",
    "\"new\nline\"",
    r#""esc\"aped\\ \/ \b\f\n\r\t""#,
    r#""Aé😀""#,
    r#""\u12""#,
    r#""\u12G4""#,
    r#""\x""#,
    r#""\'""#,
    "\"\\\nx\"",
    "\"\\",
    "\"caf\u{e9} \u{1F600}\"",
    "\u{feff}{\"bom\":true}",
    "// comment\n{}",
    "/* comment */ {}",
    "# hash\n{}",
    "{} // trailing",
    "{} {}",
    "{}\n\n  x",
    "/",
    "[/",
    "{\"html\":\"<a href='x'>&amp;=</a>\",\"control\":\"\\u0001\\u001f\\u2028\\u2029\"}",
    "\n\n  {\n  \"a\": [\n    1,\n    2,,\n  ]\n}",
    "[true false]",
    "[truex]",
    "[true,null,false]",
    "{\"deep\":[[[[[[[[[[1]]]]]]]]]]}",
    r#""plain then é and \n more""#,
    "\"plain then caf\u{e9}\"",
    "\"plain then \u{1} control\"",
    "{\"key with 'quote'\":\"it's\"}",
    "[\"ascii\",\"plain then the end",
    "[\"ascii\",\"plain \\",
];

fn nested(depth: usize) -> String {
    format!("{}{}", "[".repeat(depth), "]".repeat(depth))
}

const LENIENT_CASES: &[&str] = &[
    "hello",
    "not json",
    "{a:1,'b':'two',c=3,d=>4;e:[1,,2,;]}",
    ")]}'\n{\"prefixed\":1}",
    "[TRUE,False,NULL,nUlL]",
    "{\"a\":1} // comment",
    "{\"a\":1} {\"b\":2}",
    "/* open",
    "[1, 2 /* inside */, 3 # hash\n]",
    "'single \\' quote'",
    "\"raw\ttab\"",
    "\"escaped\\\nnewline\"",
    "[unquoted value, other]",
    "{\"a\":b\\c}",
    "{\"jsonrpc\":\"2.0\",\"id\":1.50,\"method\":\"minecraft:players\"}",
    "[,]",
    "{,}",
    "[NaN, -Infinity]",
    "1 2",
    "null 2",
    "'single with \" inside'",
    "'plain then\nnewline'",
];

fn describe(input: &str) -> String {
    outcome(parse_strict(input))
}

fn describe_lenient(input: &str) -> String {
    outcome(parse_lenient(input))
}

fn outcome(parsed: Result<JsonElement, JsonError>) -> String {
    match parsed {
        Ok(element) => format!("ok {element}"),
        Err(error) => format!("error | {} | {}", error.syntax_exception(), error.cause()),
    }
    .replace('\n', r"\n")
}

#[test]
fn strict_json_parses_like_gson() {
    let mut inputs: Vec<String> = CASES.iter().map(|case| (*case).to_owned()).collect();
    inputs.push(nested(255));
    inputs.push(nested(256));
    let ours: Vec<String> = inputs.iter().map(|input| describe(input)).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/JsonParity.java",
        &[],
        inputs.join("\0").as_bytes(),
    );
    compare_lines(&vanilla, &ours);
}

#[test]
fn lenient_json_parses_like_gson_parse_string() {
    let mut inputs: Vec<String> = CASES
        .iter()
        .chain(LENIENT_CASES)
        .map(|case| (*case).to_owned())
        .collect();
    inputs.push(nested(256));
    let ours: Vec<String> = inputs.iter().map(|input| describe_lenient(input)).collect();
    let vanilla = run_java(
        env!("CARGO_MANIFEST_DIR"),
        "tests/JsonParity.java",
        &["lenient"],
        inputs.join("\0").as_bytes(),
    );
    compare_lines(&vanilla, &ours);
}

#[test]
fn a_batch_parses_like_each_text_alone() {
    let inputs: Vec<String> = (0..40_000)
        .map(|index| CASES[index % CASES.len()].replace("ascii", &format!("ascii {index}")))
        .collect();
    let texts: Vec<&str> = inputs.iter().map(String::as_str).collect();
    let alone: Vec<String> = texts.iter().map(|text| describe(text)).collect();
    let batch: Vec<String> = parse_strict_all(&texts).into_iter().map(outcome).collect();
    assert_eq!(alone, batch);
}
