//! A tiny local web page for the panel link: the demo UI's header shows live frequencies and flags,
//! and a few buttons press the named keys. Standard library only, bound to 127.0.0.1.
//!
//! Protection against other web pages poking the radio: requests must have a `Host` of
//! `127.0.0.1:<port>` or `localhost:<port>` (stops DNS rebinding), and POSTs must carry the
//! custom header `X-D700: 1` (a cross-site page cannot send it without a CORS preflight, which
//! this server never approves).

use crate::PanelHandle;
use d700_core::panel::{Key, PanelState};
use d700_core::panel::VolumeChannel;
use d700_core::Band;

/// The mock-up page with the live script appended. The mock-up itself is unchanged on disk.
pub const PAGE: &str = include_str!("../../../ui/design/app-demo.html");
const LIVE_JS: &str = include_str!("live.js");
/// The head-replacement page (all keys, menu browser and editor, APRS screens).
pub const HEAD_PAGE: &str = include_str!("head.html");

pub struct Response {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

fn opt<T: ToString>(v: Option<T>) -> String {
    v.map_or("null".into(), |x| x.to_string())
}

fn opt_str(v: &Option<String>) -> String {
    v.as_deref().map_or("null".into(), json_str)
}

fn fields_json(s: &PanelState) -> String {
    let f: Vec<String> = s
        .fields
        .iter()
        .map(|(k, v)| format!("{}:{}", json_str(&k.to_string()), json_str(v)))
        .collect();
    let l: Vec<String> = s
        .lines
        .iter()
        .map(|(k, rows)| {
            let r: Vec<String> = rows
                .iter()
                .map(|(rk, v)| format!("{}:{}", json_str(&rk.to_string()), json_str(v)))
                .collect();
            format!("{}:{{{}}}", json_str(&k.to_string()), r.join(","))
        })
        .collect();
    let v: Vec<String> = s.visual.iter().map(|(p, l)| format!("[{p},{l}]")).collect();
    format!(
        "\"fields\":{{{}}},\"lines\":{{{}}},\"visual\":[{}]",
        f.join(","),
        l.join(","),
        v.join(",")
    )
}

pub fn state_json(s: &PanelState) -> String {
    let extra = fields_json(s);
    let base = state_json_base(s);
    format!("{},{}}}", &base[..base.len() - 1], extra)
}

fn state_json_base(s: &PanelState) -> String {
    format!(
        "{{\"message\":{},\"freq_a_hz\":{},\"freq_b_hz\":{},\"text_a\":{},\"text_b\":{},\"squelch_open_a\":{},\"squelch_open_b\":{},\"scanning\":{},\"reverse_a\":{},\"tone_a\":{},\"power\":{},\"control_band\":{},\"tx_band\":{},\"transmitting_a\":{},\"transmitting_b\":{},\"menu\":{},\"menu_value\":{},\"memory_marker\":{},\"memory_channel\":{},\"beeps\":{},\"pings\":{}}}",
        opt_str(&s.power_on_message),
        opt(s.freq_a_hz),
        opt(s.freq_b_hz),
        opt_str(&s.text_a),
        opt_str(&s.text_b),
        opt(s.squelch_open_a),
        opt(s.squelch_open_b),
        opt(s.scanning),
        opt(s.reverse_a),
        opt(s.tone_a),
        s.power.map_or("null".into(), |p| format!("\"{p:?}\"")),
        s.control_band().map_or("null".into(), |b| format!("\"{b:?}\"")),
        s.tx_band().map_or("null".into(), |b| format!("\"{b:?}\"")),
        s.transmitting(Band::A),
        s.transmitting(Band::B),
        s.menu_address()
            .map_or("null".into(), |(g, i, sub, l)| json_str(&format!("{g}{i}{sub}{l}"))),
        s.menu_value().map_or("null".into(), |v| json_str(&v)),
        s.memory_channel().map_or("null".into(), |(m, _)| json_str(&m.to_string())),
        s.memory_channel().map_or("null".into(), |(_, n)| n.to_string()),
        s.beeps,
        s.pings
    )
}

fn host_ok(host: &str, port: u16) -> bool {
    host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
}

/// Route one request. `host` and `x_d700` are the header values (empty if absent).
pub fn route(
    h: &PanelHandle,
    method: &str,
    path: &str,
    host: &str,
    x_d700: &str,
    port: u16,
) -> Response {
    let text = |status, body: &str| Response {
        status,
        content_type: "text/plain; charset=utf-8",
        body: body.into(),
    };
    if !host_ok(host, port) {
        return text(403, "bad host");
    }
    match (method, path) {
        ("GET", "/") => {
            let page = PAGE.replace("</body>", &format!("<script>{LIVE_JS}</script></body>"));
            let page = if page.contains(LIVE_JS) {
                page
            } else {
                format!("{PAGE}<script>{LIVE_JS}</script>")
            };
            Response {
                status: 200,
                content_type: "text/html; charset=utf-8",
                body: page,
            }
        }
        ("GET", "/head") => Response {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: HEAD_PAGE.to_string(),
        },
        ("GET", "/state") => Response {
            status: 200,
            content_type: "application/json",
            body: state_json(&h.state()),
        },
        ("POST", p) if p.starts_with("/key/") => {
            if x_d700 != "1" {
                return text(403, "missing X-D700 header");
            }
            let key = match &p[5..] {
                "call" => Key::Call,
                "f" => {
                    // With a PM recall pending (tag 4 = 8), F means "PM off": it drops the active PM and
                    // the radio falls back to its plain settings. Make the caller say so explicitly.
                    if h.state().fields.get(&'4').map(String::as_str) == Some("8") {
                        return text(409, "F now would switch PM off; send /key/pm_off to confirm");
                    }
                    Key::Function
                }
                "pm_off" => Key::Function,
                "mhz" => Key::Mhz,
                "mute" => Key::Mute,
                "ok" => Key::Ok,
                "menu" => Key::Menu,
                "pm" => Key::Pm,
                "f_long" => Key::FunctionLong,
                "vfo" => Key::Vfo,
                "mr" => Key::Mr,
                "tone" => Key::Tone,
                "low" => Key::Low,
                "rev" => Key::Reverse,
                "scan_start" => Key::ScanStart,
                "scan_stop" => Key::ScanStop,
                "ctrl_a" => Key::ControlA,
                "ctrl_b" => Key::ControlB,
                "single_a" => Key::SingleBandA,
                "single_b" => Key::SingleBandB,
                "rev_long" => Key::ReverseLong,
                "esc" => Key::Escape,
                _ => return text(404, "unknown key"),
            };
            match h.press(key) {
                Ok(()) => text(200, "ok"),
                Err(e) => text(500, &e.to_string()),
            }
        }
        ("POST", p) if p.starts_with("/squelch/") || p.starts_with("/volume/") => {
            if x_d700 != "1" {
                return text(403, "missing X-D700 header");
            }
            // /squelch/<a|b>/<0..63>  and  /volume/<c1|c3>/<0..63> (the link caps squelch at 31 and volume at 24).
            let mut parts = p.trim_start_matches('/').split('/');
            let kind = parts.next().unwrap_or("");
            let which = parts.next().unwrap_or("");
            let level = match parts.next().and_then(|v| v.parse::<u8>().ok()) {
                Some(l) if l <= 0x3F && parts.next().is_none() => l,
                _ => return text(400, "level must be a whole number from 0 to 63"),
            };
            let r = match (kind, which) {
                ("squelch", "a") => h.set_squelch(Band::A, level),
                ("squelch", "b") => h.set_squelch(Band::B, level),
                ("volume", "c1") => h.set_volume(VolumeChannel::C1, level),
                ("volume", "c3") => h.set_volume(VolumeChannel::C3, level),
                _ => return text(404, "unknown control"),
            };
            match r {
                Ok(()) => text(200, "ok"),
                Err(e) => text(500, &e.to_string()),
            }
        }
        ("POST", p) if p.starts_with("/step/") => {
            if x_d700 != "1" {
                return text(403, "missing X-D700 header");
            }
            match p[6..].parse::<i8>() {
                Ok(n) if (-10..=10).contains(&n) => match h.change_step(n) {
                    Ok(()) => text(200, "ok"),
                    Err(e) => text(500, &e.to_string()),
                },
                _ => text(
                    400,
                    "step list entries must be a whole number from -10 to 10",
                ),
            }
        }
        ("POST", p) if p.starts_with("/tune/") => {
            if x_d700 != "1" {
                return text(403, "missing X-D700 header");
            }
            // Signed step count, -127..=127 (the knob frame carries one signed byte).
            match p[6..].parse::<i8>() {
                Ok(n) if n != i8::MIN => match h.tune(n) {
                    Ok(()) => text(200, "ok"),
                    Err(e) => text(500, &e.to_string()),
                },
                _ => text(400, "steps must be a whole number from -127 to 127"),
            }
        }
        _ => text(404, "not found"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SimBody;
    use crate::PanelLink;
    use std::time::Duration;

    fn handle() -> PanelHandle {
        PanelLink::new(SimBody::new()).spawn().unwrap()
    }

    #[test]
    fn state_json_has_live_values() {
        let h = handle();
        std::thread::sleep(Duration::from_millis(100));
        let r = route(&h, "GET", "/state", "127.0.0.1:8700", "", 8700);
        assert_eq!(r.status, 200);
        assert!(r.body.contains("\"freq_a_hz\":145500000"), "{}", r.body);
        assert!(r.body.contains("\"message\":\"HELLO !!\""));
        assert!(r.body.contains("\"scanning\":null"));
    }

    #[test]
    fn page_is_the_mockup_plus_the_live_script() {
        let h = handle();
        let r = route(&h, "GET", "/", "localhost:8700", "", 8700);
        assert!(r.body.contains("DEMO · NO RADIO"));
        assert!(r.body.contains("/state"));
    }

    #[test]
    fn wrong_host_and_missing_header_are_refused() {
        let h = handle();
        assert_eq!(
            route(&h, "GET", "/state", "evil.example:8700", "", 8700).status,
            403
        );
        assert_eq!(
            route(&h, "POST", "/key/call", "127.0.0.1:8700", "", 8700).status,
            403
        );
        assert_eq!(
            route(&h, "POST", "/key/0x8d", "127.0.0.1:8700", "1", 8700).status,
            404
        );
    }

    #[test]
    fn f_after_pm_needs_the_explicit_pm_off_key() {
        let h = handle();
        let post = |k: &str| route(&h, "POST", k, "127.0.0.1:8700", "1", 8700).status;
        assert_eq!(post("/key/f"), 200); // no PM pending: plain F
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(post("/key/pm"), 200);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(post("/key/f"), 409); // PM pending: refused
        assert_eq!(post("/key/pm_off"), 200); // explicit confirmation goes through
    }

    #[test]
    fn a_named_key_press_reaches_the_radio() {
        let h = handle();
        assert_eq!(
            route(&h, "POST", "/key/call", "127.0.0.1:8700", "1", 8700).status,
            200
        );
        std::thread::sleep(Duration::from_millis(300));
        let r = route(&h, "GET", "/state", "127.0.0.1:8700", "", 8700);
        assert!(r.body.contains("\"text_a\":\"CALL\""), "{}", r.body);
    }
}

/// Serve `route` on an already-bound listener until the process ends (one request at a time, loopback only).
pub fn serve(handle: &PanelHandle, listener: std::net::TcpListener, port: u16) {
    use std::io::{BufRead, BufReader, Write};
    for stream in listener.incoming().flatten() {
        let mut r = BufReader::new(&stream);
        let mut line = String::new();
        if r.read_line(&mut line).unwrap_or(0) == 0 {
            continue;
        }
        let mut it = line.split_whitespace();
        let (method, path) = (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string());
        let (mut host, mut x) = (String::new(), String::new());
        loop {
            let mut h = String::new();
            if r.read_line(&mut h).unwrap_or(0) == 0 || h.trim().is_empty() {
                break;
            }
            if let Some((k, v)) = h.split_once(':') {
                match k.trim().to_ascii_lowercase().as_str() {
                    "host" => host = v.trim().to_string(),
                    "x-d700" => x = v.trim().to_string(),
                    _ => {}
                }
            }
        }
        let resp = route(handle, &method, &path, &host, &x, port);
        let reason = if resp.status == 200 { "OK" } else { "Error" };
        let head = format!(
            "HTTP/1.1 {} {reason}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            resp.status, resp.content_type, resp.body.len()
        );
        let mut w = &stream;
        let _ = w.write_all(head.as_bytes()).and_then(|_| w.write_all(resp.body.as_bytes()));
    }
}
