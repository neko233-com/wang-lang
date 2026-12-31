use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

struct Lsp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
}

impl Lsp {
    fn start() -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_wang"))
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        Self { child, stdin, stdout }
    }

    fn send(&mut self, message: &Value) {
        let body = serde_json::to_vec(message).unwrap();
        write!(self.stdin, "Content-Length: {}\r\n\r\n", body.len()).unwrap();
        self.stdin.write_all(&body).unwrap();
        self.stdin.flush().unwrap();
    }

    fn read(&mut self) -> Value {
        let mut length = None;
        loop {
            let mut line = String::new();
            let read = self.stdout.read_line(&mut line).unwrap();
            assert!(read > 0, "unexpected LSP EOF");
            let trimmed = line.trim_end_matches(['\r', '\n']);
            if trimmed.is_empty() {
                break;
            }
            if let Some(value) = trimmed.strip_prefix("Content-Length:") {
                length = Some(value.trim().parse::<usize>().unwrap());
            }
        }
        let mut body = vec![0u8; length.expect("Content-Length")];
        self.stdout.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    fn request(&mut self, id: i64, method: &str, params: Value) -> Value {
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        loop {
            let message = self.read();
            if message.get("id") == Some(&json!(id)) {
                return message;
            }
        }
    }

    fn shutdown(mut self) {
        let response = self.request(99, "shutdown", Value::Null);
        assert_eq!(response["result"], Value::Null);
        self.send(&json!({"jsonrpc": "2.0", "method": "exit"}));
        assert!(self.child.wait().unwrap().success());
    }
}

fn uri() -> &'static str {
    "file:///workspace/main.wang"
}

#[test]
fn lsp_serves_single_document_editor_features() {
    let mut lsp = Lsp::start();
    let init = lsp.request(1, "initialize", json!({"capabilities": {}}));
    assert_eq!(init["result"]["serverInfo"]["name"], "wang-lsp");
    assert_eq!(init["result"]["capabilities"]["textDocumentSync"], 1);
    assert_eq!(init["result"]["capabilities"]["definitionProvider"], true);
    assert_eq!(init["result"]["capabilities"]["formattingProvider"], Value::Null);
    assert_eq!(
        init["result"]["capabilities"]["documentFormattingProvider"],
        true
    );
    lsp.send(&json!({"jsonrpc": "2.0", "method": "initialized", "params": {}}));

    let source = "fn double(x: int32) -> int32 {\n    return x * 2;\n}\nfn main() {\n    const value: int32 = double(21);\n    Io.Println(value);\n}\n";
    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didOpen",
        "params": {"textDocument": {"uri": uri(), "languageId": "wang", "version": 1, "text": source}}
    }));
    let diagnostics = lsp.read();
    assert_eq!(diagnostics["method"], "textDocument/publishDiagnostics");
    assert_eq!(diagnostics["params"]["diagnostics"], json!([]));

    let def = lsp.request(
        2,
        "textDocument/definition",
        json!({"textDocument": {"uri": uri()}, "position": {"line": 4, "character": 25}}),
    );
    assert_eq!(def["result"]["uri"], uri());
    assert_eq!(def["result"]["range"]["start"], json!({"line": 0, "character": 3}));
    assert_eq!(def["result"]["range"]["end"], json!({"line": 0, "character": 9}));

    let hover = lsp.request(
        3,
        "textDocument/hover",
        json!({"textDocument": {"uri": uri()}, "position": {"line": 0, "character": 4}}),
    );
    let hover_text = hover["result"]["contents"]["value"].as_str().unwrap();
    assert!(hover_text.contains("function") && hover_text.contains("double"), "{hover_text}");

    let refs = lsp.request(
        4,
        "textDocument/references",
        json!({
            "textDocument": {"uri": uri()},
            "position": {"line": 4, "character": 25},
            "context": {"includeDeclaration": true}
        }),
    );
    assert_eq!(refs["result"].as_array().unwrap().len(), 2);
    let refs_use_only = lsp.request(
        5,
        "textDocument/references",
        json!({
            "textDocument": {"uri": uri()},
            "position": {"line": 4, "character": 25},
            "context": {"includeDeclaration": false}
        }),
    );
    assert_eq!(refs_use_only["result"].as_array().unwrap().len(), 1);

    let rename = lsp.request(
        6,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": uri()},
            "position": {"line": 4, "character": 10},
            "newName": "total"
        }),
    );
    let edits = rename["result"]["changes"][uri()].as_array().unwrap();
    assert_eq!(edits.len(), 2);
    assert!(edits.iter().all(|edit| edit["newText"] == "total"));

    let bad_rename = lsp.request(
        7,
        "textDocument/rename",
        json!({
            "textDocument": {"uri": uri()},
            "position": {"line": 4, "character": 25},
            "newName": "triple"
        }),
    );
    assert_eq!(bad_rename["error"]["code"], -32602);

    let symbols = lsp.request(
        8,
        "textDocument/documentSymbol",
        json!({"textDocument": {"uri": uri()}}),
    );
    let names: Vec<&str> = symbols["result"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|item| item["name"].as_str())
        .collect();
    assert!(names.contains(&"double") && names.contains(&"main") && names.contains(&"value"));

    let messy = "fn main() {   \n    const x:int32=1;\n    Io.Println(x);\n}\n";
    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri(), "version": 2},
            "contentChanges": [{"text": messy}]
        }
    }));
    let diagnostics = lsp.read();
    assert_eq!(diagnostics["params"]["diagnostics"], json!([]));
    let format = lsp.request(
        9,
        "textDocument/formatting",
        json!({"textDocument": {"uri": uri()}, "options": {"tabSize": 4, "insertSpaces": true}}),
    );
    let edits = format["result"].as_array().unwrap();
    assert_eq!(edits.len(), 1);
    let formatted = edits[0]["newText"].as_str().unwrap();
    assert!(!formatted.contains("   \n"), "{formatted}");
    assert_ne!(formatted, messy);

    let emoji = "fn main() {\n    const s = \"\u{1f600}\";\n    const value = 7;\n    Io.Println(value);\n}\n";
    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri(), "version": 3},
            "contentChanges": [{"text": emoji}]
        }
    }));
    let diagnostics = lsp.read();
    assert_eq!(diagnostics["params"]["diagnostics"], json!([]));
    let line = emoji.lines().nth(3).unwrap();
    let character = line[..line.find("value").unwrap()].encode_utf16().count();
    let hover = lsp.request(
        10,
        "textDocument/hover",
        json!({
            "textDocument": {"uri": uri()},
            "position": {"line": 3, "character": character}
        }),
    );
    assert!(hover["result"]["contents"]["value"]
        .as_str()
        .unwrap()
        .contains("value"));

    // A full CRLF change preserves the original UTF-16 offsets used by the
    // editor index even after a supplementary code point and CJK text.
    let crlf = "fn main() {\r\n    const s = \"中😀\";\r\n    const value = 7;\r\n    Io.Println(value);\r\n}";
    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri(), "version": 4},
            "contentChanges": [{"text": crlf}]
        }
    }));
    let diagnostics = lsp.read();
    assert_eq!(diagnostics["params"]["diagnostics"], json!([]));
    let rename = lsp.request(12, "textDocument/rename", json!({
        "textDocument": {"uri": uri()},
        "position": {"line": 3, "character": 16},
        "newName": "total"
    }));
    let edits = rename["result"]["changes"][uri()].as_array().unwrap();
    assert_eq!(edits, &vec![
        json!({"range":{"start":{"line":2,"character":10},"end":{"line":2,"character":15}},"newText":"total"}),
        json!({"range":{"start":{"line":3,"character":15},"end":{"line":3,"character":20}},"newText":"total"})
    ]);

    let invalid = "fn main() {\n    const x: = 1;\n}\n";
    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didChange",
        "params": {
            "textDocument": {"uri": uri(), "version": 5},
            "contentChanges": [{"text": invalid}]
        }
    }));
    let diagnostics = lsp.read();
    let items = diagnostics["params"]["diagnostics"].as_array().unwrap();
    assert!(!items.is_empty());
    assert_eq!(items[0]["severity"], 1);
    assert_eq!(items[0]["source"], "wang");

    let unknown = lsp.request(11, "workspace/nonExistent", json!({}));
    assert_eq!(unknown["error"]["code"], -32601);

    lsp.send(&json!({
        "jsonrpc": "2.0",
        "method": "textDocument/didClose",
        "params": {"textDocument": {"uri": uri()}}
    }));
    let close = lsp.read();
    assert_eq!(close["params"]["diagnostics"], json!([]));
    lsp.shutdown();
}
