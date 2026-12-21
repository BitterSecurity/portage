//! Read-only OMP JSONL session importer.
use crate::harness::{mtime_str, Adapter, SessionRef, WriteOpts, WriteOutcome};
use crate::ir::{Block, Message, Role, Session};
use anyhow::{bail, Context, Result};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};

pub struct Omp { root: PathBuf }

impl Omp {
    pub fn new_opt(root: Option<PathBuf>) -> Self {
        let root = match root {
            Some(home) => home.join(".omp/agent/sessions"),
            None => std::env::var_os("PORTAGE_OMP_SESSIONS_DIR").map(PathBuf::from)
                .unwrap_or_else(|| dirs::home_dir().unwrap_or_default().join(".omp/agent/sessions")),
        };
        Self { root }
    }
}

fn string<'a>(v: &'a Value, key: &str) -> Option<&'a str> { v.get(key).and_then(Value::as_str) }
fn loss(session: &mut Session, note: &str) {
    let note = format!("OMP: {note}");
    if !session.losses.contains(&note) { session.losses.push(note); }
}
fn blocks(content: Option<&Value>, session: &mut Session) -> Vec<Block> {
    let mut out = Vec::new();
    match content {
        Some(Value::String(s)) => out.push(Block::Text { text: s.clone() }),
        Some(Value::Array(items)) => for item in items {
            match string(item, "type") {
                Some("text") => if let Some(s) = string(item, "text") { out.push(Block::Text { text: s.into() }); },
                Some("thinking") => {
                    if let Some(s) = string(item, "thinking") { out.push(Block::Reasoning { text: s.into() }); }
                    if item.get("thinkingSignature").is_some() { loss(session, "thinking signatures omitted"); }
                },
                Some("toolCall") => {
                    if let (Some(id), Some(name)) = (string(item, "id"), string(item, "name")) {
                        out.push(Block::ToolCall { id: id.into(), name: name.into(), input: item.get("arguments").cloned().unwrap_or(Value::Null) });
                    } else { loss(session, "malformed tool call omitted"); }
                },
                Some("image") => loss(session, "images and attachment data omitted (not fetched)"),
                Some("redactedThinking") => loss(session, "opaque redacted thinking omitted"),
                _ => loss(session, "unknown content blocks omitted"),
            }
        },
        Some(Value::Null) | None => {},
        _ => loss(session, "unsupported message content omitted"),
    }
    out
}

fn message(v: &Value, timestamp: Option<String>, session: &mut Session) {
    let role = match string(v, "role") {
        Some("user") => Role::User,
        Some("developer") => { loss(session, "developer role mapped to system"); Role::System },
        Some("assistant") => {
            if v.get("model").is_some() || v.get("usage").is_some() || v.get("stopReason").is_some() { loss(session, "assistant model, usage and stop metadata omitted"); }
            Role::Assistant
        },
        Some("toolResult") => {
            let content = blocks(v.get("content"), session);
            let output = content.into_iter().filter_map(|b| match b { Block::Text { text } => Some(text), _ => { loss(session, "non-text tool result content omitted"); None } }).collect::<Vec<_>>().join("\n");
            if v.get("details").is_some() || v.get("toolName").is_some() { loss(session, "tool result name and details omitted"); }
            if let Some(id) = string(v, "toolCallId") {
                session.messages.push(Message { role: Role::User, blocks: vec![Block::ToolResult { call_id: id.into(), output: Value::String(output), is_error: v.get("isError").and_then(Value::as_bool).unwrap_or(false) }], timestamp });
            } else { loss(session, "tool result without call ID omitted"); }
            return;
        },
        Some("bashExecution") | Some("pythonExecution") => {
            let code = string(v, "command").or_else(|| string(v, "code")).unwrap_or("");
            let output = string(v, "output").unwrap_or("");
            loss(session, "direct execution status metadata omitted; command and output mapped to text");
            session.messages.push(Message { role: Role::User, blocks: vec![Block::Text { text: format!("Direct execution:\n{code}\nOutput:\n{output}") }], timestamp });
            return;
        },
        Some("fileMention") => { loss(session, "file mentions and attached file contents omitted"); return; },
        Some("custom") => { loss(session, "custom message metadata omitted"); Role::System },
        _ => { loss(session, "unknown message roles omitted"); return; },
    };
    let content = blocks(v.get("content"), session);
    if !content.is_empty() { session.messages.push(Message { role, blocks: content, timestamp }); }
}

impl Adapter for Omp {
    fn name(&self) -> &'static str { "omp" }
    fn can_read(&self) -> bool { true }
    fn can_write(&self) -> bool { false }
    fn list(&self) -> Result<Vec<SessionRef>> {
        let mut out = Vec::new();
        if !self.root.exists() { return Ok(out); }
        for project in fs::read_dir(&self.root)? {
            let project = project?.path();
            if !project.is_dir() { continue; }
            for file in fs::read_dir(project)? {
                let path = file?.path();
                if path.extension().and_then(|s| s.to_str()) != Some("jsonl") || !path.is_file() { continue; }
                let locator = path.to_string_lossy().into_owned();
                if let Ok(s) = self.read(&locator) {
                    out.push(SessionRef { locator, title: s.title, cwd: s.cwd, modified: mtime_str(&path) });
                }
            }
        }
        Ok(out)
    }
    fn read(&self, locator: &str) -> Result<Session> {
        let file = fs::File::open(Path::new(locator)).with_context(|| format!("reading OMP session {locator}"))?;
        let mut session = Session::new(self.name());
        let mut header = None;
        let mut title = None;
        let mut entries: Vec<Value> = Vec::new();
        let mut ids = HashMap::new();
        for line in BufReader::new(file).lines() {
            let line = line?;
            if line.trim().is_empty() { continue; }
            let v: Value = match serde_json::from_str(&line) { Ok(v) => v, Err(_) => { loss(&mut session, "malformed JSON lines skipped (a live final line may be incomplete)"); continue; } };
            match string(&v, "type") {
                Some("title") if v.get("v").and_then(Value::as_u64) == Some(1) && header.is_none() => title = Some(v),
                Some("session") if header.is_none() => header = Some(v),
                _ if header.is_some() => {
                    let id = string(&v, "id").filter(|s| !s.is_empty()).context("OMP entry missing ID")?.to_owned();
                    if ids.insert(id.clone(), entries.len()).is_some() { bail!("OMP session has duplicate entry ID {id}"); }
                    entries.push(v);
                },
                _ => bail!("OMP session header missing"),
            }
        }
        let header = header.context("OMP session header missing")?;
        if header.get("version").and_then(Value::as_u64).unwrap_or(1) != 3 { bail!("unsupported OMP session version (expected 3)"); }
        session.id = string(&header, "id").context("OMP session header missing ID")?.into();
        session.cwd = string(&header, "cwd").map(str::to_owned);
        session.created = string(&header, "timestamp").map(str::to_owned);
        session.title = title.as_ref().and_then(|v| string(v, "title")).or_else(|| string(&header, "title")).map(str::to_owned);
        if ["additionalDirectories", "parentSession", "continuationOf", "previousSessionFiles", "origin", "titleSource"].iter().any(|k| header.get(k).is_some()) || title.as_ref().and_then(|v| v.get("source")).is_some() { loss(&mut session, "session metadata and extra workspace directories omitted"); }
        if let Some(Value::String(id)) = entries.last().and_then(|last| last.get("activeLeafId")) {
            if !ids.contains_key(id) { loss(&mut session, "active leaf was missing; using newest entry without an active leaf override"); }
        }
        let leaf = entries.last().and_then(|last| match last.get("activeLeafId") {
            None => Some(entries.len() - 1),
            Some(Value::Null) => None,
            Some(Value::String(id)) => ids.get(id).copied().or_else(|| entries.iter().rposition(|e| e.get("activeLeafId").is_none())),
            Some(_) => None,
        });
        if entries.last().and_then(|last| last.get("activeLeafId")).is_some_and(|v| !v.is_null() && !v.is_string()) {
            bail!("OMP entry has invalid activeLeafId");
        }
        let mut path = Vec::new();
        let mut seen = HashSet::new();
        let mut next = leaf;
        while let Some(i) = next {
            if !seen.insert(i) { bail!("OMP session parent chain contains a cycle"); }
            path.push(i);
            next = match entries[i].get("parentId") {
                Some(Value::Null) => None,
                Some(Value::String(id)) => Some(*ids.get(id).with_context(|| format!("OMP session parent ID {id} not found"))?),
                _ => bail!("OMP entry has invalid or missing parentId"),
            };
        }
        path.reverse();
        if path.len() < entries.len() { loss(&mut session, "inactive branches omitted"); }
        for i in path {
            let entry = &entries[i];
            let timestamp = string(entry, "timestamp").map(str::to_owned);
            match string(entry, "type") {
                Some("message") => if let Some(v) = entry.get("message") { message(v, timestamp, &mut session); } else { loss(&mut session, "malformed message omitted"); },
                Some("custom_message") if entry.get("excludeFromContext").and_then(Value::as_bool) != Some(true) => {
                    loss(&mut session, "custom message metadata omitted");
                    let b = blocks(entry.get("content"), &mut session);
                    if !b.is_empty() { session.messages.push(Message { role: Role::System, blocks: b, timestamp }); }
                },
                Some("reset_boundary") => { session.messages.clear(); loss(&mut session, "messages before reset boundary omitted"); },
                Some("compaction") | Some("branch_summary") => {
                    loss(&mut session, "OMP summary and compaction semantics cannot be reproduced exactly");
                    if let Some(text) = string(entry, "summary") { session.messages.push(Message { role: Role::System, blocks: vec![Block::Text { text: text.into() }], timestamp }); }
                },
                _ => loss(&mut session, "non-message journal entries and settings omitted"),
            }
        }
        let mut calls = HashSet::new();
        let mut results = HashSet::new();
        for msg in &session.messages { for block in &msg.blocks { match block {
            Block::ToolCall { id, .. } => { calls.insert(id.clone()); },
            Block::ToolResult { call_id, .. } => { results.insert(call_id.clone()); },
            _ => {},
        } } }
        session.pending.open_tool_calls = calls.difference(&results).cloned().collect();
        session.pending.open_tool_calls.sort();
        Ok(session)
    }
    fn write(&self, _session: &Session, _opts: &WriteOpts) -> Result<WriteOutcome> { bail!("OMP is a read-only source") }
}
