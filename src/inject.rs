//! Launches an Electron application with the Chrome DevTools remote
//! debugging protocol enabled and injects JavaScript mods into its pages at
//! runtime. The approach follows itsKaynine/electron-injector:
//!
//! 1. Spawn the executable with `--remote-debugging-port=<port>`.
//! 2. Poll `http://127.0.0.1:<port>/json/list` for DevTools pages.
//! 3. Connect to each page's `webSocketDebuggerUrl`.
//! 4. Wait for each page's document to finish loading.
//! 5. Evaluate each mod script with `Runtime.evaluate`.

use crate::model::AppResult;
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    net::TcpStream,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};
use tungstenite::{connect, stream::MaybeTlsStream, Message, WebSocket};

/// Port the reference injector prefers; any free port is used when it is busy.
const PREFERRED_PORT: u16 = 8315;
const WAIT_DEBUGGING_PORT_TIMEOUT: Duration = Duration::from_secs(30);
const INJECT_LOOP_TIMEOUT: Duration = Duration::from_secs(30);
const INJECT_LOOP_SLEEP: Duration = Duration::from_millis(1000);
/// Upper bound on debugger messages consumed while waiting for one response.
const MAX_RESPONSE_MESSAGES: usize = 32;
/// How long to wait for a page's DOM to become usable before injecting its
/// mods, and how often to re-check while waiting.
const DOCUMENT_READY_TIMEOUT: Duration = Duration::from_secs(20);
const DOCUMENT_READY_POLL: Duration = Duration::from_millis(250);

type DebugSocket = WebSocket<MaybeTlsStream<TcpStream>>;

#[derive(Debug, Deserialize)]
struct DevtoolPage {
    id: String,
    #[serde(rename = "webSocketDebuggerUrl", default)]
    web_socket_url: String,
    #[serde(default)]
    title: String,
}

/// Launch `executable` with remote debugging enabled and inject every script
/// into every debugging page that shows up. Returns one status message per
/// successful injection.
pub fn run(executable: &Path, scripts: &[PathBuf]) -> AppResult<Vec<String>> {
    let port = pick_port();
    spawn_with_debugging_port(executable, port)?;

    let sources = read_scripts(scripts)?;
    let mut messages = Vec::new();
    let mut found_page_ids: Vec<String> = Vec::new();
    let mut next_message_id = 1u64;

    let start = Instant::now();
    loop {
        for page in list_pages(port)? {
            if found_page_ids.contains(&page.id) || page.web_socket_url.is_empty() {
                continue;
            }

            found_page_ids.push(page.id);
            crate::log(&format!("Found debug page \"{}\" ({})", page.title, page.web_socket_url));

            let Ok((mut socket, _response)) = connect(page.web_socket_url.as_str()) else {
                messages.push(format!(
                    "Could not connect to the debugger of \"{}\": the page was skipped.",
                    page.title
                ));
                continue;
            };

            if let Err(error) = wait_for_document_ready(&mut socket, next_message_id) {
                let message = format!("Mods for \"{}\" were not injected: {error}", page.title);
                crate::log(&message);
                messages.push(message);
                next_message_id += 1;
                continue;
            }
            next_message_id += 1;
            crate::log(&format!("Document ready in \"{}\".", page.title));

            for (name, source) in &sources {
                let message = match evaluate(&mut socket, source, next_message_id) {
                    Ok(()) => format!("Injected {name} into \"{}\"", page.title),
                    Err(error) => {
                        format!("Mod {name} failed in \"{}\": {error}", page.title)
                    }
                };
                crate::log(&message);
                messages.push(message);
                next_message_id += 1;
            }
        }

        let updated_pages = list_pages(port)?;
        let injectable_pages = updated_pages
            .iter()
            .filter(|page| !page.web_socket_url.is_empty())
            .count();
        if found_page_ids.len() >= injectable_pages {
            break;
        }
        if start.elapsed() >= INJECT_LOOP_TIMEOUT {
            return Err(
                "Timed out waiting for the application to expose all of its debug pages."
                    .to_owned(),
            );
        }
        thread::sleep(INJECT_LOOP_SLEEP);
    }

    if messages.is_empty() {
        messages.push("Application launched; no debug pages were available to inject into.".into());
    }
    Ok(messages)
}

fn pick_port() -> u16 {
    if portpicker::is_free_tcp(PREFERRED_PORT) {
        return PREFERRED_PORT;
    }
    portpicker::pick_unused_port().unwrap_or(PREFERRED_PORT)
}

fn spawn_with_debugging_port(executable: &Path, port: u16) -> AppResult<()> {
    Command::new(executable)
        .arg(format!("--remote-debugging-port={port}"))
        .spawn()
        .map_err(|error| format!("Could not launch {}: {error}", executable.display()))?;

    let start = Instant::now();
    loop {
        if list_pages(port).is_ok() {
            return Ok(());
        }
        if start.elapsed() >= WAIT_DEBUGGING_PORT_TIMEOUT {
            return Err(format!(
                "{} did not open a remote debugging port within {} seconds. \
                 The application may not accept --remote-debugging-port.",
                executable.display(),
                WAIT_DEBUGGING_PORT_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(Duration::from_millis(200));
    }
}

fn list_pages(port: u16) -> AppResult<Vec<DevtoolPage>> {
    let url = format!("http://127.0.0.1:{port}/json/list");
    let body = ureq::get(&url)
        .call()
        .map_err(|error| format!("Could not query {url}: {error}"))?
        .into_string()
        .map_err(|error| format!("Could not read the response from {url}: {error}"))?;
    serde_json::from_str(&body)
        .map_err(|error| format!("Unexpected response from {url}: {error}"))
}

fn read_scripts(scripts: &[PathBuf]) -> AppResult<Vec<(String, String)>> {
    let mut sources = Vec::new();
    for path in scripts {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        let source = fs::read_to_string(path)
            .map_err(|error| format!("Could not read mod {}: {error}", path.display()))?;
        sources.push((name, source));
    }
    Ok(sources)
}

/// Send a command to the debugger and return the response carrying `id`.
fn send_command(
    socket: &mut DebugSocket,
    payload: serde_json::Value,
    id: u64,
) -> AppResult<serde_json::Value> {
    socket
        .send(Message::Text(payload.to_string()))
        .map_err(|error| format!("Could not send the debugger command: {error}"))?;

    for _ in 0..MAX_RESPONSE_MESSAGES {
        let message = socket
            .read()
            .map_err(|error| format!("Could not read the debugger response: {error}"))?;
        let text = match message {
            Message::Text(text) => text,
            _ => continue,
        };
        let response: serde_json::Value = serde_json::from_str(&text)
            .map_err(|error| format!("Malformed response from the debugger: {error}"))?;
        if response.get("id").and_then(serde_json::Value::as_u64) == Some(id) {
            return Ok(response);
        }
    }
    Err("The debugger did not answer the request.".to_owned())
}

/// Wait until the page behind `socket` has finished parsing its document, so
/// injected mods do not run against a missing `document.body`. Pages appear
/// in the debugger list before their HTML is loaded; failures such as a
/// destroyed execution context during navigation are treated as "not ready"
/// and retried until the timeout.
fn wait_for_document_ready(socket: &mut DebugSocket, id: u64) -> AppResult<()> {
    let payload = json!({
        "id": id,
        "method": "Runtime.evaluate",
        "params": {
            "expression": "document.readyState !== 'loading' && document.body !== null",
            "returnByValue": true,
        },
    });

    let start = Instant::now();
    loop {
        let response = send_command(socket, payload.clone(), id)?;
        let ready = response.get("error").is_none()
            && response.pointer("/result/exceptionDetails").is_none()
            && response
                .pointer("/result/result/value")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
        if ready {
            return Ok(());
        }
        if start.elapsed() >= DOCUMENT_READY_TIMEOUT {
            return Err(format!(
                "The page did not finish loading its document within {} seconds.",
                DOCUMENT_READY_TIMEOUT.as_secs()
            ));
        }
        thread::sleep(DOCUMENT_READY_POLL);
    }
}

/// Evaluate `expression` in the page behind `socket`, following
/// https://chromedevtools.github.io/devtools-protocol/tot/Runtime/#method-evaluate
fn evaluate(socket: &mut DebugSocket, expression: &str, id: u64) -> AppResult<()> {
    let payload = json!({
        "id": id,
        "method": "Runtime.evaluate",
        "params": {
            "expression": expression,
            "objectGroup": "inject",
            "includeCommandLineAPI": true,
            "silent": true,
            "userGesture": true,
            "awaitPromise": true,
        },
    });
    let response = send_command(socket, payload, id)?;
    if let Some(error) = response.get("error") {
        return Err(format!("The debugger rejected the injection: {error}"));
    }
    if let Some(details) = response.pointer("/result/exceptionDetails") {
        return Err(describe_exception(details));
    }
    Ok(())
}

/// Turns a DevTools `exceptionDetails` payload into a readable error message,
/// following https://chromedevtools.github.io/devtools-protocol/tot/Runtime/#type-ExceptionDetails
fn describe_exception(details: &serde_json::Value) -> String {
    // `exception.description` is the full error text (usually including the
    // stack trace); fall back to the summary `text` when it is missing.
    let mut message = details
        .pointer("/exception/description")
        .and_then(serde_json::Value::as_str)
        .or_else(|| details.get("text").and_then(serde_json::Value::as_str))
        .unwrap_or("The script threw an exception.")
        .to_owned();

    // Append where the exception happened, e.g. "at file:///.../app.js:12:34".
    if let Some(url) = details.get("url").and_then(serde_json::Value::as_str) {
        message.push_str(&format!(" at {url}"));
        if let Some(line) = details.get("lineNumber").and_then(serde_json::Value::as_u64) {
            message.push_str(&format!(":{line}"));
            if let Some(column) = details.get("columnNumber").and_then(serde_json::Value::as_u64) {
                message.push_str(&format!(":{column}"));
            }
        }
    }

    message
}