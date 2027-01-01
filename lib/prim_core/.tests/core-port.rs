use crate::cli_project::Project;

#[test]
fn core_validates_bytes_and_preserves_float_bits() {
    let project = Project::new("core-helpers");
    project.write(
        "main.phos",
        r#"import "phos_libs":prim_core as core

def main():
    data List[U8] := [244, 143, 191, 191, 237, 160, 128]
    print(core:utf8_width(data, 0), core:utf8_width(data, 1), core:utf8_width(data, 4))
    print(core:text_slice("ä", 0, 2))
    print(core:text_slice("ä", 0, 1))
    print(core:reserved_bytes(-1))
    print(core:from_bits64(core:bits64(3.5)))
    print(core:argument_count(), core:argument_bytes(0))
"#,
    );
    let output = project.invoke("run", &["./main.phos", "--", "A"]);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "4 0 0\nOk(\"ä\")\nErr(\"Ungültiger UTF-8-Bereich\")\nErr(\"Ungültige Bytekapazität\")\n3.5\n1 [65]\n"
    );
}
