use crate::cli_project::Project;

#[test]
fn command_examples_check_cleanly() {
    let p = Project::new("http-commands");
    for (name, source) in [
        ("server.phos", include_str!("../cmd/server.phos")),
        ("client.phos", include_str!("../cmd/client.phos")),
    ] {
        p.write(name, source);
        let out = p.invoke("check", &[name]);
        assert!(out.status.success(), "{out:?}");
    }
}

#[test]
fn http_roundtrip_serves_real_tcp_requests() {
    let p = Project::new("http-roundtrip");
    p.write("main.phos",r#"import "phos_libs":web_http as http
import "phos_libs":sync_thread as thread

def handle(req http:Request) -> http:Response:
    if req.path == "/health":
        return http:ok("ok")
    if req.path == "/hello":
        return http:json("{\"msg\": \"Hallo aus Phos!\"}")
    else:
        return http:not_found("Nicht gefunden: " + req.path)

def run_server(address Str):
    result := http:serve_requests(address, 2, handle)
    print("Server:", result)

def!rs local_address() -> Str:
    return rs() -> Str { std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string() }

def main():
    ADDR := local_address()
    start:
        run_server(ADDR)
    first := ""
    tries := 0
    while first == "" and tries < 200:
        first = http:get_local(ADDR, "/hello") || ""
        tries += 1
        if first == "":
            thread:sleep_ms(10)
    second := http:get_local(ADDR, "/missing")
    print("R1:", first)
    print("R2:", second)
"#);
    for profile in ["dev", "prod"] {
        let exe = format!("roundtrip{}", std::env::consts::EXE_SUFFIX);
        let built = p.invoke("build", &["main.phos", "-p", profile, "-o", &exe]);
        assert!(built.status.success(), "{built:?}");
        let mut app = std::process::Command::new(p.0.join(exe))
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let start = std::time::Instant::now();
        while app.try_wait().unwrap().is_none() {
            if start.elapsed().as_secs() >= 10 {
                let _ = app.kill();
                let _ = app.wait();
                panic!("HTTP server timed out");
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let out = app.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        let stdout = String::from_utf8(out.stdout).unwrap();
        for expected in ["200 OK", "Hallo aus Phos!", "404 Not Found"] {
            assert!(stdout.contains(expected), "{stdout}");
        }
    }
}
