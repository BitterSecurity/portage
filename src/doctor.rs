use serde_json::{json, Value};
use std::path::{Path, PathBuf};

fn executable(path: &Path) -> bool {
    let Ok(metadata) = path.metadata() else { return false };
    if !metadata.is_file() { return false; }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    { true }
}

fn candidates() -> Vec<String> {
    #[cfg(windows)]
    {
        // Windows' default executable extensions apply when PATHEXT is absent.
        let extensions = std::env::var_os("PATHEXT")
            .unwrap_or_else(|| ".COM;.EXE;.BAT;.CMD".into());
        extensions.to_string_lossy().split(';')
            .filter(|ext| ext.starts_with('.') && !ext.contains(['/', '\\']))
            .map(|ext| format!("portage{ext}"))
            .collect()
    }
    #[cfg(not(windows))]
    { vec!["portage".into()] }
}

pub fn report() -> (Value, bool) {
    let current = std::env::current_exe().ok().and_then(|p| p.canonicalize().ok());
    let self_status = if current.as_ref().is_some_and(|p| executable(p)) { "pass" } else { "fail" };
    let path = std::env::var_os("PATH");
    let directories: Vec<PathBuf> = path.as_ref().filter(|p| !p.is_empty())
        .map(|p| std::env::split_paths(p).collect()).unwrap_or_default();
    // An empty entry denotes the current directory on Unix. Never print it or any path.
    let normalized: Vec<PathBuf> = directories.iter().map(|p| {
        let p = if p.as_os_str().is_empty() { Path::new(".") } else { p.as_path() };
        p.canonicalize().unwrap_or_else(|_| p.to_path_buf())
    }).collect();
    let duplicate = normalized.iter().enumerate().any(|(i, p)| normalized[..i].contains(p));
    let names = candidates();
    let selected = normalized.iter().flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .find(|candidate| executable(candidate));
    let path_status = if path.is_none() || directories.is_empty() || selected.is_none() {
        "warn"
    } else if selected.as_ref().and_then(|p| p.canonicalize().ok()) != current || duplicate {
        "warn"
    } else { "pass" };
    // In-memory SQLite only: no database files, directories, or session reads.
    let sqlite_status = match rusqlite::Connection::open_in_memory()
        .and_then(|db| db.query_row("SELECT 1", [], |row| row.get::<_, i64>(0))) {
        Ok(1) => "pass",
        _ => "fail",
    };
    let checks = vec![
        json!({"id":"running-binary", "status":self_status}),
        json!({"id":"path-selection", "status":path_status,
            "path_present":path.is_some(), "binary_found":selected.is_some(), "duplicate_entries":duplicate}),
        json!({"id":"sqlite-memory", "status":sqlite_status}),
    ];
    let status = if self_status == "fail" || sqlite_status == "fail" { "fail" }
        else if path_status == "warn" { "warn" } else { "pass" };
    (json!({"schema_version":1, "status":status, "package":"portage",
        "version":env!("CARGO_PKG_VERSION"), "os":std::env::consts::OS,
        "architecture":std::env::consts::ARCH, "sqlite_version":rusqlite::version(),
        "checks":checks}), status != "fail")
}
