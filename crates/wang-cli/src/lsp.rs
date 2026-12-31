//! Minimal stdio Language Server Protocol adapter over the single-buffer
//! `wang_core::editor` index, parser diagnostics and formatter.
//!
//! Supported methods: initialize, shutdown/exit, didOpen/didChange/didClose,
//! definition, references, rename, hover, documentSymbol and formatting.
//! Cross-file resolution and full type-checker diagnostics are not advertised.

use std::collections::HashMap;
use std::io::{self, BufRead, BufReader, Write};

use serde_json::{json, Map, Value};
use wang_core::editor::{self, Index};
use wang_core::source::{Severity, SourceFile};
use wang_core::{formatter, parser};

pub fn run() -> Result<(), String> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut reader = BufReader::new(stdin.lock());
    let mut writer = stdout.lock();
    let mut documents: HashMap<String, String> = HashMap::new();
    loop {
        let Some(message) = read_message(&mut reader)? else {
            break;
        };
        let method = message
            .get("method")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if method.is_empty() {
            continue;
        }
        let id = message.get("id").cloned();
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        if method == "exit" {
            break;
        }
        let mut outbound: Vec<Value> = Vec::new();
        match method.as_str() {
            "initialize" => {
                if let Some(id) = id {
                    outbound.push(success(
                        id,
                        json!({
                            "capabilities": {
                                "textDocumentSync": 1,
                                "definitionProvider": true,
                                "referencesProvider": true,
                                "renameProvider": true,
                                "hoverProvider": true,
                                "documentSymbolProvider": true,
                                "documentFormattingProvider": true
                            },
                            "serverInfo": {
                                "name": "wang-lsp",
                                "version": env!("CARGO_PKG_VERSION")
                            }
                        }),
                    ));
                }
            }
            "initialized" | "$/cancelRequest" => {}
            "shutdown" => {
                if let Some(id) = id {
                    outbound.push(success(id, Value::Null));
                }
            }
            "textDocument/didOpen" => {
                if let Some(text) = params
                    .pointer("/textDocument/text")
                    .and_then(Value::as_str)
                {
                    let uri = params
                        .pointer("/textDocument/uri")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_string();
                    documents.insert(uri.clone(), text.to_string());
                    outbound.push(diagnostics_notification(&uri, text));
                }
            }
            "textDocument/didChange" => {
                let uri = params
                    .pointer("/textDocument/uri")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                if let Some(text) = params
                    .pointer("/contentChanges")
                    .and_then(Value::as_array)
                    .and_then(|changes| changes.last())
                    .and_then(|change| change.get("text"))
                    .and_then(Value::as_str)
                {
                    documents.insert(uri.clone(), text.to_string());
                    outbound.push(diagnostics_notification(&uri, text));
                }
            }
            "textDocument/didClose" => {
                let uri = params
                    .pointer("/textDocument/uri")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_string();
                documents.remove(&uri);
                outbound.push(json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": { "uri": uri, "diagnostics": [] }
                }));
            }
            "textDocument/definition" => {
                if let Some(id) = id {
                    outbound.push(reply(
                        id,
                        definition(&documents, &params).unwrap_or(Value::Null),
                    ));
                }
            }
            "textDocument/references" => {
                if let Some(id) = id {
                    outbound.push(reply(
                        id,
                        references(&documents, &params).unwrap_or_else(|| json!([])),
                    ));
                }
            }
            "textDocument/rename" => {
                if let Some(id) = id {
                    match rename(&documents, &params) {
                        Ok(edit) => outbound.push(success(id, edit)),
                        Err(message) => outbound.push(failure(id, -32602, &message)),
                    }
                }
            }
            "textDocument/hover" => {
                if let Some(id) = id {
                    outbound.push(reply(
                        id,
                        hover(&documents, &params).unwrap_or(Value::Null),
                    ));
                }
            }
            "textDocument/documentSymbol" => {
                if let Some(id) = id {
                    outbound.push(reply(
                        id,
                        document_symbols(&documents, &params).unwrap_or_else(|| json!([])),
                    ));
                }
            }
            "textDocument/formatting" => {
                if let Some(id) = id {
                    outbound.push(reply(
                        id,
                        formatting(&documents, &params).unwrap_or_else(|| json!([])),
                    ));
                }
            }
            _ => {
                if let Some(id) = id {
                    outbound.push(failure(
                        id,
                        -32601,
                        &format!("method not found: {method}"),
                    ));
                }
            }
        }
        for response in outbound {
            write_message(&mut writer, &response)?;
        }
    }
    Ok(())
}

fn success(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn failure(id: Value, code: i64, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    })
}

fn reply(id: Value, result: Value) -> Value {
    success(id, result)
}

fn read_message(reader: &mut impl BufRead) -> Result<Option<Value>, String> {
    let mut content_length = None;
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line).map_err(|e| e.to_string())?;
        if read == 0 {
            return Ok(None);
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            if content_length.is_some() {
                break;
            }
            continue;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = Some(
                    value
                        .trim()
                        .parse::<usize>()
                        .map_err(|_| "invalid LSP Content-Length".to_string())?,
                );
            }
        }
    }
    let length = content_length.ok_or_else(|| "missing LSP Content-Length".to_string())?;
    let mut body = vec![0u8; length];
    reader.read_exact(&mut body).map_err(|e| e.to_string())?;
    let value: Value = serde_json::from_slice(&body).map_err(|e| e.to_string())?;
    Ok(Some(value))
}

fn write_message(writer: &mut impl Write, value: &Value) -> Result<(), String> {
    let body = serde_json::to_vec(value).map_err(|e| e.to_string())?;
    write!(writer, "Content-Length: {}\r\n\r\n", body.len()).map_err(|e| e.to_string())?;
    writer.write_all(&body).map_err(|e| e.to_string())?;
    writer.flush().map_err(|e| e.to_string())
}

fn diagnostics_notification(uri: &str, text: &str) -> Value {
    let file = SourceFile::new(uri, text.to_string());
    let (_, diagnostics) = parser::parse_file(file);
    let map = editor::utf16_map(text);
    let lines = LogicalLineIndex::new(text);
    let items: Vec<Value> = diagnostics
        .iter()
        .map(|diagnostic| {
            let (start, end) = diagnostic
                .span
                .map(|span| {
                    let start = span.start as usize;
                    let end = span.end as usize;
                    (
                        map.get(start).copied().unwrap_or(0),
                        map.get(end).copied().unwrap_or(start_utf16(text, start)),
                    )
                })
                .unwrap_or((0, 0));
            let mut item = Map::new();
            item.insert("range".into(), lines.range_json(start, end));
            item.insert(
                "severity".into(),
                json!(match diagnostic.severity {
                    Severity::Error => 1,
                    Severity::Warning => 2,
                }),
            );
            item.insert("source".into(), json!("wang"));
            item.insert("message".into(), json!(diagnostic.message));
            if let Some(code) = &diagnostic.code {
                item.insert("code".into(), json!(code));
            }
            Value::Object(item)
        })
        .collect();
    json!({
        "jsonrpc": "2.0",
        "method": "textDocument/publishDiagnostics",
        "params": { "uri": uri, "diagnostics": items }
    })
}

fn start_utf16(text: &str, byte: usize) -> usize {
    text.get(..byte.min(text.len()))
        .map(|slice| slice.encode_utf16().count())
        .unwrap_or(0)
}

fn document_text<'a>(documents: &'a HashMap<String, String>, params: &Value) -> Option<&'a String> {
    let uri = params.pointer("/textDocument/uri")?.as_str()?;
    documents.get(uri)
}

fn cursor_offset(lines: &LogicalLineIndex, params: &Value) -> Option<usize> {
    let line = usize::try_from(params.pointer("/position/line")?.as_u64()?).ok()?;
    let character = usize::try_from(params.pointer("/position/character")?.as_u64()?).ok()?;
    lines.position_to_offset(line, character)
}

// LSP coordinates count UTF-16 units in logical lines, while the editor and
// parser maps count absolute UTF-16 units in the original, unmodified text.
// Each line excludes its terminator; CRLF consumes two absolute units but
// is one line break. Lone CR and LF are each one line break.
struct LogicalLineIndex {
    lines: Vec<(usize, usize)>,
    surrogate_interiors: Vec<usize>,
}

impl LogicalLineIndex {
    fn new(text: &str) -> Self {
        let mut lines = Vec::new();
        let mut surrogate_interiors = Vec::new();
        let mut start = 0usize;
        let mut offset = 0usize;
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            if ch == '\r' || ch == '\n' {
                lines.push((start, offset));
                offset += 1;
                if ch == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                    offset += 1;
                }
                start = offset;
            } else {
                let width = ch.len_utf16();
                if width == 2 {
                    surrogate_interiors.push(offset + 1);
                }
                offset += width;
            }
        }
        // An empty document and a terminal newline both have a final empty line.
        lines.push((start, offset));
        Self { lines, surrogate_interiors }
    }

    fn position_to_offset(&self, line: usize, character: usize) -> Option<usize> {
        let &(start, end) = self.lines.get(line)?;
        // LSP 3.17 Position clamps an oversized character to the logical EOL.
        // A UTF-16 surrogate interior is not a UTF-8 scalar boundary: refuse
        // such editor input rather than silently targeting an adjacent symbol.
        let offset = start + character.min(end - start);
        if self.surrogate_interiors.binary_search(&offset).is_ok() {
            return None;
        }
        Some(offset)
    }

    fn offset_to_position(&self, offset: usize) -> (usize, usize) {
        let line = self.lines.partition_point(|&(start, _)| start <= offset) - 1;
        let (start, end) = self.lines[line];
        // A raw offset between CR and LF is not an LSP position. Clamp to
        // preceding EOL; only the offset after LF maps to the next line.
        // Preserve the existing preceding-scalar clamp for surrogate interiors.
        let mut offset = offset.min(end);
        if self.surrogate_interiors.binary_search(&offset).is_ok() {
            offset -= 1;
        }
        (line, offset - start)
    }

    fn range_json(&self, start: usize, end: usize) -> Value {
        let (start_line, start_character) = self.offset_to_position(start);
        let (end_line, end_character) = self.offset_to_position(end.max(start));
        json!({
            "start": { "line": start_line, "character": start_character },
            "end": { "line": end_line, "character": end_character }
        })
    }
}

fn location(lines: &LogicalLineIndex, uri: &str, offset: usize, name: &str) -> Value {
    json!({
        "uri": uri,
        "range": lines.range_json(offset, offset + name.encode_utf16().count())
    })
}

fn definition(documents: &HashMap<String, String>, params: &Value) -> Option<Value> {
    let text = document_text(documents, params)?;
    let uri = params.pointer("/textDocument/uri")?.as_str()?;
    let index = Index::new(text).ok()?;
    let lines = LogicalLineIndex::new(text);
    let offset = cursor_offset(&lines, params)?;
    let symbol = index.query(offset, None).ok()?;
    Some(location(&lines, uri, symbol.offsets[0], &symbol.name))
}

fn references(documents: &HashMap<String, String>, params: &Value) -> Option<Value> {
    let text = document_text(documents, params)?;
    let uri = params.pointer("/textDocument/uri")?.as_str()?;
    let index = Index::new(text).ok()?;
    let lines = LogicalLineIndex::new(text);
    let offset = cursor_offset(&lines, params)?;
    let symbol = index.query(offset, None).ok()?;
    let include_declaration = params
        .pointer("/context/includeDeclaration")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let offsets = if include_declaration {
        &symbol.offsets[..]
    } else {
        symbol.offsets.get(1..).unwrap_or(&[])
    };
    Some(Value::Array(
        offsets
            .iter()
            .map(|&offset| location(&lines, uri, offset, &symbol.name))
            .collect(),
    ))
}

fn rename(documents: &HashMap<String, String>, params: &Value) -> Result<Value, String> {
    let text = document_text(documents, params).ok_or("unknown document")?;
    let uri = params
        .pointer("/textDocument/uri")
        .and_then(Value::as_str)
        .ok_or("missing document uri")?;
    let new_name = params
        .pointer("/newName")
        .and_then(Value::as_str)
        .ok_or("missing newName")?;
    let index = Index::new(text)?;
    let lines = LogicalLineIndex::new(text);
    let offset = cursor_offset(&lines, params).ok_or("invalid cursor position")?;
    let symbol = index
        .query(offset, Some(new_name))
        .map_err(|e| e.to_string())?;
    let width = symbol.name.encode_utf16().count();
    let edits: Vec<Value> = symbol
        .offsets
        .iter()
        .map(|&offset| {
            json!({
                "range": lines.range_json(offset, offset + width),
                "newText": new_name
            })
        })
        .collect();
    Ok(json!({ "changes": { uri: edits } }))
}

fn hover(documents: &HashMap<String, String>, params: &Value) -> Option<Value> {
    let text = document_text(documents, params)?;
    let index = Index::new(text).ok()?;
    let lines = LogicalLineIndex::new(text);
    let offset = cursor_offset(&lines, params)?;
    let symbol = index.query(offset, None).ok()?;
    let mut value = format!("**{}** `{}`", symbol.kind, symbol.name);
    if let Some(detail) = symbol.detail() {
        value.push_str(&format!("\n\n`{}`", detail));
    }
    let start = symbol.offsets[0];
    Some(json!({
        "contents": { "kind": "markdown", "value": value },
        "range": lines.range_json(start, start + symbol.name.encode_utf16().count())
    }))
}

fn symbol_kind(kind: &str) -> u32 {
    match kind {
        "function" => 12,
        "class" => 5,
        "struct" => 23,
        "interface" => 11,
        "enum" => 10,
        "variant" => 22,
        "method" => 6,
        "field" => 8,
        "global" => 13,
        "module" => 2,
        _ => 13,
    }
}

fn document_symbols(documents: &HashMap<String, String>, params: &Value) -> Option<Value> {
    let text = document_text(documents, params)?;
    let index = Index::new(text).ok()?;
    let lines = LogicalLineIndex::new(text);
    Some(Value::Array(
        index
            .symbols
            .iter()
            .map(|symbol| {
                let start = symbol.offsets[0];
                let range = lines.range_json(
                    start,
                    start + symbol.name.encode_utf16().count(),
                );
                let mut item = Map::new();
                item.insert("name".into(), json!(symbol.name));
                item.insert("kind".into(), json!(symbol_kind(symbol.kind)));
                item.insert("range".into(), range.clone());
                item.insert("selectionRange".into(), range);
                if let Some(detail) = symbol.detail() {
                    item.insert("detail".into(), json!(detail));
                }
                Value::Object(item)
            })
            .collect(),
    ))
}

fn formatting(documents: &HashMap<String, String>, params: &Value) -> Option<Value> {
    let text = document_text(documents, params)?;
    let formatted = formatter::format_source(text);
    if !formatted.changed {
        return Some(json!([]));
    }
    let lines = LogicalLineIndex::new(text);
    let end = lines.offset_to_position(text.encode_utf16().count());
    Some(json!([{
        "range": {
            "start": { "line": 0, "character": 0 },
            "end": { "line": end.0, "character": end.1 }
        },
        "newText": formatted.text
    }]))
}

#[cfg(test)]
mod line_index_tests {
    use super::*;

    #[test]
    fn logical_lines_preserve_raw_utf16_offsets_and_crlf_interior() {
        for (newline, width) in [("\n", 1), ("\r\n", 2), ("\r", 1)] {
            let text = format!("中😀{newline}X{newline}");
            let index = LogicalLineIndex::new(&text);
            let next = 3 + width;
            let end = next + 1 + width;
            assert_eq!(index.lines, [(0, 3), (next, next + 1), (end, end)]);
            for (offset, position) in [(0, (0, 0)), (1, (0, 1)), (3, (0, 3)),
                (next, (1, 0)), (next + 1, (1, 1)), (end, (2, 0))] {
                assert_eq!(index.offset_to_position(offset), position);
                assert_eq!(index.position_to_offset(position.0, position.1), Some(offset));
            }
            assert_eq!(index.position_to_offset(0, 2), None);
            assert_eq!(index.offset_to_position(2), (0, 1));
            assert_eq!(index.position_to_offset(0, usize::MAX), Some(3));
            assert_eq!(index.position_to_offset(3, 0), None);
            assert_eq!(index.offset_to_position(usize::MAX), (2, 0));
            if width == 2 {
                assert_eq!(index.offset_to_position(4), (0, 3));
                assert_eq!(index.position_to_offset(0, 4), Some(3));
                assert_eq!(index.offset_to_position(next + 2), (1, 1));
            }
            assert_eq!(index.range_json(3, next), json!({
                "start":{"line":0,"character":3},"end":{"line":1,"character":0}
            }));
        }
    }

    #[test]
    fn mixed_breaks_empty_lines_and_no_final_newline() {
        let index = LogicalLineIndex::new("\r\n\rX\n中");
        assert_eq!(index.lines, [(0, 0), (2, 2), (3, 4), (5, 6)]);
        assert_eq!(index.position_to_offset(2, 1), Some(4));
        assert_eq!(index.position_to_offset(3, 1), Some(6));
        assert_eq!(index.offset_to_position(1), (0, 0));
        assert_eq!(index.offset_to_position(6), (3, 1));
        let empty = LogicalLineIndex::new("");
        assert_eq!(empty.position_to_offset(0, 0), Some(0));
        assert_eq!(empty.offset_to_position(0), (0, 0));
        assert_eq!(empty.position_to_offset(1, 0), None);
        assert_eq!(cursor_offset(&index, &json!({"position":{"line":-1,"character":0}})), None);
    }
}
