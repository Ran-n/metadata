/*
+ Authors: 	Ran# <ran.hash@proton.me>
+ Created: 	2026/11/29 17:35:17.437091
+ Revised: 	2026/11/29 20:09:52.741937
*/

//! A local HTTP server standing in for GitHub, GitLab and their downloads: canned replies per path, a declared
//! length that can differ from the body, pauses and hangs, and a count of the requests each path got.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// What the server answers on one path.
#[derive(Clone, Default)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// The `Content-Length` sent; the body's own length when `None`.
    pub declared: Option<u64>,
    /// Sent as `Location`, for a redirect.
    pub location: Option<String>,
    /// Never answers, until the server stops.
    pub hang: bool,
    /// Sends the headers, then nothing more until the server stops.
    pub stall: bool,
}

impl Reply {
    pub fn ok(body: impl Into<Vec<u8>>) -> Self {
        Self { status: 200, body: body.into(), ..Self::default() }
    }

    pub fn status(status: u16) -> Self {
        Self { status, ..Self::default() }
    }
}

#[derive(Default)]
struct State {
    routes: HashMap<String, Reply>,
    hits: HashMap<String, usize>,
    /// Every request's header lines, lowercased names.
    headers: Vec<Vec<(String, String)>>,
}

/// The running server; it stops when dropped.
pub struct Server {
    port: u16,
    state: Arc<Mutex<State>>,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
        let port = listener.local_addr().expect("its address").port();
        let state = Arc::new(Mutex::new(State::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (shared, stopping) = (Arc::clone(&state), Arc::clone(&stop));
        thread::spawn(move || accept(&listener, &shared, &stopping));
        Self { port, state, stop }
    }

    /// The address of `path` on this server.
    pub fn url(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    pub fn route(&self, path: &str, reply: Reply) {
        self.state.lock().expect("the state").routes.insert(path.to_owned(), reply);
    }

    /// How many requests `path` got.
    pub fn hits(&self, path: &str) -> usize {
        self.state.lock().expect("the state").hits.get(path).copied().unwrap_or_default()
    }

    /// The header names and values of every request so far.
    pub fn headers(&self) -> Vec<Vec<(String, String)>> {
        self.state.lock().expect("the state").headers.clone()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // wakes the accept loop so it sees the flag
        drop(TcpStream::connect(("127.0.0.1", self.port)));
    }
}

/// Serves each connection on its own thread until the server stops.
fn accept(listener: &TcpListener, state: &Arc<Mutex<State>>, stop: &Arc<AtomicBool>) {
    for stream in listener.incoming() {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        let (state, stop) = (Arc::clone(state), Arc::clone(stop));
        if let Ok(stream) = stream {
            thread::spawn(move || serve(stream, &state, &stop));
        }
    }
}

fn serve(stream: TcpStream, state: &Mutex<State>, stop: &AtomicBool) {
    let mut reader = BufReader::new(stream.try_clone().expect("a second handle"));
    let mut first = String::new();
    if reader.read_line(&mut first).is_err() {
        return;
    }
    let path = first.split_whitespace().nth(1).unwrap_or_default().to_owned();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 || line.trim().is_empty() {
            break;
        }
        if let Some((name, value)) = line.trim_end().split_once(':') {
            headers.push((name.trim().to_lowercase(), value.trim().to_owned()));
        }
    }
    let reply = {
        let mut state = state.lock().expect("the state");
        *state.hits.entry(path.clone()).or_default() += 1;
        state.headers.push(headers);
        state.routes.get(&path).cloned().unwrap_or_else(|| Reply::status(404))
    };
    if reply.hang {
        while !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(50));
        }
        return;
    }
    write_reply(&stream, &reply);
    if reply.stall {
        while !stop.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn write_reply(mut stream: &TcpStream, reply: &Reply) {
    let length = reply.declared.unwrap_or(reply.body.len() as u64);
    let mut head = format!("HTTP/1.1 {} X\r\nContent-Length: {length}\r\nConnection: close\r\n", reply.status);
    if let Some(location) = &reply.location {
        head.push_str(&format!("Location: {location}\r\n"));
    }
    head.push_str("\r\n");
    let body: &[u8] = if reply.stall { &[] } else { &reply.body };
    // a client that hung up early is what some tests want
    drop(stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body)));
    drop(stream.flush());
}
