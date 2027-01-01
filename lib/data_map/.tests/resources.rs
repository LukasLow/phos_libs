use crate::cli_project::Project;

#[test]
fn get_requires_copyable_values() {
    let p = Project::new("resource-map");
    p.write(
        "invalid.phos",
        r#"import "phos_libs":data_map as map
type FileHandle all:
    fd Int

def FileHandle.__before_free__(self!mut):
    print(self.fd)

type Session all:
    handle FileHandle

def main():
    items Map[Str, FileHandle] := {"key": FileHandle(2)}
    print(map:get(items, "key"))
"#,
    );
    p.write(
        "valid.phos",
        r#"import "phos_libs":data_map as map
type Point all:
    coord_x Int

def main():
    items Map[Str, Point] := {"key": Point(2)}
    found := map:get(items, "key") || Point(0)
    print(found.coord_x)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("check", &["invalid.phos", "-p", profile]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{out:?}");
        for expected in ["FileHandle", "FileHandle", "__before_free__"] {
            assert!(error.contains(expected), "{error}");
        }
        let valid = p.invoke("run", &["valid.phos", "-p", profile]);
        assert!(valid.status.success(), "{valid:?}");
        assert_eq!(valid.stdout, b"2\n");
    }
}
