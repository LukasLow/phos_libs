use crate::cli_project::Project;

#[test]
fn get_requires_copyable_values() {
    let p = Project::new("resource-list");
    p.write(
        "invalid.phos",
        r#"import "phos_libs":data_list as list
type FileHandle all:
    fd Int

def FileHandle.__before_free__(self!mut):
    print(self.fd)

type Session all:
    handle FileHandle

def main():
    items List[Session] := [Session(handle=FileHandle(1))]
    print(list:get(items, 0))
"#,
    );
    p.write(
        "valid.phos",
        r#"import "phos_libs":data_list as list
type Point all:
    coord_x Int

def main():
    items := [Point(10)]
    found := list:get(items, 0) || Point(0)
    print(found.coord_x)
"#,
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("check", &["invalid.phos", "-p", profile]);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{out:?}");
        for expected in ["Session.handle", "FileHandle", "__before_free__"] {
            assert!(error.contains(expected), "{error}");
        }
        let valid = p.invoke("run", &["valid.phos", "-p", profile]);
        assert!(valid.status.success(), "{valid:?}");
        assert_eq!(valid.stdout, b"10\n");
    }
}
