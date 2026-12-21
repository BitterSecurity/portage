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
    fn rejects_corrupt_and_linked_snapshots_before_creating_destination() {
        let temp = TempDir::new().unwrap();
        let d = temp.path().canonicalize().unwrap();
        let store = d.join("store");
        let source = d.join("source");
        fs::write(&source, b"synthetic").unwrap();

        let (_, report, _) = run(&["backup", "--store", s(&store), s(&source)]);
        let id = report["id"].as_str().unwrap();
        let snapshot = store.join(id);
        let original = fs::read(&snapshot).unwrap();
        let mut wrong_magic = original.clone();
        wrong_magic[0] ^= 1;

        for bytes in [
            &original[..0],
            &original[..original.len() - 1],
            wrong_magic.as_slice(),
        ] {
            fs::write(&snapshot, bytes).unwrap();
            let destination = d.join("recovery");
            assert_ne!(
                run(&["restore", "--store", s(&store), id, s(&destination)]).0,
                0
            );
            assert!(!destination.exists());
        }

        fs::remove_file(&snapshot).unwrap();
        symlink(&source, &snapshot).unwrap();
        let destination = d.join("linked-recovery");
        assert_ne!(
            run(&["restore", "--store", s(&store), id, s(&destination)]).0,
            0
        );
        assert!(!destination.exists());
        assert_eq!(fs::read(&source).unwrap(), b"synthetic");
    }

    #[test]
    fn rejects_unsafe_store_permissions_for_list_and_restore() {
        let temp = TempDir::new().unwrap();
        let d = temp.path().canonicalize().unwrap();
        let store = d.join("store");
        let source = d.join("source");
        fs::write(&source, b"synthetic").unwrap();
        let (_, report, _) = run(&["backup", "--store", s(&store), s(&source)]);
        let id = report["id"].as_str().unwrap();
        fs::set_permissions(&store, fs::Permissions::from_mode(0o755)).unwrap();

        assert_ne!(run(&["list", "--store", s(&store)]).0, 0);
        let destination = d.join("recovery");
        assert_ne!(
            run(&["restore", "--store", s(&store), id, s(&destination)]).0,
            0
        );
        assert!(!destination.exists());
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

#[cfg(windows)]
#[test]
fn windows_private_roundtrip_and_unsafe_paths() {
    use std::{fs, path::Path, process::Command};
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let store = root.join("private store");
    let src = root.join("source");
    let dest = root.join("restored");
    fs::write(&src, b"synthetic PRIVATE_CONVERSATION").unwrap();
    let run = |verb: &str, dir: &Path, id: Option<&str>, path: Option<&Path>| {
        let output = Command::new(env!("CARGO_BIN_EXE_portage"))
            .args(["history", verb, "--store"])
            .arg(dir)
            .args(id)
            .args(path)
            .output()
            .unwrap();
        assert!(output.stderr.is_empty());
        let text = String::from_utf8(output.stdout).unwrap();
        assert!(!text.contains("PRIVATE_CONVERSATION") && !text.contains("private store"));
        let report: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(output.status.success(), report["status"] == "ok");
        report
    };
    let backup = run("backup", &store, None, Some(&src));
    let id = backup["id"].as_str().expect("backup failed");
    assert_eq!(
        run("list", &store, None, None)["ids"],
        serde_json::json!([id])
    );
    assert_eq!(
        run("restore", &store, Some(id), Some(&dest))["status"],
        "ok"
    );
    assert_eq!(fs::read(&dest).unwrap(), fs::read(&src).unwrap());
    assert_eq!(
        run("restore", &store, Some(id), Some(&dest))["status"],
        "history_error"
    );
    assert_eq!(run("list", root, None, None)["status"], "history_error");
    let link = root.join("junction");
    assert!(Command::new("cmd")
        .args(["/D", "/C", "mklink", "/J"])
        .arg(&link)
        .arg(&store)
        .status()
        .unwrap()
        .success());
    assert_eq!(run("list", &link, None, None)["status"], "history_error");
    assert_eq!(
        run("backup", &store, None, Some(&link.join(id)))["status"],
        "history_error"
    );
    assert_eq!(
        run("backup", &store, None, Some(&root.join("source:stream")))["status"],
        "history_error"
    );
    assert_eq!(
        run(
            "backup",
            &store,
            None,
            Some(&store.join("..").join("source"))
        )["status"],
        "history_error"
    );
    let copy = root.join("copy");
    let linked = root.join("linked");
    let snapshot = store.join(id);
    fs::hard_link(&snapshot, &linked).unwrap();
    assert_eq!(
        run("restore", &store, Some(id), Some(&copy))["status"],
        "history_error"
    );
    fs::remove_file(linked).unwrap();
    fs::write(&snapshot, b"corrupt").unwrap();
    assert_eq!(
        run("restore", &store, Some(id), Some(&copy))["status"],
        "history_error"
    );
    assert!(!copy.exists());
    assert!(Command::new("icacls")
        .arg(&store)
        .args(["/grant", "*S-1-1-0:(R)"])
        .status()
        .unwrap()
        .success());
    assert_eq!(run("list", &store, None, None)["status"], "history_error");
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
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
