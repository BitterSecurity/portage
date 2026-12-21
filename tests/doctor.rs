use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn run(path: Option<&std::ffi::OsStr>) -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_portage"));
    command.arg("doctor").env_remove("PATH").env("PATHEXT", ".COM;.EXE;.BAT;.CMD");
    if let Some(path) = path { command.env("PATH", path); }
    let output = command.output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn check<'a>(report: &'a Value, id: &str) -> &'a Value {
    report["checks"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()
}

#[test]
fn invalid_arguments_do_not_echo_input() {
    let output = Command::new(env!("CARGO_BIN_EXE_portage"))
        .args(["doctor", "private-value"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(report["status"], "fail");
    assert_eq!(check(&report, "invalid-arguments")["status"], "fail");
    assert!(!report.to_string().contains("private-value"));
}

#[test]
fn missing_path_is_sanitized_warning() {
    let report = run(None);
    assert_eq!(report["schema_version"], 1);
    assert_eq!(report["status"], "warn");
    assert_eq!(check(&report, "path-selection")["path_present"], false);
    assert_eq!(check(&report, "running-binary")["status"], "pass");
    assert_eq!(check(&report, "sqlite-memory")["status"], "pass");
    assert!(!report.to_string().contains(env!("CARGO_BIN_EXE_portage")));
}

#[test]
fn path_selection_and_duplicates_are_reported_without_paths() {
    let executable = Path::new(env!("CARGO_BIN_EXE_portage"));
    let bin_dir = executable.parent().unwrap();
    let path = std::env::join_paths([bin_dir]).unwrap();
    let report = run(Some(&path));
    assert_eq!(report["status"], "pass");
    assert_eq!(check(&report, "path-selection")["binary_found"], true);
    let duplicate = std::env::join_paths([bin_dir, bin_dir]).unwrap();
    let report = run(Some(&duplicate));
    assert_eq!(report["status"], "warn");
    assert_eq!(check(&report, "path-selection")["duplicate_entries"], true);
}

#[test]
fn earlier_binary_in_path_with_spaces_is_not_executed_or_disclosed() {
    let temp = tempfile::Builder::new().prefix("private path ").tempdir().unwrap();
    let fake = temp.path().join(if cfg!(windows) { "portage.exe" } else { "portage" });
    std::fs::write(&fake, b"not a program").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let executable = Path::new(env!("CARGO_BIN_EXE_portage"));
    let path = std::env::join_paths([temp.path(), executable.parent().unwrap()]).unwrap();
    let report = run(Some(&path));
    assert_eq!(report["status"], "warn");
    assert_eq!(check(&report, "path-selection")["binary_found"], true);
    assert!(!report.to_string().contains("private path"));
}
