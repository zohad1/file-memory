//! Answers what the window asks: its pages, and questions about the memory.

use crate::keeper::{Reply, State, Task};
use crate::system;
use include_dir::{Dir, include_dir};
use serde_json::{Value, json};
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use wry::RequestAsyncResponder;
use wry::http::{Method, Request, Response};

static PAGES: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../apps/web/dist-program");

/// The page can load nothing from the internet, and send nothing to it.
const RULES: &str = "default-src 'self'; img-src 'self' blob:; style-src 'self' 'unsafe-inline'; \
                     object-src 'none'; base-uri 'none'; form-action 'none'";

fn respond(status: u16, kind: &str, body: Vec<u8>) -> Response<Vec<u8>> {
    Response::builder()
        .status(status)
        .header("Content-Type", kind)
        .header("Content-Security-Policy", RULES)
        .header("X-Content-Type-Options", "nosniff")
        .header("Cache-Control", "no-store")
        .body(body)
        .unwrap_or_default()
}

fn of_reply(reply: Reply) -> Response<Vec<u8>> {
    match reply {
        Reply::Json(value) => respond(200, "application/json", value.to_string().into_bytes()),
        // Never as its own type, so that a page among the files is not run.
        Reply::Bytes(bytes) => respond(200, "application/octet-stream", bytes),
        Reply::Error(text) => {
            let body = json!({ "error": text }).to_string();
            respond(400, "application/json", body.into_bytes())
        }
    }
}

fn page(path: &str) -> Response<Vec<u8>> {
    let path = match path.trim_start_matches('/') {
        "" => "program.html",
        path => path,
    };
    let Some(file) = PAGES.get_file(path) else {
        return respond(404, "text/plain", b"There is no such page.".to_vec());
    };
    let kind = match Path::new(path).extension().and_then(|end| end.to_str()) {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("woff2") => "font/woff2",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        _ => "application/octet-stream",
    };
    respond(200, kind, file.contents().to_vec())
}

fn done(result: std::io::Result<()>) -> Reply {
    match result {
        Ok(()) => Reply::Json(Value::Null),
        Err(error) => Reply::Error(error.to_string()),
    }
}

#[derive(Clone)]
pub struct Pages {
    pub tasks: Sender<Task>,
    pub state: Arc<Mutex<State>>,
}

impl Pages {
    /// `dialog` is prepared by the window, so that it opens in front of it.
    pub fn answer(
        &self,
        request: &Request<Vec<u8>>,
        dialog: rfd::FileDialog,
        responder: RequestAsyncResponder,
    ) {
        let path = request.uri().path();
        let Some(name) = path.strip_prefix("/api/") else {
            responder.respond(page(path));
            return;
        };
        if request.method() != Method::POST {
            responder.respond(respond(405, "text/plain", Vec::new()));
            return;
        }
        let ask: Value = serde_json::from_slice(request.body()).unwrap_or_default();
        let text = |name: &str| ask[name].as_str().unwrap_or_default().to_owned();
        let reply = match name {
            "state" => {
                let state = self.state.lock().map(|state| json!(*state));
                Reply::Json(state.unwrap_or_default())
            }
            "about" => Reply::Json(json!({
                "version": env!("CARGO_PKG_VERSION"),
                "folders": system::own_folders(),
                "place": system::good_place(),
                "drives": system::drives(),
                "starts": system::starts_with_windows(),
            })),
            "start" => done(system::start_with_windows(ask["wanted"] == true)),
            "show" => done(system::show(&text("path"))),
            "pick" => {
                // The dialog waits for a person, so it may not hold up the window.
                let title = text("title");
                std::thread::spawn(move || {
                    let folder = dialog.set_title(title).pick_folder();
                    responder.respond(of_reply(Reply::Json(json!(folder))));
                });
                return;
            }
            _ => {
                let task = Task::Ask {
                    name: name.to_owned(),
                    ask,
                    reply: Box::new(move |reply| responder.respond(of_reply(reply))),
                };
                // If the keeper is gone, the program is ending, and the window with it.
                let _ = self.tasks.send(task);
                return;
            }
        };
        responder.respond(of_reply(reply));
    }
}
