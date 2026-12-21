#[cfg(any(target_os = "linux", target_os = "macos"))]
mod supported {
    use serde_json::Value;
    use std::{
        fs,
        os::unix::fs::{symlink, PermissionsExt},
        path::Path,
        process::Command,
    };
    use tempfile::TempDir;

    fn run(args: &[&str]) -> (i32, Value, String) {
        let output = Command::new(env!("CARGO_BIN_EXE_portage"))
            .arg("history")
            .args(args)
            .output()
            .unwrap();
        assert!(output.stderr.is_empty());
        let text = String::from_utf8(output.stdout).unwrap();
        (
            output.status.code().unwrap(),
            serde_json::from_str(&text).unwrap(),
            text,
        )
    }
    fn s(path: &Path) -> &str {
        path.to_str().unwrap()
    }

    #[test]
    fn snapshot_list_restore_and_tamper_are_private() {
        // On macOS the system temporary directory may be under the /var symlink.
        let temp = TempDir::new().unwrap();
        let d = temp.path().canonicalize().unwrap();
        let store = d.as_path().join("private-store");
        let source = d.as_path().join("secret-source");
        let target = d.as_path().join("restored");
        let data = b"synthetic PRIVATE_CONVERSATION\n";
        fs::write(&source, data).unwrap();
        let (code, report, text) = run(&["backup", "--store", s(&store), s(&source)]);
        assert_eq!(code, 0);
        assert!(!text.contains("PRIVATE_CONVERSATION") && !text.contains(s(&source)));
        let id = report["id"].as_str().unwrap();
        assert_eq!(
            fs::metadata(&store).unwrap().permissions().mode() & 0o777,
            0o700
        );
        let snapshot = store.join(id);
        assert_eq!(
            fs::metadata(&snapshot).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let (_, list, _) = run(&["list", "--store", s(&store)]);
        assert_eq!(list["ids"], serde_json::json!([id]));
        assert_eq!(run(&["restore", "--store", s(&store), id, s(&target)]).0, 0);
        assert_eq!(fs::read(&target).unwrap(), data);
        assert_eq!(
            fs::metadata(&target).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_ne!(run(&["restore", "--store", s(&store), id, s(&target)]).0, 0);
        assert_eq!(fs::read(&target).unwrap(), data);
        let mut bytes = fs::read(&snapshot).unwrap();
        *bytes.last_mut().unwrap() ^= 1;
        fs::write(&snapshot, bytes).unwrap();
        let bad_target = d.as_path().join("bad-target");
        assert_ne!(
            run(&["restore", "--store", s(&store), id, s(&bad_target)]).0,
            0
        );
        assert!(!bad_target.exists());
    }

    #[test]
    fn rejects_links_unsafe_stores_and_traversal_without_disclosure() {
        // On macOS the system temporary directory may be under the /var symlink.
        let temp = TempDir::new().unwrap();
        let d = temp.path().canonicalize().unwrap();
        let source = d.as_path().join("source");
        fs::write(&source, b"synthetic").unwrap();
        let link = d.as_path().join("link");
        symlink(&source, &link).unwrap();
        let store = d.as_path().join("store");
        assert_ne!(run(&["backup", "--store", s(&store), s(&link)]).0, 0);
        assert!(!store.exists());
        let hard = d.as_path().join("hard");
        fs::hard_link(&source, &hard).unwrap();
        assert_ne!(run(&["backup", "--store", s(&store), s(&source)]).0, 0);
        fs::remove_file(hard).unwrap();
        fs::create_dir(&store).unwrap();
        fs::set_permissions(&store, fs::Permissions::from_mode(0o755)).unwrap();
        assert_ne!(run(&["backup", "--store", s(&store), s(&source)]).0, 0);
        fs::set_permissions(&store, fs::Permissions::from_mode(0o700)).unwrap();
        let (_, value, _) = run(&["backup", "--store", s(&store), s(&source)]);
        let id = value["id"].as_str().unwrap();
        let snapshot = store.join(id);
        let snapshot_hard = d.as_path().join("snapshot-hard");
        fs::hard_link(&snapshot, &snapshot_hard).unwrap();
        assert_ne!(
            run(&[
                "restore",
                "--store",
                s(&store),
                id,
                s(&d.as_path().join("hard-recovery"))
            ])
            .0,
            0
        );
        fs::remove_file(snapshot_hard).unwrap();
        fs::set_permissions(&snapshot, fs::Permissions::from_mode(0o644)).unwrap();
        assert_ne!(
            run(&[
                "restore",
                "--store",
                s(&store),
                id,
                s(&d.as_path().join("public-recovery"))
            ])
            .0,
            0
        );
        fs::set_permissions(&snapshot, fs::Permissions::from_mode(0o600)).unwrap();
        let linked_store = d.as_path().join("linked-store");
        symlink(&store, &linked_store).unwrap();
        assert_ne!(run(&["list", "--store", s(&linked_store)]).0, 0);
        let linked_parent = d.as_path().join("linked-parent");
        symlink(d.as_path(), &linked_parent).unwrap();
        assert_ne!(
            run(&[
                "backup",
                "--store",
                s(&store),
                s(&linked_parent.join("source"))
            ])
            .0,
            0
        );
        let destination = d.as_path().join("dest");
        symlink(&source, &destination).unwrap();
        assert_ne!(
            run(&["restore", "--store", s(&store), id, s(&destination)]).0,
            0
        );
        assert_eq!(fs::read(&source).unwrap(), b"synthetic");
        let traversal = format!("{}/../source", d.as_path().display());
        assert_ne!(run(&["backup", "--store", s(&store), &traversal]).0, 0);
        let (_, _, output) = run(&[
            "restore",
            "--store",
            s(&store),
            "PRIVATE_BAD_ID",
            s(&destination),
        ]);
        assert!(!output.contains("PRIVATE_BAD_ID"));
        let (_, _, output) = run(&["PRIVATE_INVALID_ARGUMENT"]);
        assert!(!output.contains("PRIVATE_INVALID_ARGUMENT"));
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
#[test]
fn reports_unsupported_platform() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_portage"))
        .args(["history", "list", "--store", "unused"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()["status"],
        "unsupported_os"
    );
    assert!(output.stderr.is_empty());
}
