use super::cli_project::Project;
use std::fmt::Write;

fn check_profiles(tag: &str, source: &str, expected: &str) {
    let project = Project::new(tag);
    project.write("app.phos", source);
    for profile in ["dev", "prod"] {
        let output = project.invoke("run", &["app.phos", "-p", profile]);
        assert!(output.status.success(), "{profile}: {output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout),
            expected,
            "{profile}"
        );
        assert!(output.stderr.is_empty(), "{profile}: {output:?}");
    }
}

#[test]
fn handbook() {
    let docs = include_str!("examples-codec-base85.md");
    let source = docs
        .split_once("```phos\n")
        .unwrap()
        .1
        .split_once("```")
        .unwrap()
        .0;
    check_profiles(
        "base85-handbook",
        source,
        "HelloWorld\nLängenfehler\nz\n[0, 0, 0, 0]\nW&\nfalse\n",
    );
}

#[test]
fn public_alphabets_and_fixed_vectors() {
    // CPython a85encode/b85encode and ZeroMQ RFC 32's HelloWorld vector.
    let source = r#"import "phos_libs":codec_base85 as base85

def main():
    print(base85:ASCII85_ALPHABET)
    print(base85:BASE85_ALPHABET)
    print(base85:Z85_ALPHABET)
    ascii := base85:decode(" \t<~ A o D T s @ < ) ~>\n", base85:Variant.Ascii85) || []
    print(ascii)
    git := base85:decode("W^Zp|VR8", base85:Variant.Base85) || []
    print(git)
    zmq := base85:decode("HelloWorld", base85:Variant.ZeroMq85) || []
    print(zmq)
"#;
    check_profiles(
        "base85-vectors",
        source,
        &format!(
            "{ASCII}\n{BASE}\n{ZMQ}\n[102, 111, 111, 98, 97, 114]\n[102, 111, 111, 98, 97, 114]\n[134, 79, 210, 111, 181, 89, 247, 91]\n"
        ),
    );
}

const ASCII: &str =
    "!\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstu";
const BASE: &str =
    "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~";
const ZMQ: &str =
    "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#";

// Independent encoder: pack with from_be_bytes and extract digits from
// the right using a constant radix (including the dropped low digits).
fn reference(input: &[u8], alphabet: &str) -> String {
    let mut encoded = String::new();
    for block in input.chunks(4) {
        if alphabet == ASCII && block == [0; 4] {
            encoded.push('z');
            continue;
        }
        let mut bytes = [0; 4];
        bytes[..block.len()].copy_from_slice(block);
        let mut value = u32::from_be_bytes(bytes);
        let mut digits = [0; 5];
        for digit in digits.iter_mut().rev() {
            *digit = alphabet.as_bytes()[(value % 85) as usize];
            value /= 85;
        }
        encoded.push_str(std::str::from_utf8(&digits[..=block.len()]).unwrap());
    }
    encoded
}

struct Cases {
    source: String,
    expected: String,
}

impl Cases {
    // Independent positional oracle. Exercise every place in a run of
    // ordinary groups, including the first digit values too large for u32.
    fn positions(&mut self, alphabet: &str) {
        let mut text = String::new();
        let mut bytes = Vec::new();
        let zero = alphabet[..1].repeat(5);
        for place in 0..5 {
            let weight = 85_u64.pow(4 - place as u32);
            for (digit, symbol) in alphabet.chars().enumerate() {
                let mut group = zero.clone();
                group.replace_range(place..=place, &symbol.to_string());
                if let Ok(word) = u32::try_from(digit as u64 * weight) {
                    text.push_str(&group);
                    bytes.extend(word.to_be_bytes());
                } else {
                    self.decode(&format!("{zero}{group}"), Err("Overflow"));
                }
            }
            // After a complete group the next five bytes may include
            // an invalid byte or the start of a multibyte character.
            for invalid in ["\0", "\x7f", "ä"] {
                let mut group = zero.clone();
                group.replace_range(place..=place, invalid);
                self.decode(&format!("{zero}{group}"), Err("InvalidDigit"));
            }
        }
        self.decode(&text, Ok(&bytes));
    }

    fn decode(&mut self, text: &str, result: Result<&[u8], &str>) {
        // Escape only what Phos's string lexer recognizes. Other control
        // bytes, including NUL, VT and FF, must reach the scanner literally.
        let literal = text
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
            .replace('\t', "\\t");
        writeln!(self.source, "    inspect(\"{literal}\", variant)").unwrap();
        writeln!(self.expected, "{}", result.is_ok()).unwrap();
        match result {
            Ok(data) => writeln!(self.expected, "Ok({data:?})").unwrap(),
            Err(cause) => writeln!(self.expected, "Err({cause})").unwrap(),
        }
    }

    fn new(name: &str) -> Self {
        Self {
            source: format!(
                r#"import "phos_libs":codec_base85 as base85

def inspect(value Str, variant base85:Variant):
    print(base85:validate(value, variant))
    print(base85:decode(value, variant))

def main():
    variant := base85:Variant.{name}
"#
            ),
            expected: String::new(),
        }
    }

    fn corpus(name: &str, alphabet: &str) -> Self {
        let mut cases = Self::new(name);
        let permutation: Vec<u8> = (0..=255_u8)
            .map(|n| n.wrapping_mul(73).wrapping_add(19))
            .collect();
        for input in [&permutation[..], &[0; 12], &[255; 12]] {
            let lengths: &[usize] = if input.len() > 12 {
                &[
                    0, 1, 2, 3, 4, 5, 6, 7, 8, 29, 30, 31, 32, 253, 254, 255, 256,
                ]
            } else {
                &[1, 2, 3, 4, 5, 6, 7, 8, 12]
            };
            for &size in lengths {
                let data = &input[..size];
                writeln!(cases.source, "    print(base85:encode({data:?}, variant))").unwrap();
                if alphabet == ZMQ && !size.is_multiple_of(4) {
                    cases.expected.push_str("Err(InvalidLength)\n");
                } else {
                    let text = reference(data, alphabet);
                    writeln!(cases.expected, "Ok({text:?})").unwrap();
                    cases.decode(&text, Ok(data));
                }
            }
        }
        cases.positions(alphabet);
        // The unaligned view excludes the two sentinels. A partial read
        // must zero-pad, even when the backing list has more bytes.
        cases
            .source
            .push_str("    backing List[U8] := [99, 1, 2, 3, 4, 5, 6, 7, 88]\n");
        for end in 5..=8 {
            writeln!(
                cases.source,
                "    print(base85:encode(backing[1..{end}], variant))"
            )
            .unwrap();
            if alphabet == ZMQ && end != 5 {
                cases.expected.push_str("Err(InvalidLength)\n");
            } else {
                let expected = reference(&[1, 2, 3, 4, 5, 6, 7][..end - 1], alphabet);
                writeln!(cases.expected, "Ok({expected:?})").unwrap();
            }
        }
        // Every allowed last digit maps to its ordinal as the low byte.
        let zero = alphabet[..1].repeat(4);
        for symbol in '!'..='~' {
            let text = format!("{zero}{symbol}");
            if let Some(position) = alphabet.find(symbol) {
                cases.decode(&text, Ok(&[0, 0, 0, position as u8]));
            } else if alphabet == ASCII && symbol == 'z' {
                cases.decode(&text, Err("InvalidZero"));
            } else if alphabet == ASCII && symbol == '~' {
                cases.decode(&text, Err("InvalidFrame"));
            } else {
                cases.decode(&text, Err("InvalidDigit"));
            }
        }
        for space in [' ', '\t', '\n', '\r', '\x0b', '\x0c'] {
            let text = format!("{zero}{space}{}", &alphabet[..1]);
            if alphabet == ASCII {
                cases.decode(&text, Ok(&[0; 4]));
            } else {
                cases.decode(&text, Err("InvalidDigit"));
            }
        }
        cases.decode("ä", Err("InvalidDigit"));
        // The scanner counts characters and addresses bytes. A trailing
        // multibyte character must still be inspected after a valid group.
        cases.decode(&format!("{}🦀", &alphabet[..5]), Err("InvalidDigit"));
        cases.decode("\0", Err("InvalidDigit"));
        cases.decode("\u{a0}", Err("InvalidDigit"));
        cases.decode(&alphabet[..1], Err("InvalidLength"));
        cases
    }
}

#[test]
fn ascii85() {
    let mut cases = Cases::corpus("Ascii85", ASCII);
    for text in ["", " \t\n", "<~~>", " <~ \n ~>\r"] {
        cases.decode(text, Ok(&[]));
    }
    cases.decode("<~zz!!~>", Ok(&[0; 9]));
    cases.decode("<~z~>ä", Err("InvalidFrame"));
    cases.decode("<~zä~>", Err("InvalidDigit"));
    // The initial reservation is an estimate when zero groups expand.
    cases.decode(&"z".repeat(256), Ok(&[0; 1024]));
    cases.decode("z!!!!!z", Ok(&[0; 12]));
    cases.decode(
        "<~!!!!!z s8W-! !!~>",
        Ok(&[0, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 0]),
    );
    for place in 0..5 {
        let mut spaced = "!!!!!!!!!!".to_owned();
        spaced.insert(5 + place, ' ');
        cases.decode(&spaced, Ok(&[0; 8]));
        if place != 0 {
            spaced.replace_range(5 + place..=5 + place, "z");
            cases.decode(&spaced, Err("InvalidZero"));
        }
    }
    cases.decode("<~!!!!!~>!!!!!", Err("InvalidFrame"));
    cases.decode("!!!!!s8W-\"", Err("Overflow"));
    cases.decode("<~s8W-!~>", Ok(&[255; 4]));
    cases.decode("s7", Ok(&[255]));
    cases.decode("s8V", Ok(&[255; 2]));
    cases.decode("s8W,", Ok(&[255; 3]));
    for text in ["s8", "s8W", "s8W-", "s8W-\"", "uuuuu", "<~zuu~>"] {
        cases.decode(text, Err("Overflow"));
    }
    for text in ["<~", "~>", "<~z", "<~z~>!", "<~z~ >", "<~<~~>~>", "!!!!!~>"] {
        cases.decode(text, Err("InvalidFrame"));
    }
    cases.decode("<~!~>", Err("InvalidLength"));
    cases.decode("z!", Err("InvalidLength"));
    cases.decode("! z", Err("InvalidZero"));
    cases.decode("y", Err("InvalidDigit"));
    check_profiles("base85-ascii", &cases.source, &cases.expected);
}

#[test]
fn ascii85_resume_after_special_groups() {
    let mut cases = Cases::new("Ascii85");
    // Every wrap at 76 advances one place modulo five. Exercise each
    // split position, including a final tail after the last resumption.
    let data: Vec<u8> = (0..409).map(|i| (73 * i + 19) as u8).collect();
    let encoded = reference(&data, ASCII);
    for width in [5, 76] {
        let wrapped = encoded
            .as_bytes()
            .chunks(width)
            .map(|line| std::str::from_utf8(line).unwrap())
            .collect::<Vec<_>>()
            .join("\n");
        cases.decode(&wrapped, Ok(&data));
        cases.decode(&format!("<~{wrapped}~>"), Ok(&data));
    }
    for offset in [0, 4, 200, 404] {
        let mut mixed = data.clone();
        mixed[offset..offset + 4].fill(0);
        let encoded = reference(&mixed, ASCII);
        cases.decode(&encoded, Ok(&mixed));
        cases.decode(&encoded.replace('z', "\tz\r\n"), Ok(&mixed));
    }
    let mut mixed = [0; 20];
    mixed[16..].fill(255);
    cases.decode("<~z\n!! !!\t!zzs8W-!~>", Ok(&mixed));
    for prefix in ["z", "!!!!!\n", "!! \n!!!", "zz\t!! !!!z\r"] {
        for (suffix, error) in [
            ("s8W-\"z", "Overflow"),
            ("s8 W-\"y", "Overflow"),
            ("s8W-", "Overflow"),
            ("!!!!zy", "InvalidZero"),
            ("s8W-y", "InvalidDigit"),
            ("ä!!!!!", "InvalidDigit"),
            ("!!!!!~>", "InvalidFrame"),
            ("!!!!! !", "InvalidLength"),
        ] {
            cases.decode(&format!("{prefix}{suffix}"), Err(error));
        }
    }
    cases.decode("<~z\n!!!!!s8W-", Err("InvalidFrame"));
    cases.decode("<~z\n!!!!!s8W-~>", Err("Overflow"));
    cases.decode("<~z\n!!!!!s8W-~>x", Err("InvalidFrame"));
    check_profiles("base85-ascii-resume", &cases.source, &cases.expected);
}

#[test]
fn ascii85_whitespace_inside_groups() {
    let mut cases = Cases::new("Ascii85");
    // Include a short final group. The expected bytes come from the
    // original input, independently of the placement of whitespace.
    let data: Vec<u8> = (0..131).map(|i| (73 * i + 19) as u8).collect();
    let encoded = reference(&data, ASCII);
    for stride in [1, 2, 16] {
        let mut spaced = String::new();
        for (index, ch) in encoded.chars().enumerate() {
            spaced.push(ch);
            if index % 5 == 1 && (index / 5 + 1).is_multiple_of(stride) {
                spaced.push(' ');
            }
        }
        cases.decode(&spaced, Ok(&data));
        cases.decode(&format!("<~{spaced}~>"), Ok(&data));
    }
    // All subsets of the four gaps, with repeated mixed whitespace.
    for mask in 0..16 {
        let mut spaced = String::new();
        for (index, ch) in "s8W-!".chars().enumerate() {
            if index > 0 && mask & (1 << (index - 1)) != 0 {
                spaced.push_str(" \t\r\n\x0b\x0c");
            }
            spaced.push(ch);
        }
        cases.decode(&spaced, Ok(&[255; 4]));
        spaced.pop();
        cases.decode(&format!("{spaced}\"z"), Err("Overflow"));
        cases.decode(&format!("{spaced}z!"), Err("InvalidZero"));
        cases.decode(&format!("{spaced}ä!"), Err("InvalidDigit"));
    }
    cases.decode("<~z! \t! ! ! !zz!! !! ! !!~>", Ok(&[0; 21]));
    cases.decode("!! \tz !! !", Err("InvalidZero"));
    cases.decode("!! y  ~>", Err("InvalidDigit"));
    cases.decode("<~!! ! ~>z", Err("InvalidFrame"));
    cases.decode("<~s 8 W -~>", Err("Overflow"));
    cases.decode("<~s 8 W -", Err("InvalidFrame"));
    check_profiles("base85-ascii-whitespace", &cases.source, &cases.expected);
}

#[test]
fn base85() {
    let mut cases = Cases::corpus("Base85", BASE);
    cases.decode("zzzzz", Ok(&[192, 14, 10, 185]));
    cases.decode("<~z~>", Ok(&[230, 59, 210, 1]));
    cases.decode("|M", Ok(&[255]));
    cases.decode("|Nr", Ok(&[255; 2]));
    cases.decode("|NsB", Ok(&[255; 3]));
    for text in ["|N", "|Ns", "|NsC", "|NsC1", "~~~~~", "00000|N"] {
        cases.decode(text, Err("Overflow"));
    }
    cases.decode("000000", Err("InvalidLength"));
    check_profiles("base85-git", &cases.source, &cases.expected);
}

#[test]
fn z85() {
    let mut cases = Cases::corpus("ZeroMq85", ZMQ);
    cases.decode("zzzzz", Ok(&[110, 50, 6, 39]));
    cases.decode("<~z~>", Err("InvalidDigit"));
    for text in ["%nSc1", "#####", "00000#####"] {
        cases.decode(text, Err("Overflow"));
    }
    for text in [
        "00",
        "000",
        "0000",
        "000000",
        "0000000",
        "00000000",
        "000000000",
    ] {
        cases.decode(text, Err("InvalidLength"));
    }
    check_profiles("base85-zmq", &cases.source, &cases.expected);
}
