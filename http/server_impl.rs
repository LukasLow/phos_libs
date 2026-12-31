use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use super::types::{Request, Response};

fn handle_stream<F>(mut stream: TcpStream, handler: &F)
where
    F: Fn(&Request) -> Response,
{
    let mut reader = BufReader::new(&stream);
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let path = parts.next().unwrap_or("/").to_string();

    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) | Err(_) => break,
            Ok(_) if line == "\r\n" || line == "\n" => break,
            Ok(_) => {}
        }
    }

    let req = Request { method, path };
    let resp = handler(&req);
    let raw = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        resp.status,
        resp.status_text,
        resp.content_type,
        resp.body.len(),
        resp.body
    );
    let _ = stream.write_all(raw.as_bytes());
    let _ = stream.flush();
}

pub fn serve<F>(addr: &String, handler: F) -> Result<(), String>
where
    F: Fn(&Request) -> Response,
{
    let listener =
        TcpListener::bind(addr.as_str()).map_err(|e| format!("Port nicht bindbar ({addr}): {e}"))?;
    for incoming in listener.incoming() {
        if let Ok(stream) = incoming {
            handle_stream(stream, &handler);
        }
    }
    Ok(())
}

pub fn serve_requests<F>(addr: &String, max_requests: i64, handler: F) -> Result<(), String>
where
    F: Fn(&Request) -> Response,
{
    let listener =
        TcpListener::bind(addr.as_str()).map_err(|e| format!("Port nicht bindbar ({addr}): {e}"))?;
    let mut count: i64 = 0;
    for incoming in listener.incoming() {
        if let Ok(stream) = incoming {
            handle_stream(stream, &handler);
            count += 1;
            if count >= max_requests {
                break;
            }
        }
    }
    Ok(())
}

pub fn get_local(addr: &String, path: &String) -> Result<String, String> {
    let mut stream = TcpStream::connect(addr.as_str())
        .map_err(|e| format!("Verbindung fehlgeschlagen ({addr}): {e}"))?;
    let req = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| format!("Senden fehlgeschlagen: {e}"))?;
    let mut resp = String::new();
    stream
        .read_to_string(&mut resp)
        .map_err(|e| format!("Lesen fehlgeschlagen: {e}"))?;
    Ok(resp)
}
