use portage::adapters::by_name_with_root;
use portage::ir::{Block, Role};
use serde_json::{json, Value};
use std::fs;
use std::process::Command;
use tempfile::TempDir;

fn fixture(entries: &[Value]) -> (TempDir, String) {
    let dir = TempDir::new().unwrap();
    let folder = dir.path().join(".omp/agent/sessions/project");
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join("session.jsonl");
    let mut lines = vec![json!({"type":"title","v":1,"title":"Current"}), json!({"type":"session","version":3,"id":"sid","cwd":"/tmp","title":"Old"})];
    lines.extend_from_slice(entries);
    fs::write(&path, lines.iter().map(Value::to_string).collect::<Vec<_>>().join("\n") + "\n").unwrap();
    (dir, path.to_string_lossy().into_owned())
}
fn entry(id: &str, parent: Option<&str>, text: &str) -> Value {
    json!({"type":"message","id":id,"parentId":parent,"message":{"role":"user","content":text}})
}
fn read(dir: &TempDir, path: &str) -> portage::ir::Session {
    by_name_with_root("omp", Some(dir.path().to_owned())).unwrap().read(path).unwrap()
}
fn texts(s: &portage::ir::Session) -> Vec<String> { s.messages.iter().map(portage::ir::Session::text_of).collect() }

#[test]
fn active_path_and_fallback_do_not_leak_siblings() {
    let root = entry("a", None, "root");
    let left = entry("b", Some("a"), "left");
    let right = entry("c", Some("a"), "right");
    let mut background = entry("d", Some("c"), "background");
    background["activeLeafId"] = json!("b");
    let (dir, path) = fixture(&[root.clone(), left.clone(), right.clone(), background.clone()]);
    assert_eq!(texts(&read(&dir, &path)), ["root", "left"]);
    background["activeLeafId"] = json!("missing");
    let (dir, path) = fixture(&[root.clone(), left.clone(), right, background.clone()]);
    assert_eq!(texts(&read(&dir, &path)), ["root", "right"]);
    background["activeLeafId"] = Value::Null;
    let (dir, path) = fixture(&[root, left, background]);
    assert!(read(&dir, &path).messages.is_empty());
}

#[test]
fn rejects_bad_chains_and_duplicates() {
    for entries in [vec![entry("a", Some("missing"), "x")], vec![entry("a", Some("b"), "x"), entry("b", Some("a"), "y")], vec![entry("a", None, "x"), entry("a", None, "y")]] {
        let (dir, path) = fixture(&entries);
        assert!(by_name_with_root("omp", Some(dir.path().to_owned())).unwrap().read(&path).is_err());
    }
}

#[test]
fn message_shapes_discovery_and_cli_inspect() {
    let entries = vec![
        entry("a", None, "hello"),
        json!({"type":"message","id":"b","parentId":"a","message":{"role":"assistant","model":"m","content":[{"type":"thinking","thinking":"reason","thinkingSignature":"sig"},{"type":"toolCall","id":"call","name":"read","arguments":{"path":"a"}},{"type":"image","data":"blob:sha256:abc"}]}}),
        json!({"type":"message","id":"c","parentId":"b","message":{"role":"toolResult","toolCallId":"call","toolName":"read","content":[{"type":"text","text":"done"}],"isError":true}}),
        json!({"type":"custom_message","id":"d","parentId":"c","content":"policy"}),
    ];
    let (dir, path) = fixture(&entries);
    let adapter = by_name_with_root("omp", Some(dir.path().to_owned())).unwrap();
    assert!(!adapter.can_write());
    assert_eq!(adapter.list().unwrap()[0].title.as_deref(), Some("Current"));
    let s = adapter.read(&path).unwrap();
    assert_eq!(s.messages.len(), 4);
    assert_eq!(s.messages[3].role, Role::System);
    assert!(matches!(&s.messages[1].blocks[1], Block::ToolCall { id, .. } if id == "call"));
    assert!(matches!(&s.messages[2].blocks[0], Block::ToolResult { call_id, is_error: true, .. } if call_id == "call"));
    assert!(s.pending.open_tool_calls.is_empty());
    assert!(s.losses.iter().any(|x| x.contains("images")));
    let target = by_name_with_root("qwen", Some(dir.path().to_owned())).unwrap();
    let (_, report) = portage::convert::run(adapter.as_ref(), target.as_ref(), &path, &portage::convert::ConvertOpts::default()).unwrap();
    assert!(report.notes.iter().any(|x| x.contains("images")));
    let output = Command::new(env!("CARGO_BIN_EXE_portage")).args(["inspect", &path, "--from", "omp", "--format", "json"]).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let parsed: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(parsed["messages"], 4);
    assert_eq!(parsed["blocks"]["tool_calls"], 1);
    assert!(parsed["losses"].as_array().unwrap().iter().any(|x| x.as_str().unwrap().contains("images")));
}

#[test]
fn live_tail_and_reset_are_handled() {
    let (dir, path) = fixture(&[entry("a", None, "old"), json!({"type":"reset_boundary","id":"b","parentId":"a"}), entry("c", Some("b"), "new")]);
    use std::io::Write;
    write!(fs::OpenOptions::new().append(true).open(&path).unwrap(), "{{\"type\":").unwrap();
    let s = read(&dir, &path);
    assert_eq!(texts(&s), ["new"]);
    assert!(s.losses.iter().any(|x| x.contains("malformed JSON")));
}

#[test]
fn diagnose_reports_counts_without_session_data() {
    let secret = "PRIVATE_DIAGNOSTIC_SENTINEL";
    let entries = vec![
        entry("a", None, secret),
        json!({"type":"message","id":"b","parentId":"a","timestamp":secret,"message":{"role":"assistant","content":[
            {"type":"toolCall","id":"matched","name":secret,"arguments":{"secret":secret}},
            {"type":"toolCall","id":"matched","name":secret,"arguments":secret},
            {"type":"image","data":secret}
        ]}}),
        json!({"type":"message","id":"c","parentId":"b","message":{"role":"toolResult","toolCallId":"matched","content":secret,"isError":true}}),
        json!({"type":"message","id":"d","parentId":"c","message":{"role":"toolResult","toolCallId":secret,"content":secret}}),
    ];
    let (_dir, path) = fixture(&entries);
    for format in ["json", "toon", "text"] {
        let output = Command::new(env!("CARGO_BIN_EXE_portage"))
            .args(["diagnose", &path, "--from", "omp", "--format", format]).output().unwrap();
        assert!(output.status.success());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains(secret) && !stdout.contains(&path));
        assert!(output.stderr.is_empty());
        if format == "json" {
            let report: Value = serde_json::from_str(&stdout).unwrap();
            assert_eq!(report["schema_version"], 1);
            assert_eq!(report["status"], "ok");
            assert_eq!(report["messages"], 4);
            assert_eq!(report["tool_calls"], 2);
            assert_eq!(report["tool_results"], 2);
            assert_eq!(report["failed_tool_results"], 1);
            assert_eq!(report["unmatched_tool_calls"], 1);
            assert_eq!(report["unmatched_tool_results"], 1);
            assert_eq!(report["lossy_input"], true);
            assert_eq!(report["media_present"], true);
        }
    }
}

#[test]
fn diagnose_other_adapter_and_no_database_creation() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("session.json");
    fs::write(&path, json!({"messages":[{"role":"model","parts":[
        {"functionCall":{"name":"secret"}}, {"functionResponse":{"response":"secret"}}
    ]}]}).to_string()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_portage"))
        .args(["diagnose", path.to_str().unwrap(), "--from", "qwen", "--format", "json"])
        .output().unwrap();
    assert!(output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["media_present"].is_null());
    assert_eq!(report["unmatched_tool_calls"], 1);
    assert_eq!(report["unmatched_tool_results"], 1);
    assert!(!String::from_utf8_lossy(&output.stdout).contains("secret"));

    let db = dir.path().join("missing.db");
    let output = Command::new(env!("CARGO_BIN_EXE_portage"))
        .args(["diagnose", "secret", "--from", "opencode", "--format", "json"])
        .env("PORTAGE_OPENCODE_DB", &db).output().unwrap();
    assert!(!output.status.success());
    assert!(!db.exists());
    assert_eq!(serde_json::from_slice::<Value>(&output.stdout).unwrap()["status"], "unsupported_source");
    assert!(output.stderr.is_empty());
}

#[test]
fn diagnose_help_is_available_without_echoing_environment_or_input() {
    for flag in ["-h", "--help"] {
        let output = Command::new(env!("CARGO_BIN_EXE_portage"))
            .args(["diagnose", "PRIVATE_SESSION_NAME", flag])
            .env("PORTAGE_FORMAT", "PRIVATE_ENV_VALUE")
            .output().unwrap();
        assert!(output.status.success());
        let help = String::from_utf8(output.stdout).unwrap();
        assert!(help.contains("--from") && help.contains("--format"));
        assert!(!help.contains("PRIVATE_"));
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn diagnose_errors_are_sanitized_on_stdout() {
    let secret = "PRIVATE_DIAGNOSTIC_SENTINEL";
    let (_dir, path) = fixture(&[entry(secret, Some(secret), secret)]);
    for (args, status, code) in [
        (vec!["diagnose", &path, "--from", "omp", "--format", "json"], "source_error", 1),
        (vec!["diagnose", secret, "--from", "omp", "--format", "json"], "source_error", 1),
        (vec!["diagnose", &path, "--from", secret, "--format", "json"], "unsupported_source", 1),
        (vec!["diagnose", &path, "--from", "omp", "--format", secret], "invalid_arguments", 2),
        (vec!["diagnose", &path, "--from", "omp", "--format", "json", "--unknown", secret], "invalid_arguments", 2),
        (vec!["diagnose", secret, "--format", "json"], "invalid_arguments", 2),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_portage")).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(code));
        assert!(output.stderr.is_empty());
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert!(!stdout.contains(secret) && !stdout.contains(&path));
        let report: Value = serde_json::from_str(&stdout).unwrap();
        assert_eq!(report["schema_version"], 1);
        assert_eq!(report["status"], status);
        assert_eq!(report.as_object().unwrap().len(), 2);
    }
}
