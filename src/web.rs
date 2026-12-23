//! A small web remote: a page with the main controls and a JSON API.
//! Binds to 127.0.0.1 unless the user allows the network, and then every
//! request from another device must carry the access token. Commands must be
//! POSTed and cross-site requests are refused, so other web pages cannot drive it.

use crate::app::WM_REMOTE;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

static STATUS: Mutex<String> = Mutex::new(String::new());

pub fn set_status(json: String) {
    if let Ok(mut s) = STATUS.lock() {
        *s = json;
    }
}

/// Publishes the player state for /api/status (called once a second).
pub fn publish(a: &crate::app::App) {
    let st = &a.st;
    let state = if !st.loaded { "idle" } else if st.stopped { "stopped" } else if st.paused { "paused" } else { "playing" };
    let title = if st.title.is_empty() { crate::playlist::Entry::new(&st.path).display() } else { st.title.clone() };
    let pl: Vec<String> = a.pl.entries.iter().map(|e| e.display()).collect();
    let v = serde_json::json!({
        "state": state,
        "title": if st.loaded { title } else { String::new() },
        "position": st.pos,
        "duration": st.dur,
        "volume": st.volume,
        "volume_max": a.s.volume_max,
        "muted": st.mute,
        "speed": st.speed,
        "playlist": pl,
        "current": a.pl.current,
    });
    set_status(v.to_string());
}

/// Requests answered at the same time; more are dropped.
const MAX_CLIENTS: usize = 16;

pub struct WebServer {
    stop: Arc<AtomicBool>,
    thread: Mutex<Option<std::thread::JoinHandle<()>>>,
    pub port: u16,
}

impl WebServer {
    pub fn start(hwnd: HWND, port: u16, lan: bool, token: &str) -> Result<WebServer, String> {
        if lan && token.trim().len() < 8 {
            return Err("network access needs an access token of at least 8 characters".into());
        }
        let addr = if lan { format!("0.0.0.0:{port}") } else { format!("127.0.0.1:{port}") };
        let listener = TcpListener::bind(&addr).map_err(|e| format!("cannot listen on {addr}: {e}"))?;
        listener.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = stop.clone();
        let token = token.trim().to_string();
        let h = hwnd.0 as isize;
        let thread = std::thread::spawn(move || {
            let busy = Arc::new(AtomicUsize::new(0));
            while !stop2.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, peer)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
                        let local = peer.ip().is_loopback();
                        // One thread each: browsers open spare connections and send
                        // nothing on them, which must not hold up the real request.
                        if busy.fetch_add(1, Ordering::Relaxed) >= MAX_CLIENTS {
                            busy.fetch_sub(1, Ordering::Relaxed);
                            continue;
                        }
                        let (busy, token) = (busy.clone(), token.clone());
                        std::thread::spawn(move || {
                            let _ = handle(stream, h, port, local, &token, lan);
                            busy.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(40)),
                }
            }
        });
        Ok(WebServer { stop, thread: Mutex::new(Some(thread)), port })
    }

    /// Stops listening; the port is free again when this returns.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.lock().ok().and_then(|mut t| t.take()) {
            let _ = t.join();
        }
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        self.stop();
    }
}

struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                // Byte by byte: slicing the text could cut a letter in two.
                match ((b[i + 1] as char).to_digit(16), (b[i + 2] as char).to_digit(16)) {
                    (Some(h), Some(l)) => {
                        out.push((h * 16 + l) as u8);
                        i += 2;
                    }
                    _ => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

/// Most bytes read for one request (request line, headers and body).
const MAX_REQUEST: u64 = 16 * 1024;
/// A client gets this long to send its whole request.
const REQUEST_DEADLINE: Duration = Duration::from_secs(5);

/// A reader that fails once its deadline has passed, so a client dribbling a
/// byte every few seconds cannot hold the (single) server thread forever.
struct Deadline<R> {
    inner: R,
    until: std::time::Instant,
}

impl<R: Read> Read for Deadline<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if std::time::Instant::now() >= self.until {
            return Err(std::io::Error::new(std::io::ErrorKind::TimedOut, "request too slow"));
        }
        self.inner.read(buf)
    }
}

fn parse(stream: &mut TcpStream) -> Option<Request> {
    read_request(stream.try_clone().ok()?, std::time::Instant::now() + REQUEST_DEADLINE)
}

fn read_request<R: Read>(src: R, until: std::time::Instant) -> Option<Request> {
    // Bounded in size and time: an endless header line must not eat all memory.
    let mut r = BufReader::new(Deadline { inner: src, until }.take(MAX_REQUEST));
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let target = parts.next()?.to_string();
    let mut headers = Vec::new();
    let mut content_len = 0usize;
    loop {
        let mut h = String::new();
        if r.read_line(&mut h).ok()? == 0 {
            break;
        }
        if !h.ends_with('\n') {
            // Cut off by the size or time limit.
            return None;
        }
        let h = h.trim_end();
        if h.is_empty() {
            break;
        }
        if let Some((k, v)) = h.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            if k == "content-length" {
                content_len = v.trim().parse().unwrap_or(0);
            }
            headers.push((k, v.trim().to_string()));
        }
        if headers.len() > 64 {
            return None;
        }
    }
    let mut body = vec![0u8; content_len.min(4096)];
    let _ = r.read_exact(&mut body);
    let (path, q) = target.split_once('?').unwrap_or((&target, ""));
    let mut query: Vec<(String, String)> = q.split('&').filter(|s| !s.is_empty()).map(|kv| kv.split_once('=').map(|(k, v)| (url_decode(k), url_decode(v))).unwrap_or((url_decode(kv), String::new()))).collect();
    let body = String::from_utf8_lossy(&body).to_string();
    for kv in body.split('&').filter(|s| s.contains('=')) {
        if let Some((k, v)) = kv.split_once('=') {
            query.push((url_decode(k), url_decode(v)));
        }
    }
    Some(Request { method, path: path.to_string(), query, headers })
}

fn respond(stream: &mut TcpStream, status: &str, ctype: &str, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

/// Host header must be an address or "localhost" (blocks DNS-rebinding pages).
fn host_ok(req: &Request, port: u16) -> bool {
    let Some(host) = req.headers.iter().find(|(k, _)| k == "host").map(|(_, v)| v.as_str()) else { return false };
    let name = host.rsplit_once(':').filter(|(_, p)| p.parse::<u16>() == Ok(port)).map(|(h, _)| h).unwrap_or(host);
    let name = name.trim_start_matches('[').trim_end_matches(']');
    name.eq_ignore_ascii_case("localhost") || name.parse::<IpAddr>().is_ok()
}

/// A browser sending Origin must be on this very page (no cross-site commands).
fn origin_ok(req: &Request) -> bool {
    let host = req.headers.iter().find(|(k, _)| k == "host").map(|(_, v)| v.clone()).unwrap_or_default();
    match req.headers.iter().find(|(k, _)| k == "origin").map(|(_, v)| v.clone()) {
        None => true,
        Some(o) => o.trim_start_matches("http://").trim_start_matches("https://").eq_ignore_ascii_case(&host),
    }
}

fn token_ok(req: &Request, local: bool, token: &str, lan: bool) -> bool {
    if !lan || local {
        return true;
    }
    let given = req.query.iter().find(|(k, _)| k == "token").map(|(_, v)| v.clone()).or_else(|| req.headers.iter().find(|(k, _)| k == "x-token").map(|(_, v)| v.clone())).unwrap_or_default();
    // Constant-time comparison.
    given.len() == token.len() && given.bytes().zip(token.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

fn post(hwnd: isize, code: usize, arg: isize) {
    unsafe {
        let _ = PostMessageW(HWND(hwnd as *mut _), WM_REMOTE, WPARAM(code), LPARAM(arg));
    }
}

fn handle(mut stream: TcpStream, hwnd: isize, port: u16, local: bool, token: &str, lan: bool) -> std::io::Result<()> {
    let Some(req) = parse(&mut stream) else { return Ok(()) };
    if !host_ok(&req, port) {
        return respond(&mut stream, "421 Misdirected Request", "text/plain", b"bad host");
    }
    if !token_ok(&req, local, token, lan) {
        return respond(&mut stream, "403 Forbidden", "text/plain", b"PlayForge: add ?token=... to the address");
    }
    let q = |k: &str| req.query.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone());
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => respond(&mut stream, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()),
        ("GET", "/api/status") => {
            let s = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
            respond(&mut stream, "200 OK", "application/json; charset=utf-8", if s.is_empty() { b"{}" } else { s.as_bytes() })
        }
        ("GET", "/api/commands") => {
            let list: Vec<serde_json::Value> = crate::commands::COMMANDS.iter().map(|d| serde_json::json!({"name": d.name, "label": d.label.replace("&&", "&")})).collect();
            respond(&mut stream, "200 OK", "application/json", serde_json::to_string(&list).unwrap_or_default().as_bytes())
        }
        ("POST", p) if p.starts_with("/api/") => {
            if !origin_ok(&req) {
                return respond(&mut stream, "403 Forbidden", "text/plain", b"cross-site request refused");
            }
            match p {
                "/api/command" => {
                    let name = q("name").unwrap_or_default();
                    match crate::commands::COMMANDS.iter().position(|d| d.name == name) {
                        Some(i) => {
                            post(hwnd, i, 0);
                            respond(&mut stream, "200 OK", "application/json", b"{\"ok\":true}")
                        }
                        None => respond(&mut stream, "404 Not Found", "application/json", b"{\"ok\":false,\"error\":\"unknown command\"}"),
                    }
                }
                "/api/seek" => {
                    let ms = q("ms").and_then(|v| v.parse::<i64>().ok()).unwrap_or(0).max(0);
                    post(hwnd, 0xF000, ms as isize);
                    respond(&mut stream, "200 OK", "application/json", b"{\"ok\":true}")
                }
                "/api/volume" => {
                    let v = q("value").and_then(|v| v.parse::<f64>().ok()).unwrap_or(100.0);
                    post(hwnd, 0xF001, v.round() as isize);
                    respond(&mut stream, "200 OK", "application/json", b"{\"ok\":true}")
                }
                "/api/play" => {
                    let i = q("index").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
                    post(hwnd, 0xF002, i as isize);
                    respond(&mut stream, "200 OK", "application/json", b"{\"ok\":true}")
                }
                _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
            }
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}

const PAGE: &str = r##"<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>PlayForge remote</title>
<style>
body{font-family:Segoe UI,system-ui,sans-serif;background:#0f1a30;color:#e8ecf2;margin:0;padding:16px;max-width:560px;margin:auto}
h1{font-size:18px;margin:0 0 4px;color:#5cc8ff}#title{font-size:15px;min-height:20px;margin-bottom:10px;unicode-bidi:plaintext}
.row{display:flex;gap:8px;flex-wrap:wrap;margin:8px 0}button{flex:1;min-width:64px;padding:12px 8px;font-size:15px;border:0;border-radius:8px;background:#223f73;color:#fff;cursor:pointer}
button:active{background:#1f6fe0}input[type=range]{width:100%}#time{font-variant-numeric:tabular-nums;color:#9fb0c8}
ol{padding-left:22px}li{padding:4px 0;cursor:pointer;unicode-bidi:plaintext}li.cur{color:#f5a524;font-weight:600}
</style></head><body>
<h1>PlayForge</h1><div id="title">-</div>
<input id="seek" type="range" min="0" max="1000" value="0"><div id="time">00:00 / 00:00</div>
<div class="row"><button data-c="nav.previous">&#9198;</button><button data-c="nav.back_medium">-5s</button><button data-c="play.play_pause" id="pp">&#9199;</button><button data-c="play.stop">&#9209;</button><button data-c="nav.fwd_medium">+5s</button><button data-c="nav.next">&#9197;</button></div>
<div class="row"><button data-c="play.volume_down">Vol -</button><button data-c="play.mute">Mute</button><button data-c="play.volume_up">Vol +</button><button data-c="view.fullscreen">Full screen</button></div>
<div class="row"><button data-c="play.audio_next">Audio</button><button data-c="play.sub_next">Subtitles</button><button data-c="play.speed_down">Slower</button><button data-c="play.speed_up">Faster</button></div>
<input id="vol" type="range" min="0" max="200" value="100"><div>Volume <span id="v">-</span>%</div>
<h1 style="margin-top:14px">Playlist</h1><ol id="pl"></ol>
<script>
const tk=new URLSearchParams(location.search).get('token')||'';const T=tk?('&token='+encodeURIComponent(tk)):'';
function f(t){t=Math.max(0,t|0);const h=t/3600|0,m=(t/60|0)%60,s=t%60;return (h?h+':':'')+String(m).padStart(2,'0')+':'+String(s).padStart(2,'0')}
function api(p,q){return fetch('/api/'+p+'?'+(q||'')+T,{method:'POST'})}
document.querySelectorAll('button[data-c]').forEach(b=>b.onclick=()=>api('command','name='+b.dataset.c));
let dur=0,drag=false,vdrag=false;const sk=document.getElementById('seek');
sk.oninput=()=>{drag=true};sk.onchange=()=>{api('seek','ms='+Math.round(sk.value/1000*dur*1000));drag=false};
const vol=document.getElementById('vol');vol.oninput=()=>{vdrag=true};vol.onchange=()=>{api('volume','value='+vol.value);vdrag=false};
async function poll(){try{const r=await fetch('/api/status?'+T.slice(1));const s=await r.json();dur=s.duration||0;
document.getElementById('title').textContent=s.title||'(nothing playing)';
document.getElementById('time').textContent=f(s.position)+' / '+f(dur)+'  '+(s.state||'');
if(!drag&&dur>0)sk.value=s.position/dur*1000;vol.max=s.volume_max||200;if(!vdrag)vol.value=s.volume;document.getElementById('v').textContent=Math.round(s.volume);
const pl=document.getElementById('pl');pl.innerHTML='';(s.playlist||[]).forEach((n,i)=>{const li=document.createElement('li');li.textContent=n;if(i===s.current)li.className='cur';li.onclick=()=>api('play','index='+i);pl.appendChild(li)});
}catch(e){}setTimeout(poll,1000)}poll();
</script></body></html>"##;

#[cfg(test)]
mod tests {
    use super::*;

    fn req(headers: &[(&str, &str)], query: &[(&str, &str)]) -> Request {
        Request {
            method: "POST".into(),
            path: "/api/command".into(),
            query: query.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
            headers: headers.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        }
    }

    #[test]
    fn host_origin_and_token_checks() {
        assert!(host_ok(&req(&[("host", "127.0.0.1:13590")], &[]), 13590));
        assert!(host_ok(&req(&[("host", "localhost:13590")], &[]), 13590));
        assert!(host_ok(&req(&[("host", "192.168.1.5:13590")], &[]), 13590));
        assert!(!host_ok(&req(&[("host", "evil.example:13590")], &[]), 13590));
        assert!(!host_ok(&req(&[], &[]), 13590));
        assert!(origin_ok(&req(&[("host", "127.0.0.1:13590")], &[])));
        assert!(origin_ok(&req(&[("host", "127.0.0.1:13590"), ("origin", "http://127.0.0.1:13590")], &[])));
        assert!(!origin_ok(&req(&[("host", "127.0.0.1:13590"), ("origin", "https://evil.example")], &[])));
        let t = "abcdefghijkl";
        assert!(token_ok(&req(&[], &[]), true, t, true));
        assert!(!token_ok(&req(&[], &[]), false, t, true));
        assert!(!token_ok(&req(&[], &[("token", "abcdefghijkx")]), false, t, true));
        assert!(token_ok(&req(&[], &[("token", t)]), false, t, true));
        assert_eq!(url_decode("a%20b+c%D8%A8"), "a b cب");
        // Used to panic, which ended the server.
        assert_eq!(url_decode("%€ %aب %+1 %"), "%€ %aب % 1 %");
    }

    #[test]
    fn requests_are_bounded_in_size_and_time() {
        use std::time::Instant;
        let far = Instant::now() + Duration::from_secs(60);
        // An endless header line: cut off at MAX_REQUEST instead of growing forever.
        let endless = (&b"GET / HTTP/1.1\r\nX-Big: "[..]).chain(std::io::repeat(b'a'));
        let t0 = Instant::now();
        assert!(read_request(endless, far).is_none());
        assert!(t0.elapsed() < Duration::from_secs(5));
        // A client dribbling bytes is dropped at the deadline.
        struct Slow;
        impl Read for Slow {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                std::thread::sleep(Duration::from_millis(10));
                buf[0] = b'a';
                Ok(1)
            }
        }
        let t0 = Instant::now();
        assert!(read_request(Slow, Instant::now() + Duration::from_millis(200)).is_none());
        assert!(t0.elapsed() < Duration::from_secs(2));
        // A normal request still parses.
        let ok = read_request(&b"POST /api/command?name=play.stop HTTP/1.1\r\nHost: 127.0.0.1:1\r\nContent-Length: 0\r\n\r\n"[..], far).expect("parsed");
        assert_eq!((ok.method.as_str(), ok.path.as_str()), ("POST", "/api/command"));
        assert_eq!(ok.query, vec![("name".to_string(), "play.stop".to_string())]);
    }

    #[test]
    fn serves_page_and_refuses_bad_requests() {
        let port = 23590 + (std::process::id() % 1000) as u16;
        let srv = WebServer::start(HWND::default(), port, false, "").expect("start");
        let get = |raw: &str| -> String {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.write_all(raw.as_bytes()).unwrap();
            let mut out = String::new();
            let _ = s.read_to_string(&mut out);
            out
        };
        let page = get(&format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"));
        assert!(page.starts_with("HTTP/1.1 200") && page.contains("PlayForge remote"));
        let bad = get(&format!("GET / HTTP/1.1\r\nHost: evil.example:{port}\r\n\r\n"));
        assert!(bad.starts_with("HTTP/1.1 421"));
        let csrf = get(&format!("POST /api/command?name=play.stop HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nOrigin: https://evil.example\r\nContent-Length: 0\r\n\r\n"));
        assert!(csrf.starts_with("HTTP/1.1 403"));
        let unknown = get(&format!("POST /api/command?name=nope HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 0\r\n\r\n"));
        assert!(unknown.starts_with("HTTP/1.1 404"));
        // An endless header line is cut off (no unbounded memory) and the server
        // keeps answering afterwards.
        {
            let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
            let _ = s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Big: ").as_bytes());
            let chunk = vec![b'a'; 64 * 1024];
            let mut sent = 0usize;
            while sent < 8 * 1024 * 1024 {
                if s.write_all(&chunk).is_err() {
                    break;
                }
                sent += chunk.len();
            }
        }
        // A client that sends nothing is dropped after the deadline.
        let idle = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let t0 = std::time::Instant::now();
        let page = get(&format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n"));
        assert!(page.starts_with("HTTP/1.1 200"), "server still answers");
        assert!(t0.elapsed() < Duration::from_secs(2), "an idle client held the server for {:?}", t0.elapsed());
        drop(idle);
        srv.stop();
        // The port can be used again at once (changing a web setting restarts the server).
        WebServer::start(HWND::default(), port, false, "").expect("restart on the same port").stop();
        // LAN mode without a token is refused outright.
        assert!(WebServer::start(HWND::default(), port + 1, true, "").is_err());
    }
}
