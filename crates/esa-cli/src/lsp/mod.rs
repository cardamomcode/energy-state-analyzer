//! # Language server
//!
//! The analyzer as a server of the Language Server Protocol (`--lsp`), for an editor that has no
//! extension of its own: the editor sends the text of each open document as it changes, and the
//! server answers with that document's findings as diagnostics.
//!
//! It serves diagnostics only. Reports, comparisons with a base revision, and hotspots stay with
//! the command line, which an editor does not need a server for.
//!
//! Reading path: `transport` (how a message is framed) → `uri` (which file an address names) →
//! `workspace` (the findings of one document) → `diagnostics` (how a finding is shown) → this
//! file (the conversation with the client).
//!
//! decision: the protocol is written here on `serde_json` alone, with no protocol library. The
//! server reads one message, answers it, and reads the next, on one thread; that needs the
//! framing and a dozen message shapes, and it also runs where there are no threads, as in the
//! WASI build.
//! tradeoff: an analysis is not abandoned when a newer edit of the same document is already
//! waiting, so a burst of edits is analyzed one by one. One file is analyzed in milliseconds.

mod diagnostics;
mod transport;
mod uri;
mod workspace;

use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::path::PathBuf;

use serde_json::{Value, json};
use workspace::Workspace;

use crate::{NAME, VERSION, config, ignore};

const PROTOCOL: &str = "2.0";
/// The member of a message that names what it asks for; an answer has none.
const METHOD: &str = "method";

// The requests and notifications the server acts on.
const INITIALIZE: &str = "initialize";
const INITIALIZED: &str = "initialized";
const SHUTDOWN: &str = "shutdown";
const EXIT: &str = "exit";
const DID_OPEN: &str = "textDocument/didOpen";
const DID_CHANGE: &str = "textDocument/didChange";
const DID_CLOSE: &str = "textDocument/didClose";
const DID_CHANGE_WATCHED_FILES: &str = "workspace/didChangeWatchedFiles";
const DID_CHANGE_WORKSPACE_FOLDERS: &str = "workspace/didChangeWorkspaceFolders";

// What the server sends of its own accord.
const PUBLISH_DIAGNOSTICS: &str = "textDocument/publishDiagnostics";
const REGISTER_CAPABILITY: &str = "client/registerCapability";
/// The identifier of the server's one request and of the registration it makes.
const WATCH_REGISTRATION: &str = "esa-watched-files";

/// The protocol's code for a request the server does not serve.
const METHOD_NOT_FOUND: i32 = -32601;
/// The protocol's number for a client that sends the whole text with every change.
const FULL_TEXT: u8 = 1;

// Where the parts of a message's parameters are.
const DOCUMENT_URI: &str = "/textDocument/uri";
const OPENED_TEXT: &str = "/textDocument/text";
const CHANGES: &str = "/contentChanges";
const CHANGED_TEXT: &str = "text";
const WORKSPACE_FOLDERS: &str = "/workspaceFolders";
const FOLDER_URI: &str = "uri";
const ROOT_URI: &str = "/rootUri";
const ROOT_PATH: &str = "/rootPath";
const ADDED_FOLDERS: &str = "/event/added";
const REMOVED_FOLDERS: &str = "/event/removed";
const CAN_REGISTER_WATCHERS: &str =
    "/capabilities/workspace/didChangeWatchedFiles/dynamicRegistration";

/// The exit code the protocol asks for when the client did not ask for a shutdown first.
pub const EXIT_WITHOUT_SHUTDOWN: u8 = 1;

/// How the conversation with the client ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// The client asked the server to shut down and then to exit.
    Orderly,
    /// The client asked for the exit without a shutdown, or closed the input.
    Abrupt,
}

/// The server's side of one conversation.
struct Server {
    workspace: Workspace,
    /// The text of each open document, by the address the client names it with.
    documents: BTreeMap<String, String>,
    /// Whether the client lets a server ask to be told about changed files.
    can_register_watchers: bool,
    ending: Ending,
}

fn response(id: &Value, result: Value) -> Value {
    json!({"jsonrpc": PROTOCOL, "id": id, "result": result})
}

fn notification(method: &str, params: Value) -> Value {
    json!({"jsonrpc": PROTOCOL, "method": method, "params": params})
}

/// What the server tells a client about itself.
///
/// invariant: the client is asked for the whole text with every change, which `changed` relies
/// on, and to report the folders it adds and removes, which `refolder` acts on. Positions are counted in UTF-16 code units, the protocol's default and the unit
/// of a finding's column, so no position encoding is negotiated.
fn capabilities() -> Value {
    json!({
        "capabilities": {
            "textDocumentSync": {"openClose": true, "change": FULL_TEXT},
            "workspace": {
                "workspaceFolders": {"supported": true, "changeNotifications": true},
            },
        },
        "serverInfo": {"name": NAME, "version": VERSION},
    })
}

/// The local paths of the folders listed at `pointer` in a message's parameters. A folder
/// that is no local directory is left out, as is a list that is missing or null.
fn listed_folders(params: &Value, pointer: &str) -> Vec<PathBuf> {
    let listed = params.pointer(pointer).and_then(Value::as_array);
    listed
        .into_iter()
        .flatten()
        .filter_map(|folder| folder.get(FOLDER_URI)?.as_str())
        .filter_map(uri::file_path)
        .collect()
}

/// The folders the client has open when the conversation starts.
///
/// invariant: the first of these that names a local directory decides: the workspace folders,
/// the root address, the root path. A client may send an empty list of folders together with
/// its root, and an older one sends the root path alone.
fn folders(params: &Value) -> Vec<PathBuf> {
    let root_uri = || params.pointer(ROOT_URI)?.as_str().and_then(uri::file_path);
    let root_path = || {
        let path = PathBuf::from(params.pointer(ROOT_PATH)?.as_str()?);
        path.is_absolute().then_some(path)
    };
    let listed = listed_folders(params, WORKSPACE_FOLDERS);
    if listed.is_empty() {
        root_uri().or_else(root_path).into_iter().collect()
    } else {
        listed
    }
}

/// A document as a notification carries it: the address the client names it with, and its text.
#[derive(Clone, Copy)]
struct Document<'a> {
    uri: &'a str,
    text: &'a str,
}

/// The address of the document a notification is about.
fn document_uri(params: &Value) -> Option<&str> {
    params.pointer(DOCUMENT_URI)?.as_str()
}

/// The document a client has opened. `None` when the notification lacks its address or text.
fn opened(params: &Value) -> Option<Document<'_>> {
    Some(Document {
        uri: document_uri(params)?,
        text: params.pointer(OPENED_TEXT)?.as_str()?,
    })
}

/// The document a change leaves: its text is that of the last change, each being the whole
/// text. `None` when the notification lacks its address or a change.
fn changed(params: &Value) -> Option<Document<'_>> {
    let changes = params.pointer(CHANGES)?.as_array()?;
    Some(Document {
        uri: document_uri(params)?,
        text: changes.last()?.get(CHANGED_TEXT)?.as_str()?,
    })
}

impl Server {
    fn new() -> Self {
        Server {
            workspace: Workspace::of(Vec::new()),
            documents: BTreeMap::new(),
            can_register_watchers: false,
            ending: Ending::Abrupt,
        }
    }

    /// The diagnostics of one document, as the notification that replaces its earlier ones.
    ///
    /// invariant: every document gets an answer. One that is not analyzed — no local file, no
    /// grammar, or ignored — gets an empty list, which clears what the client showed before.
    fn diagnostics_of(&self, document: Document) -> Value {
        let Document { uri, text } = document;
        let findings = uri::file_path(uri).map(|file| self.workspace.findings(&file, text));
        let diagnostics = match findings {
            None => Vec::new(),
            Some(Ok(findings)) => diagnostics::of_findings(&findings, text),
            Some(Err(problem)) => vec![diagnostics::of_failure(&problem)],
        };
        notification(
            PUBLISH_DIAGNOSTICS,
            json!({"uri": uri, "diagnostics": diagnostics}),
        )
    }

    /// Keep a document's new text and answer with its diagnostics. A notification that did
    /// not carry a document is not acted on; a notification has no answer to refuse it with.
    fn keep(&mut self, document: Option<Document>) -> Vec<Value> {
        let Some(document) = document else {
            return Vec::new();
        };
        self.documents
            .insert(document.uri.to_owned(), document.text.to_owned());
        vec![self.diagnostics_of(document)]
    }

    /// Forget a closed document and clear its diagnostics, which the client would otherwise
    /// keep showing for a file nobody has open.
    fn forget(&mut self, uri: Option<&str>) -> Vec<Value> {
        let Some(uri) = uri else {
            return Vec::new();
        };
        self.documents.remove(uri);
        vec![notification(
            PUBLISH_DIAGNOSTICS,
            json!({"uri": uri, "diagnostics": []}),
        )]
    }

    /// The diagnostics of every open document, analyzed again.
    fn every_document(&self) -> Vec<Value> {
        self.documents
            .iter()
            .map(|(uri, text)| self.diagnostics_of(Document { uri, text }))
            .collect()
    }

    /// Take up a change to the client's folders, and analyze every open document again: the
    /// folder a document is in decides which directory it is analyzed from.
    fn refolder(&mut self, params: &Value) -> Vec<Value> {
        self.workspace.change_folders(
            listed_folders(params, ADDED_FOLDERS),
            &listed_folders(params, REMOVED_FOLDERS),
        );
        self.every_document()
    }

    /// The request to be told when a configuration or ignore file changes, if the client takes
    /// such requests.
    ///
    /// decision: only the two file names are watched. A file that a configuration extends may
    /// have any name; a change to one holds from the next edit of each document
    /// (`Workspace::findings`), as does every change when the client takes no such request.
    fn watch_request(&self) -> Option<Value> {
        let watchers: Vec<Value> = [config::FILE_NAME, ignore::FILE_NAME]
            .iter()
            .map(|name| json!({"globPattern": format!("**/{name}")}))
            .collect();
        self.can_register_watchers.then(|| {
            json!({
                "jsonrpc": PROTOCOL,
                "id": WATCH_REGISTRATION,
                "method": REGISTER_CAPABILITY,
                "params": {"registrations": [{
                    "id": WATCH_REGISTRATION,
                    "method": DID_CHANGE_WATCHED_FILES,
                    "registerOptions": {"watchers": watchers},
                }]},
            })
        })
    }

    /// The answer to a request.
    ///
    /// invariant: every request is answered; one the server does not serve is refused by name.
    fn respond(&mut self, method: &str, id: &Value, params: &Value) -> Value {
        match method {
            INITIALIZE => {
                self.workspace = Workspace::of(folders(params));
                self.can_register_watchers = params
                    .pointer(CAN_REGISTER_WATCHERS)
                    .and_then(Value::as_bool)
                    .unwrap_or_default();
                response(id, capabilities())
            }
            SHUTDOWN => {
                self.ending = Ending::Orderly;
                response(id, Value::Null)
            }
            other => json!({
                "jsonrpc": PROTOCOL,
                "id": id,
                "error": {
                    "code": METHOD_NOT_FOUND,
                    "message": format!("Unsupported request: {other}"),
                },
            }),
        }
    }

    /// What a notification makes the server send. One it does not act on is ignored, as the
    /// protocol asks.
    fn notified(&mut self, method: &str, params: &Value) -> Vec<Value> {
        match method {
            INITIALIZED => self.watch_request().into_iter().collect(),
            DID_OPEN => self.keep(opened(params)),
            DID_CHANGE => self.keep(changed(params)),
            DID_CLOSE => self.forget(document_uri(params)),
            DID_CHANGE_WATCHED_FILES => self.every_document(),
            DID_CHANGE_WORKSPACE_FOLDERS => self.refolder(params),
            _ => Vec::new(),
        }
    }

    /// The messages one message from the client is answered with. A message without a method
    /// is the client's answer to the server's own request, and needs none.
    fn answers(&mut self, message: &Value) -> Vec<Value> {
        let params = message.get("params").unwrap_or(&Value::Null);
        match (
            message.get(METHOD).and_then(Value::as_str),
            message.get("id"),
        ) {
            (Some(method), Some(id)) => vec![self.respond(method, id, params)],
            (Some(method), None) => self.notified(method, params),
            (None, _) => Vec::new(),
        }
    }
}

/// Serve one client from `input` to `output` until it asks for the exit or closes the input.
///
/// invariant: messages are answered in the order they arrive, each before the next is read.
/// invariant: nothing but protocol messages is written to `output`.
/// invariant: an error means the conversation cannot go on: a message that cannot be read, or
/// an answer that cannot be written.
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> Result<Ending, String> {
    let mut server = Server::new();
    while let Some(message) = transport::read_message(input)? {
        if message.get(METHOD).and_then(Value::as_str) == Some(EXIT) {
            return Ok(server.ending);
        }
        for answer in server.answers(&message) {
            transport::write_message(output, &answer)
                .map_err(|error| format!("could not write to the client: {error}"))?;
        }
    }
    Ok(Ending::Abrupt)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;
    use crate::test_support::{Scratch, scratch_directory};

    const MAGIC: &str = "def f(x):\n    return x * 42\n";
    const CLEAN: &str = "def f(x):\n    return x\n";

    /// What a client would write for a path. Scratch directories need no escaping.
    fn uri_of(path: &Path) -> String {
        let slashed = path.to_string_lossy().replace('\\', "/");
        format!("file://{}{slashed}", if cfg!(windows) { "/" } else { "" })
    }

    fn request(id: u32, method: &str, params: Value) -> Value {
        json!({"jsonrpc": PROTOCOL, "id": id, "method": method, "params": params})
    }

    fn initialize(folder: &Path, capabilities: Value) -> Value {
        let folders = json!([{"uri": uri_of(folder), "name": "scratch"}]);
        request(
            1,
            INITIALIZE,
            json!({"workspaceFolders": folders, "capabilities": capabilities}),
        )
    }

    fn opened(file: &Path, text: &str) -> Value {
        notification(
            DID_OPEN,
            json!({"textDocument": {"uri": uri_of(file), "text": text}}),
        )
    }

    /// What the server writes for these messages, and how the conversation ends.
    fn conversation(messages: &[Value]) -> (Vec<Value>, Ending) {
        let mut input = Vec::new();
        for message in messages {
            transport::write_message(&mut input, message).unwrap();
        }
        let mut output = Vec::new();
        let ending = serve(&mut input.as_slice(), &mut output).unwrap();
        let mut written = output.as_slice();
        let answers = std::iter::from_fn(|| transport::read_message(&mut written).unwrap());
        (answers.collect(), ending)
    }

    /// The rule codes of each published list of diagnostics, in the order they were published.
    fn published_codes(answers: &[Value]) -> Vec<Vec<&str>> {
        answers
            .iter()
            .filter(|answer| answer["method"] == PUBLISH_DIAGNOSTICS)
            .map(|answer| {
                let diagnostics = answer["params"]["diagnostics"].as_array().unwrap();
                diagnostics
                    .iter()
                    .filter_map(|diagnostic| diagnostic["code"].as_str())
                    .collect()
            })
            .collect()
    }

    fn scratch(name: &str) -> (Scratch, PathBuf) {
        let directory = scratch_directory(name);
        let file = directory.join("a.py");
        (directory, file)
    }

    #[test]
    fn a_document_gets_diagnostics_when_opened_changed_and_closed() {
        let (directory, file) = scratch("lsp-lifecycle");
        let changed = notification(
            DID_CHANGE,
            json!({
                "textDocument": {"uri": uri_of(&file), "version": 2},
                "contentChanges": [{"text": MAGIC}, {"text": CLEAN}],
            }),
        );
        let closed = notification(DID_CLOSE, json!({"textDocument": {"uri": uri_of(&file)}}));

        let (answers, _) = conversation(&[
            initialize(&directory, json!({})),
            notification(INITIALIZED, json!({})),
            opened(&file, MAGIC),
            changed,
            closed,
        ]);

        assert_eq!(answers[0]["result"], capabilities());
        assert_eq!(answers[1]["params"]["uri"], uri_of(&file));
        assert_eq!(
            published_codes(&answers),
            [vec!["ESA006"], vec![], vec![]],
            "{answers:?}"
        );
    }

    #[test]
    fn a_changed_configuration_is_applied_to_every_open_document() {
        let (directory, file) = scratch("lsp-watched");
        let can_register = json!({
            "workspace": {"didChangeWatchedFiles": {"dynamicRegistration": true}},
        });
        // The conversation is read whole before it is served, so the file is written first and
        // the notification stands for the moment the client saw it change.
        fs::write(directory.join(config::FILE_NAME), "{ nope").unwrap();

        let (answers, _) = conversation(&[
            initialize(&directory, can_register),
            notification(INITIALIZED, json!({})),
            json!({"jsonrpc": PROTOCOL, "id": WATCH_REGISTRATION, "result": null}),
            opened(&file, MAGIC),
            notification(DID_CHANGE_WATCHED_FILES, json!({"changes": []})),
        ]);

        let watchers = &answers[1]["params"]["registrations"][0]["registerOptions"]["watchers"];
        assert_eq!(answers[1]["method"], REGISTER_CAPABILITY);
        assert_eq!(
            *watchers,
            json!([{"globPattern": "**/.esaconfig.json"}, {"globPattern": "**/.esaignore"}])
        );
        assert_eq!(
            answers.len(),
            4,
            "the client's answer needs none: {answers:?}"
        );
        for republished in &answers[2..] {
            let message = republished["params"]["diagnostics"][0]["message"].as_str();
            assert!(
                message.is_some_and(|message| message.starts_with("Invalid configuration ")),
                "{republished}"
            );
        }
    }

    #[test]
    fn a_client_that_takes_no_registrations_is_asked_for_none() {
        let (directory, _) = scratch("lsp-no-registration");

        let (answers, _) = conversation(&[
            initialize(&directory, json!({})),
            notification(INITIALIZED, json!({})),
        ]);

        assert_eq!(answers.len(), 1);
    }

    #[test]
    fn a_document_that_is_no_local_file_gets_an_empty_list() {
        let untitled = json!({"textDocument": {"uri": "untitled:Untitled-1", "text": MAGIC}});

        let (answers, _) = conversation(&[notification(DID_OPEN, untitled)]);

        assert_eq!(
            answers,
            [notification(
                PUBLISH_DIAGNOSTICS,
                json!({"uri": "untitled:Untitled-1", "diagnostics": []})
            )]
        );
    }

    #[test]
    fn an_unserved_request_is_refused_by_name_and_an_unserved_notification_ignored() {
        let (answers, _) = conversation(&[
            request(7, "textDocument/hover", json!({})),
            notification("$/setTrace", json!({"value": "off"})),
        ]);

        assert_eq!(
            answers,
            [json!({
                "jsonrpc": PROTOCOL,
                "id": 7,
                "error": {
                    "code": METHOD_NOT_FOUND,
                    "message": "Unsupported request: textDocument/hover",
                },
            })]
        );
    }

    #[test]
    fn the_ending_is_orderly_only_after_a_shutdown_and_an_exit() {
        let exit = notification(EXIT, Value::Null);
        let shutdown = request(2, SHUTDOWN, Value::Null);

        let (answers, orderly) = conversation(&[shutdown.clone(), exit.clone()]);

        assert_eq!(answers, [response(&json!(2), Value::Null)]);
        assert_eq!(orderly, Ending::Orderly);
        assert_eq!(conversation(&[exit]).1, Ending::Abrupt);
        assert_eq!(conversation(&[shutdown]).1, Ending::Abrupt, "closed input");
    }

    #[test]
    fn an_unreadable_message_ends_the_conversation_with_an_error() {
        let mut output = Vec::new();
        let served = serve(&mut "Content-Length: 1\r\n\r\n{".as_bytes(), &mut output);

        assert!(
            served
                .unwrap_err()
                .starts_with("a message body is not JSON")
        );
    }

    #[test]
    fn the_root_address_names_the_folder_of_a_client_without_workspace_folders() {
        let (directory, _) = scratch("lsp-root");
        let root = json!({"rootUri": uri_of(&directory), "workspaceFolders": null});

        assert_eq!(folders(&root), [directory.to_path_buf()]);
        assert_eq!(folders(&json!({})), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_root_names_the_folder_of_a_client_that_lists_no_folders() {
        let (directory, _) = scratch("lsp-root-fallback");
        let elsewhere = directory.join("elsewhere");
        let path = directory.to_string_lossy();
        let empty_list = json!({"rootUri": uri_of(&directory), "workspaceFolders": []});
        let path_alone = json!({"rootPath": path, "rootUri": null});
        let both = json!({"rootUri": uri_of(&directory), "rootPath": elsewhere.to_string_lossy()});
        let listed = json!({
            "rootUri": uri_of(&directory),
            "workspaceFolders": [{"uri": uri_of(&elsewhere), "name": "elsewhere"}],
        });

        assert_eq!(folders(&empty_list), [directory.to_path_buf()]);
        assert_eq!(folders(&path_alone), [directory.to_path_buf()]);
        assert_eq!(folders(&both), [directory.to_path_buf()]);
        assert_eq!(folders(&listed), [elsewhere]);
        assert_eq!(
            folders(&json!({"rootPath": "relative"})),
            Vec::<PathBuf>::new()
        );
    }

    #[test]
    fn a_folder_added_later_governs_the_open_documents_inside_it() {
        let (directory, _) = scratch("lsp-folder-added");
        let added = directory.join("other-repo");
        let file = added.join("src/gen/a.py");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(added.join(ignore::FILE_NAME), "src/gen/\n").unwrap();
        let folder = json!([{"uri": uri_of(&added), "name": "other-repo"}]);
        let change = |added: &Value, removed: &Value| {
            notification(
                DID_CHANGE_WORKSPACE_FOLDERS,
                json!({"event": {"added": added, "removed": removed}}),
            )
        };

        let (answers, _) = conversation(&[
            initialize(&directory.join("first"), json!({})),
            opened(&file, MAGIC),
            change(&folder, &json!([])),
            change(&json!([]), &folder),
        ]);

        assert_eq!(
            published_codes(&answers),
            [vec!["ESA006"], vec![], vec!["ESA006"]],
            "{answers:?}"
        );
    }
}
