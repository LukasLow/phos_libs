use super::cli_project::Project;
use std::fmt::Write;

fn both(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("main.phos", source);
    for profile in ["dev", "prod"] {
        let out = project.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert!(out.stderr.is_empty(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn yaml_handbook() {
    let source = include_str!("examples-format-yaml.md")
        .split("```phos\n")
        .nth(1)
        .unwrap()
        .split("```")
        .next()
        .unwrap();
    both(
        "yaml-handbook",
        source,
        "2\n{\"space\":[\"api\",42]}\n---\ntrue\nErr(YamlErr { reason: Duplicate, offset: 6, line: 2, column: 1 })\n",
    );
}

fn input(text: &str) -> String {
    let points: Vec<_> = text.chars().map(u32::from).collect();
    format!("text:encode({points:?})")
}

#[test]
fn yaml_documents_and_resolution() {
    // Hand-authored expected encodings, independent of both directions.
    let mut source = String::from(
        r#"import "phos_libs":format_yaml as yaml
import "phos_libs":text_string as text

def check(source Str, schema yaml:Schema):
    result := yaml:parse(source, schema)
    match result:
        Err(problem):
            print(problem)
        Ok(docs):
            output := yaml:encode(docs) || "failed"
            print(output)
            again := yaml:parse(output, schema)
            print(result == again)

def main():
"#,
    );
    let mut expected = String::new();
    for (raw, schema, canonical) in [
        (
            "- [ one, two, ]\n- [three ,four]\n",
            "Json",
            r#"[["one","two"],["three","four"]]"#,
        ),
        (
            "- - s1_i1\n  - s1_i2\n- s2\n",
            "Json",
            r#"[["s1_i1","s1_i2"],"s2"]"#,
        ),
        (
            "containers:\n- name: web\n- name: cache\ncount: 2",
            "Json",
            r#"{"containers":[{"name":"web"},{"name":"cache"}],"count":2}"#,
        ),
        (
            "literal: |\n  some\n  text\nfolded: >\n  some\n  text\n",
            "Json",
            r#"{"literal":"some\u000atext\u000a","folded":"some text\u000a"}"#,
        ),
        (
            "script: |2- # comment\r\n  echo '#test'\r\n    next\r\n\r\nlabel: >+\n  one\n  two\n\n  three\n\n",
            "Json",
            r#"{"script":"echo '#test'\u000a  next","label":"one two\u000athree\u000a\u000a"}"#,
        ),
        (
            "--- |\n  true\n---\n- >-\n  abc\n    more\n  def",
            "Json",
            "\"true\\u000a\"\n---\n[\"abc\\u000a  more\\u000adef\"]",
        ),
        // 9C9N and Y79Y counterparts. The surrounding block controls flow indentation.
        (
            "---\nflow: [a,\n b,\n c]\n",
            "Json",
            r#"{"flow":["a","b","c"]}"#,
        ),
        (
            "root:\r\n  flow: [{a:\r\n# note\r\n   [1,\r\n   \t2]\r\n   }\r\n   ]",
            "Json",
            r#"{"root":{"flow":[{"a":[1,2]}]}}"#,
        ),
        ("- [\n\t\n foo\n ]\n", "Json", r#"[["foo"]]"#),
        ("-\t-1\n-\t[2,\t3]", "Json", "[-1,[2,3]]"),
        (
            "foo: |\n \t\nbar:\t1",
            "Json",
            r#"{"foo":"\u0009\u000a","bar":1}"#,
        ),
        ("---\n[ a, b, c, #valid\n]\n", "Json", r#"["a","b","c"]"#),
        (
            "[ # list\n{ # map\n\"a\": # value\n1,\t# comma\nb: x#y} # child\n]",
            "Json",
            r#"[{"a":1,"b":"x#y"}]"#,
        ),
        // 4MUZ and K3WX keep the scalar on one line.
        ("{\"foo\"\n: \"bar\"}", "Json", r#"{"foo":"bar"}"#),
        ("{\"foo\"\n: bar}", "Json", r#"{"foo":"bar"}"#),
        ("{foo\n: bar}", "Json", r#"{"foo":"bar"}"#),
        (
            "---\n{ \"foo\" # comment\n  :bar }",
            "Json",
            r#"{"foo":"bar"}"#,
        ),
        ("\"\\\t\\t\"", "Json", r#""\u0009\u0009""#),
        (
            "---\nscalar1\n...\nkey: value\n",
            "Json",
            "\"scalar1\"\n---\n{\"key\":\"value\"}",
        ),
        (
            "---\nscalar1\n...\nkey: value\n",
            "Text",
            "\"scalar1\"\n---\n{\"key\":\"value\"}",
        ),
        (
            "1\n... # end\n# comment\n2\n---\n3",
            "Json",
            "1\n---\n2\n---\n3",
        ),
        ("1\n...\n...\n2", "Json", "1\n---\n2"),
        ("{a:#part: 1}", "Json", r#"{"a:#part":1}"#),
        ("# empty\r\n  \n", "Json", ""),
        (
            "---\n...\n---\n--- false\n...\n",
            "Json",
            "null\n---\nnull\n---\nfalse",
        ),
        (
            "spaces:\r\n  - name: dev\r\n    containers:\r\n      - image: host:321/a#b\r\n        ports: [80, 443] # TLS\r\n  - name: 'O''Brien'\r\n",
            "Json",
            r#"{"spaces":[{"name":"dev","containers":[{"image":"host:321/a#b","ports":[80,443]}]},{"name":"O'Brien"}]}"#,
        ),
        (
            "[null, true, false, -0, 0.125, 1e+9, 01, NaN, +1, 1., ~, 000, trueish, yes, 'true', 18446744073709551616]",
            "Json",
            r#"[null,true,false,-0,0.125,1e+9,"01","NaN","+1","1.","~","000","trueish","yes","true",18446744073709551616]"#,
        ),
        (
            "null: [null, true, false, -1.2e-6]\nempty:\n",
            "Text",
            r#"{"null":["null","true","false","-1.2e-6"],"empty":""}"#,
        ),
        (
            "---\n'clé: #': \"a\\n\\t\\\\\\\"\\x41\\u03bb\\U0001F600\"\nblank:\n---\n- - xyz\n  - 中\n- []",
            "Json",
            r#"{"clé: #":"a\u000a\u0009\\\"Aλ😀","blank":null}
---
[["xyz","中"],[]]"#,
        ),
        (
            "{a: [1,\n  2,], b: {}, '': [], c: ' # ', d: 'x:y',}",
            "Json",
            r#"{"a":[1,2],"b":{},"":[],"c":" # ","d":"x:y"}"#,
        ),
        ("a: 1\n---\na: 2", "Json", "{\"a\":1}\n---\n{\"a\":2}"),
        ("-\n- true\n-\n  - false", "Json", "[null,true,[false]]"),
        (
            "- \"\\0\\a\\b\\v\\f\\r\\e\\N\\_\\L\\P\"",
            "Json",
            r#"["\u0000\u0007\u0008\u000b\u000c\u000d\u001b\u0085 \u2028\u2029"]"#,
        ),
    ] {
        writeln!(source, "    check({}, yaml:Schema.{schema})", input(raw)).unwrap();
        writeln!(expected, "{canonical}\ntrue").unwrap();
    }
    both("yaml-documents", &source, &expected);
}

#[test]
fn yaml_flow_value_separation() {
    let mut source = String::from(
        r#"import "phos_libs":format_yaml as yaml
import "phos_libs":text_string as text

def check(source Str, schema yaml:Schema):
    result := yaml:parse(source, schema)
    match result:
        Err(problem):
            print(problem)
        Ok(docs):
            output := yaml:encode(docs) || "failed"
            print(output)

def main():
"#,
    );
    let mut expected = String::new();
    let error = "YamlErr { reason: Syntax, offset: 3, line: 1, column: 4 }";
    for (schema, list, map) in [
        ("Json", r#"{"a":[1]}"#, r#"{"a":{"b":1}}"#),
        ("Text", r#"{"a":["1"]}"#, r#"{"a":{"b":"1"}}"#),
    ] {
        for (raw, want) in [
            ("{a:[1]}", error),
            ("{a:{b: 1}}", error),
            ("{a: [1]}", list),
            (r#"{"a":[1]}"#, list),
            ("{'a':{b: 1}}", map),
            ("{a:\n [1]}", list),
            ("{a:\t[1]}", list),
            ("{a: # note\n [1]}\n...\n", list),
        ] {
            writeln!(source, "    check({}, yaml:Schema.{schema})", input(raw)).unwrap();
            writeln!(expected, "{want}").unwrap();
        }
    }
    both("yaml-flow-separation", &source, &expected);
}

#[test]
fn yaml_bare_document_after_explicit_end() {
    // 7Z25 with literals to make the two schemas distinguishable.
    both(
        "yaml-bare-document",
        r#"import "phos_libs":format_yaml as yaml

def check(schema yaml:Schema, kind yaml:Kind):
    first := yaml:Node("", kind!copy, "1", [])
    second := yaml:Node("", kind!copy, "2", [])
    expected := [first!take, second!take]
    docs := yaml:parse("---\n1\n...\n2", schema) || []
    print(docs == expected)
    output := yaml:encode(docs) || "failed"
    print(output)
    again := yaml:parse(output, schema) || []
    print(again == expected)

def main():
    check(yaml:Schema.Json, yaml:Kind.Number)
    check(yaml:Schema.Text, yaml:Kind.String)
"#,
        "true\n1\n---\n2\ntrue\ntrue\n\"1\"\n---\n\"2\"\ntrue\n",
    );
}

#[test]
fn yaml_rejections_with_independent_coordinates() {
    let mut source = String::from(
        "import \"phos_libs\":format_yaml as yaml\nimport \"phos_libs\":text_string as text\n\ndef main():\n",
    );
    let mut expected = String::new();
    for (marked, reason) in [
        ("ä: 😀\r\n§'ä': 2", "Duplicate"),
        ("{a: 0, §\"\\u0061\": 1}", "Duplicate"),
        ("a:\n  - one\n §- two", "Indentation"),
        ("list:\n§\t- item", "Indentation"),
        ("[1, §, 2]", "Syntax"),
        ("{a: [1, 2§}", "Syntax"),
        ("foo: 'open§", "Syntax"),
        ("a: \"λ😀\\§q\"", "Escape"),
        ("a: \"§\\uD800\"", "Escape"),
        ("a: \"§\\Uffffffff\"", "Escape"),
        ("a: \"\\u00§X0\"", "Escape"),
        ("good\n---\ninvalid: §*name", "Unsupported"),
        ("name: §&name foo", "Unsupported"),
        ("§!thing 3", "Unsupported"),
        ("§\u{feff}first: 1", "Unsupported"),
        ("§%YAML 1.2", "Unsupported"),
        ("key: |§0\n  value", "Syntax"),
        ("key: |-§+\n  value", "Syntax"),
        ("key: |\n   a\n§  b", "Indentation"),
        ("key:\n   - ok\n   - also ok\n  §- wrong", "Indentation"),
        ("key:\n - item1\n - item2\ninvalid§", "Syntax"),
        ("{a:\n§---\n2}", "Syntax"),
        ("---\n1\n§2", "Syntax"),
        ("[]\n# comment\n§{}", "Syntax"),
        ("---\n1\n... §2", "Syntax"),
        ("---\nflow: [a,\n§b,\nc]\n", "Indentation"),
        ("root:\n  flow: [{a:\n  §1}]", "Indentation"),
        ("- [1,\n§]", "Indentation"),
        ("- [\n§\tfoo,\n foo\n ]", "Indentation"),
        ("root:\n  flow: [1,\n  §\t2]", "Indentation"),
        ("-§\t-\n", "Indentation"),
        ("- §\t-\n", "Indentation"),
        ("-§\tkey: val", "Indentation"),
        ("foo: |\n§\t\nbar: 1", "Indentation"),
        ("---\n[ a, b, c,§#invalid\n]\n", "Syntax"),
        ("[1,§#invalid\n]", "Syntax"),
        ("[§#bad\n1]", "Syntax"),
        ("{§#bad\na: 1}", "Syntax"),
        ("{a: 1,§#bad\nb: 2}", "Syntax"),
        ("{\"a\":§#bad\n1}", "Syntax"),
        ("{a:#bad\n§1}", "Syntax"),
        ("{a: 1,\n§---\n}", "Syntax"),
        ("flow: {a\n§: 1}", "Indentation"),
        ("{\"a\"§#bad\n: 1}", "Syntax"),
        ("[{}§#bad\n]", "Syntax"),
        ("{a: 1, §a\n: 2}", "Duplicate"),
        ("a: 1§: 2", "Syntax"),
        ("[1] §extra", "Syntax"),
        ("a: b§\rnext: 1", "Syntax"),
        ("foo: hi §\0", "Syntax"),
        ("foo: \"bar\"§#oops", "Syntax"),
        ("[1,\n§---\n2]", "Syntax"),
        ("{a: §}", "Syntax"),
        ("- name: foo\n  bad§", "Syntax"),
    ] {
        let (prefix, rest) = marked.split_once('§').unwrap();
        let offset = prefix.len();
        let line = prefix.matches('\n').count() + 1;
        let column = prefix.rsplit('\n').next().unwrap().chars().count() + 1;
        writeln!(
            source,
            "    print(yaml:parse({}, yaml:Schema.Json))",
            input(&format!("{prefix}{rest}"))
        )
        .unwrap();
        writeln!(
            expected,
            "Err(YamlErr {{ reason: {reason}, offset: {offset}, line: {line}, column: {column} }})"
        )
        .unwrap();
    }
    both("yaml-rejected", &source, &expected);
}

#[test]
fn yaml_inclusive_limits_in_both_directions() {
    both(
        "yaml-limits",
        r#"import "phos_libs":format_yaml as yaml
import "phos_libs":text_string as text

def repeated(pattern Str, count Int) -> Str:
    return text:repeat(pattern, count) || ""

def check(source Str):
    result := yaml:parse(source, yaml:Schema.Json)
    match result:
        Err(problem):
            print(problem.reason, problem.offset)
        Ok(docs):
            output := yaml:encode(docs)
            match output:
                Err(problem):
                    print(problem.reason)
                Ok(value):
                    print(len(docs), text:byte_len(value))

def main():
    check(text:join([repeated("é", 1022), ": 0"], ""))
    check(text:join([repeated("é", 1023), ": 0"], ""))
    check(text:join([repeated("é", 1025), ": 0"], ""))
    check(text:join(["{", repeated("a", 1025), "\n: 1}"], ""))
    check(repeated(" ", 1048576))
    check(repeated(" ", 1048577))
    check(repeated("é", 131072))
    check(repeated("é", 131073))
    check(text:join(["|-\n  ", repeated("a", 262145)], ""))
    check(repeated("---\n", 1024))
    check(repeated("---\n", 1025))
    check(text:join([repeated("[", 47), "0", repeated("]", 47)], ""))
    check(text:join([repeated("[", 48), "0", repeated("]", 48)], ""))
    check(text:join(["[", repeated("1,", 65534), "0]"], ""))
    check(text:join(["[", repeated("1,", 65535), "0]"], ""))
    check(text:join(["\"", repeated("\\n", 174762), "ab\""], ""))
    check(text:join(["\"", repeated("\\n", 174763), "\""], ""))
"#,
        "1 2050\nKey\nKey 0\nKey 1\n0 0\nBytes 0\n1 262146\nScalar 262144\nScalar 262149\n1024 9211\nDocuments 4096\n1 95\nDepth 48\n1 131071\nNodes 131071\n1 1048576\nBytes\n",
    );
}

#[test]
fn yaml_manual_nodes_and_ownership() {
    both(
        "yaml-nodes",
        r#"import "phos_libs":format_yaml as yaml
import "phos_libs":text_string as text

def check(node yaml:Node!take):
    result := yaml:encode([node!take])
    match result:
        Err(problem):
            print(problem.reason)
        Ok(value):
            print(value)

def main():
    quoted := yaml:Node("", yaml:Kind.String, "true", [])
    flag := yaml:Node("", yaml:Kind.Boolean, "true", [])
    amount := yaml:Node("", yaml:Kind.Number, "-2.50e3", [])
    values := yaml:Node("items", yaml:Kind.Sequence, "", [quoted!take, flag!take, amount!take])
    root := yaml:Node("", yaml:Kind.Mapping, "", [values!take])
    actual := yaml:parse("items: ['true', true, -2.50e3]", yaml:Schema.Json) || []
    expected := [root!take]
    print(actual == expected)
    encoded := yaml:encode(expected) || "failed"
    print(encoded)
    left := yaml:Node("name", yaml:Kind.String, "true", [])
    right := yaml:Node("name", yaml:Kind.Boolean, "true", [])
    check(yaml:Node("", yaml:Kind.Mapping, "", [left!take, right!take]))
    check(yaml:Node("key", yaml:Kind.String, "", []))
    check(yaml:Node("", yaml:Kind.Number, "1, 2", []))
    check(yaml:Node("", yaml:Kind.Number, "-01", []))
    check(yaml:Node("", yaml:Kind.Boolean, "False", []))
    check(yaml:Node("", yaml:Kind.Null, "~", []))
    check(yaml:Node("", yaml:Kind.Sequence, "lost", []))
    keyed := yaml:Node("key", yaml:Kind.Number, "42", [])
    check(yaml:Node("", yaml:Kind.Sequence, "", [keyed!take]))
    nested := yaml:Node("", yaml:Kind.Number, "42", [])
    check(yaml:Node("", yaml:Kind.String, "", [nested!take]))
    huge := text:repeat("a", 262145) || ""
    check(yaml:Node("", yaml:Kind.String, huge!take, []))
    deep := yaml:Node("", yaml:Kind.String, "abc", [])
    for _index in 0..48:
        deep = yaml:Node("", yaml:Kind.Sequence, "", [deep!take])
    check(deep!take)
    roots List[yaml:Node] := []
    for _index in 0..1025:
        roots.append(yaml:Node("", yaml:Kind.Null, "null", []))
    result := yaml:encode(roots)
    match result:
        Err(problem):
            print(problem.reason)
        Ok(_value):
            print("unexpected success")
    many List[yaml:Node] := []
    for _index in 0..65536:
        many.append(yaml:Node("", yaml:Kind.Null, "null", []))
    check(yaml:Node("", yaml:Kind.Sequence, "", many!take))
    source := "a: [true, 2]"
    docs := yaml:parse(source, yaml:Schema.Json) || []
    source = "changed"
    output := yaml:encode(docs) || ""
    print(output)
    print(yaml:encode(docs))
    print(source)
"#,
        "true\n{\"items\":[\"true\",true,-2.50e3]}\nDuplicate\nInvalidNode\nInvalidNode\nInvalidNode\nInvalidNode\nInvalidNode\nInvalidNode\nInvalidNode\nInvalidNode\nScalar\nDepth\nDocuments\nNodes\n{\"a\":[true,2]}\nOk(\"{\\\"a\\\":[true,2]}\")\nchanged\n",
    );
}

#[test]
fn yaml_catalogue_and_docs() {
    let project = Project::new("yaml-catalogue");
    for (command, args, needle) in [
        ("mod list", &[][..], "phos_libs = "),
        (
            "api docs",
            &["\"phos_libs\":format_yaml"][..],
            "def parse(source Str, schema Schema)",
        ),
    ] {
        let out = project.invoke(command, args);
        assert!(out.status.success(), "{out:?}");
        assert!(
            String::from_utf8_lossy(&out.stdout).contains(needle),
            "{out:?}"
        );
    }
}
