use portage::{adapters::by_name_with_root, convert::{self, ConvertOpts, Mode}, harness::WriteOpts};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};
use tempfile::TempDir;

fn compare(args: &[&str]) -> (i32, Value, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_portage")).arg("integrity").args(args).output().unwrap();
    assert!(output.stderr.is_empty());
    let text = String::from_utf8(output.stdout).unwrap();
    (output.status.code().unwrap(), serde_json::from_str(&text).unwrap(), text)
}

fn write_fixture(path: &Path, messages: Value) {
    fs::write(path, json!({"sessionId":"PRIVATE_ID", "cwd":"/PRIVATE_PATH", "messages": messages}).to_string()).unwrap();
}

#[test]
fn replay_readback_and_changes_are_reported_without_disclosure() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("PRIVATE_SOURCE.json");
    write_fixture(&source, json!([
        {"role":"user","parts":[{"text":"PRIVATE_MESSAGE"}]},
        {"role":"model","parts":[{"functionCall":{"id":"PRIVATE_ID","name":"PRIVATE_TOOL","args":{"secret":"PRIVATE_SECRET"}}}]}
    ]));
    let adapter = by_name_with_root("qwen", Some(dir.path().to_owned())).unwrap();
    let opts = ConvertOpts { mode: Mode::Replay, tail: 8, write: WriteOpts { handshake: false, cwd_override: None, force: false } };
    let (outcome, _) = convert::run(adapter.as_ref(), adapter.as_ref(), source.to_str().unwrap(), &opts).unwrap();
    let target = &outcome.artifacts[0];
    let before_source = fs::read(&source).unwrap();
    let before_target = fs::read(target).unwrap();
    let args = [source.to_str().unwrap(), target.to_str().unwrap(), "--from", "qwen", "--to", "qwen", "--mode", "replay"];
    let (code, report, text) = compare(&args);
    assert_eq!(code, 0);
    assert_eq!(report["status"], "ok");
    assert_eq!(report["original"]["messages"], 2);
    assert_eq!(report["original"]["tool_calls"], 1);
    assert_eq!(report["comparison"]["role_order_equal"], true);
    assert_eq!(report["comparison"]["content_equal"], true);
    assert_eq!(report["limitations"]["native_resume"], "untested");
    assert!(!text.contains("PRIVATE_") && !text.contains(source.to_str().unwrap()) && !text.contains(target.to_str().unwrap()));
    assert_eq!(fs::read(&source).unwrap(), before_source);
    assert_eq!(fs::read(target).unwrap(), before_target);

    write_fixture(target, json!([
        {"role":"model","parts":[{"text":"PRIVATE_CHANGED"}]},
        {"role":"user","parts":[{"text":"extra"}]},
        {"role":"user","parts":[{"text":"another"}]}
    ]));
    let (code, report, _) = compare(&args);
    assert_eq!(code, 0);
    assert_eq!(report["comparison"]["role_mismatches"], 2);
    assert_eq!(report["comparison"]["content_mismatches"], 2);
    assert_eq!(report["comparison"]["unpaired_converted_messages"], 1);
    assert_eq!(report["comparison"]["role_order_equal"], false);
    assert_eq!(report["comparison"]["content_equal"], false);
}

#[test]
fn content_and_ids_are_distinguished_without_exposing_them() {
    let dir = TempDir::new().unwrap();
    let a = dir.path().join("a.json");
    let b = dir.path().join("b.json");
    write_fixture(&a, json!([{"role":"model","parts":[
        {"functionCall":{"id":"first","name":"tool","args":{"value":1}}}
    ]}]));
    write_fixture(&b, json!([{"role":"model","parts":[
        {"functionCall":{"id":"second","name":"tool","args":{"value":1}}}
    ]}]));
    let args = [a.to_str().unwrap(), b.to_str().unwrap(), "--from", "qwen", "--to", "qwen"];
    let (_, report, _) = compare(&args);
    assert_eq!(report["mode_claimed"], "unknown");
    assert_eq!(report["comparison"]["content_equal"], true);
    write_fixture(&b, json!([{"role":"model","parts":[
        {"functionCall":{"id":"second","name":"tool","args":{"value":2}}}
    ]}]));
    let (_, report, _) = compare(&args);
    assert_eq!(report["comparison"]["role_order_equal"], true);
    assert_eq!(report["comparison"]["content_equal"], false);
    assert_eq!(report["comparison"]["content_mismatches"], 1);
}

#[test]
fn failures_are_sanitized_and_opencode_does_not_create_a_database() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("PRIVATE_FILE");
    write_fixture(&path, json!([]));
    let p = path.to_str().unwrap();
    for (args, expected, code) in [
        (vec![p, p, "--from", "PRIVATE_BAD", "--to", "qwen"], "unsupported_source", 1),
        (vec![p, p, "--from", "qwen", "--to", "opencode"], "unsupported_target", 1),
        (vec!["PRIVATE_MISSING", p, "--from", "qwen", "--to", "qwen"], "source_error", 1),
        (vec![p, "PRIVATE_MISSING", "--from", "qwen", "--to", "qwen"], "target_error", 1),
        (vec![p, p, "--from", "qwen", "--to", "qwen", "--mode", "PRIVATE_MODE"], "invalid_arguments", 2),
        (vec![p, "--from", "qwen", "--unknown", "PRIVATE_ARG"], "invalid_arguments", 2),
    ] {
        let (actual, report, text) = compare(&args);
        assert_eq!(actual, code);
        assert_eq!(report["status"], expected);
        assert_eq!(report.as_object().unwrap().len(), 2);
        assert!(!text.contains("PRIVATE_") && !text.contains(p));
    }
    let db = dir.path().join("missing.db");
    let output = Command::new(env!("CARGO_BIN_EXE_portage")).args(["integrity", p, p, "--from", "opencode", "--to", "qwen"]).env("PORTAGE_OPENCODE_DB", &db).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(!db.exists());
}
