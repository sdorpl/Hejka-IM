//! Wiadomości protokołu wtyczek (JSON, `api: 1`) ↔ [`Input`] i [`Output`] klienta.
//! Opis protokołu dla autorów – `docs/WTYCZKI.md`, „Wtyczki protokołowe (WASM)”.
//! Program → wtyczka: `{"api":1,"type":"event","name":…,"data":…}`;
//! wtyczka → program: `{"api":1,"type":"action","name":…,"args":…}`.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use serde_json::{Value, json};

use crate::contacts::parse_uin;
use crate::{Connection, Input, Output, Server, Status};

/// Wersja protokołu wiadomości.
pub const API: u64 = 1;

fn str_arg<'a>(d: &'a Value, key: &str) -> Option<&'a str> {
    d.get(key).and_then(Value::as_str)
}

fn u32_arg(d: &Value, key: &str) -> Option<u32> {
    d.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
}

fn status_arg(d: &Value) -> Status {
    d.get("status")
        .cloned()
        .and_then(|s| serde_json::from_value(s).ok())
        .unwrap_or(Status::Available)
}

/// Wiadomość programu → wejście klienta. `None` – wiadomość nieznana albo z błędnymi polami
/// (pomijana; program sprawdza je przed wysłaniem, to druga linia obrony).
pub fn input(msg: &Value) -> Option<Input> {
    if msg.get("api").and_then(Value::as_u64) != Some(API)
        || msg.get("type").and_then(Value::as_str) != Some("event")
    {
        return None;
    }
    let name = msg.get("name")?.as_str()?;
    let empty = Value::Null;
    let d = msg.get("data").unwrap_or(&empty);
    Some(match name {
        "connect" => Input::Connect {
            uin: parse_uin(str_arg(d, "login")?)?,
            password: str_arg(d, "password")?.to_owned(),
            status: status_arg(d),
            description: str_arg(d, "description").unwrap_or("").to_owned(),
            server: d.get("server").and_then(|s| {
                Some(Server {
                    host: str_arg(s, "host")?.to_owned(),
                    port: u16::try_from(s.get("port")?.as_u64()?).ok()?,
                })
            }),
        },
        "set-status" => Input::SetStatus {
            status: status_arg(d),
            description: str_arg(d, "description").unwrap_or("").to_owned(),
        },
        "send-message" => Input::SendMessage {
            to: parse_uin(str_arg(d, "to")?)?,
            body: str_arg(d, "body")?.to_owned(),
        },
        "chat-state" => Input::Typing {
            to: parse_uin(str_arg(d, "to")?)?,
            composing: str_arg(d, "state") == Some("composing"),
        },
        "disconnect" => Input::Disconnect,
        "socket-open" => Input::SocketOpen(u32_arg(d, "socket")?),
        "socket-data" => {
            Input::SocketData(u32_arg(d, "socket")?, B64.decode(str_arg(d, "data")?).ok()?)
        }
        "socket-closed" => Input::SocketClosed(
            u32_arg(d, "socket")?,
            str_arg(d, "error").map(str::to_owned),
        ),
        "timer" => Input::Timer(u32_arg(d, "timer")?),
        _ => return None,
    })
}

fn action(name: &str, args: Value) -> Value {
    json!({ "api": API, "type": "action", "name": name, "args": args })
}

/// Wyjście klienta → akcja dla programu.
pub fn action_of(o: &Output) -> Value {
    match o {
        Output::Open {
            socket,
            host,
            port,
            tls,
        } => action(
            "socket-open",
            json!({ "socket": socket, "host": host, "port": port, "tls": tls }),
        ),
        Output::Send { socket, data } => action(
            "socket-send",
            json!({ "socket": socket, "data": B64.encode(data) }),
        ),
        Output::Close { socket } => action("socket-close", json!({ "socket": socket })),
        Output::SetTimer { timer, ms } => action("timer-set", json!({ "timer": timer, "ms": ms })),
        Output::ClearTimer { timer } => action("timer-clear", json!({ "timer": timer })),
        Output::Connection(c) => action(
            "connection",
            match c {
                Connection::Connecting => json!({ "state": "connecting" }),
                Connection::Online => json!({ "state": "online" }),
                Connection::Retrying { reason, retry_in_s } => {
                    json!({ "state": "retrying", "reason": reason, "retry_in": retry_in_s })
                }
                Connection::AuthFailed { reason } => {
                    json!({ "state": "auth-failed", "reason": reason })
                }
                Connection::Closed => json!({ "state": "closed" }),
            },
        ),
        Output::Roster(list) => action(
            "roster",
            json!({ "contacts": list.iter().map(|e| json!({
                "id": e.uin.to_string(), "name": e.name, "groups": e.groups
            })).collect::<Vec<_>>() }),
        ),
        Output::Presence {
            uin,
            status,
            description,
        } => action(
            "presence",
            json!({ "id": uin.to_string(), "status": status, "description": description }),
        ),
        Output::Message { from, body } => {
            action("message", json!({ "from": from.to_string(), "body": body }))
        }
        Output::Typing { from, composing } => action(
            "chat-state",
            json!({ "from": from.to_string(), "state": if *composing { "composing" } else { "paused" } }),
        ),
        Output::Error(text) => action("error", json!({ "text": text })),
        Output::Log(text) => action("log", json!({ "text": text })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(name: &str, data: Value) -> Value {
        json!({ "api": 1, "type": "event", "name": name, "data": data })
    }

    #[test]
    fn events_to_input() {
        assert_eq!(
            input(&ev(
                "connect",
                json!({ "login": "123", "password": "p", "status": "busy", "description": "d",
                        "server": { "host": "127.0.0.1", "port": 8074 } })
            )),
            Some(Input::Connect {
                uin: 123,
                password: "p".into(),
                status: Status::Busy,
                description: "d".into(),
                server: Some(Server {
                    host: "127.0.0.1".into(),
                    port: 8074
                }),
            })
        );
        assert_eq!(
            input(&ev("socket-data", json!({ "socket": 2, "data": "AQI=" }))),
            Some(Input::SocketData(2, vec![1, 2]))
        );
        assert_eq!(
            input(&ev(
                "chat-state",
                json!({ "to": "5", "state": "composing" })
            )),
            Some(Input::Typing {
                to: 5,
                composing: true
            })
        );
        // Złe dane – pomijane.
        assert_eq!(
            input(&ev("connect", json!({ "login": "abc", "password": "p" }))),
            None
        );
        assert_eq!(
            input(&ev("socket-data", json!({ "socket": 1, "data": "%%" }))),
            None
        );
        assert_eq!(
            input(&json!({ "api": 2, "type": "event", "name": "disconnect" })),
            None
        );
        assert_eq!(input(&ev("nieznane", Value::Null)), None);
    }

    #[test]
    fn outputs_to_actions() {
        let a = action_of(&Output::Send {
            socket: 1,
            data: vec![1, 2],
        });
        assert_eq!(a["name"], "socket-send");
        assert_eq!(a["args"]["data"], "AQI=");
        let p = action_of(&Output::Presence {
            uin: 7,
            status: Status::ExtendedAway,
            description: String::new(),
        });
        assert_eq!(p["args"]["status"], "extended_away");
        assert_eq!(p["args"]["id"], "7");
        let r = action_of(&Output::Connection(Connection::Retrying {
            reason: "x".into(),
            retry_in_s: 5,
        }));
        assert_eq!(r["args"]["retry_in"], 5);
    }
}
