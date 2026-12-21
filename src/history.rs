//! Explicit, local file snapshots. No harness discovery or credential handling.
use serde_json::{json, Value};
use std::path::Path;

#[cfg(any(target_os = "linux", target_os = "macos", windows))]
mod snapshot {
    use sha2::{Digest, Sha256};
    use std::io::{self, Read, Write};

    const MAGIC: &[u8] = b"PORTAGE-HISTORY-1\n";
    pub(super) fn invalid() -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, "invalid or unsafe file")
    }
    pub(super) fn valid_id(id: &str) -> bool {
        uuid::Uuid::parse_str(id).is_ok_and(|u| u.to_string() == id)
    }
    pub(super) fn read(mut file: impl Read) -> io::Result<Vec<u8>> {
        let mut header = [0; MAGIC.len() + 32];
        file.read_exact(&mut header)?;
        if &header[..MAGIC.len()] != MAGIC {
            return Err(invalid());
        }
        let mut data = Vec::new();
        file.read_to_end(&mut data)?;
        if Sha256::digest(&data).as_slice() != &header[MAGIC.len()..] {
            return Err(invalid());
        }
        Ok(data)
    }
    pub(super) fn write(mut out: impl Write, data: &[u8]) -> io::Result<()> {
        out.write_all(MAGIC)?;
        out.write_all(&Sha256::digest(data))?;
        out.write_all(data)
    }
}

#[cfg(windows)]
#[path = "history_windows.rs"]
mod platform;

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod platform {
    use super::{
        snapshot::{self, invalid, valid_id},
        *,
    };
    use std::{
        ffi::{CStr, CString, OsStr},
        fs::File,
        io::{self, Read, Write},
        os::{
            fd::{AsRawFd, FromRawFd, RawFd},
            unix::{ffi::OsStrExt, fs::MetadataExt},
        },
        path::Component,
    };

    type R<T> = io::Result<T>;
    fn c(s: &OsStr) -> R<CString> {
        CString::new(s.as_bytes()).map_err(|_| invalid())
    }
    fn openat(dir: RawFd, name: &OsStr, flags: i32, mode: u32) -> R<File> {
        let name = c(name)?;
        // Variadic arguments must use C integer promotion even where mode_t is u16.
        let fd = unsafe {
            libc::openat(
                dir,
                name.as_ptr(),
                flags | libc::O_CLOEXEC | libc::O_NOFOLLOW,
                mode as libc::c_uint,
            )
        };
        if fd < 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(unsafe { File::from_raw_fd(fd) })
        }
    }
    fn parent(path: &Path) -> R<(File, &OsStr)> {
        let mut parts = path.components().peekable();
        let absolute = matches!(parts.peek(), Some(Component::RootDir));
        let start = if absolute { "/" } else { "." };
        let fd = unsafe {
            libc::open(
                c(OsStr::new(start))?.as_ptr(),
                libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC,
            )
        };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let mut dir = unsafe { File::from_raw_fd(fd) };
        let mut names = Vec::new();
        for part in parts {
            match part {
                Component::RootDir | Component::CurDir => {}
                Component::Normal(name) => names.push(name),
                _ => return Err(invalid()),
            }
        }
        let name = names.pop().ok_or_else(invalid)?;
        for part in names {
            dir = openat(dir.as_raw_fd(), part, libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
        }
        Ok((dir, name))
    }
    fn store(path: &Path, create: bool) -> R<File> {
        let (dir, name) = parent(path)?;
        if create {
            let name_c = c(name)?;
            let result = unsafe { libc::mkdirat(dir.as_raw_fd(), name_c.as_ptr(), 0o700) };
            if result < 0 && io::Error::last_os_error().kind() != io::ErrorKind::AlreadyExists {
                return Err(io::Error::last_os_error());
            }
        }
        let dir = openat(dir.as_raw_fd(), name, libc::O_RDONLY | libc::O_DIRECTORY, 0)?;
        let m = dir.metadata()?;
        if m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0 {
            return Err(invalid());
        }
        Ok(dir)
    }
    fn check_file(file: &File, private: bool) -> R<()> {
        let m = file.metadata()?;
        if !m.is_file()
            || m.nlink() != 1
            || (private && (m.uid() != unsafe { libc::geteuid() } || m.mode() & 0o077 != 0))
        {
            return Err(invalid());
        }
        Ok(())
    }
    fn unlink(dir: &File, name: &OsStr) {
        if let Ok(name) = c(name) {
            unsafe {
                libc::unlinkat(dir.as_raw_fd(), name.as_ptr(), 0);
            }
        }
    }
    fn read_snapshot(dir: &File, id: &str) -> R<Vec<u8>> {
        if !valid_id(id) {
            return Err(invalid());
        }
        let file = openat(
            dir.as_raw_fd(),
            OsStr::new(id),
            libc::O_RDONLY | libc::O_NONBLOCK,
            0,
        )?;
        check_file(&file, true)?;
        snapshot::read(file)
    }
    pub fn backup(store_path: &Path, source: &Path) -> R<String> {
        let (parent, name) = parent(source)?;
        let mut source = openat(
            parent.as_raw_fd(),
            name,
            libc::O_RDONLY | libc::O_NONBLOCK,
            0,
        )?;
        check_file(&source, false)?;
        let mut data = Vec::new();
        source.read_to_end(&mut data)?;
        let dir = store(store_path, true)?;
        let id = uuid::Uuid::new_v4().to_string();
        let name = OsStr::new(&id);
        let mut out = openat(
            dir.as_raw_fd(),
            name,
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            0o600,
        )?;
        let result = (|| {
            snapshot::write(&mut out, &data)?;
            out.sync_all()
        })();
        if result.is_err() {
            unlink(&dir, name);
        }
        result?;
        Ok(id)
    }
    pub fn restore(store_path: &Path, id: &str, destination: &Path) -> R<()> {
        let dir = store(store_path, false)?;
        let data = read_snapshot(&dir, id)?;
        let (parent, name) = parent(destination)?;
        let mut out = openat(
            parent.as_raw_fd(),
            name,
            libc::O_WRONLY | libc::O_CREAT | libc::O_EXCL,
            0o600,
        )?;
        out.write_all(&data).and_then(|_| out.sync_all())
    }
    pub fn list(store_path: &Path) -> R<Vec<String>> {
        let dir = store(store_path, false)?;
        let fd = unsafe { libc::dup(dir.as_raw_fd()) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        let stream = unsafe { libc::fdopendir(fd) };
        if stream.is_null() {
            unsafe {
                libc::close(fd);
            }
            return Err(io::Error::last_os_error());
        }
        let mut ids = Vec::new();
        loop {
            // readdir's errno must be reset to distinguish end-of-directory from failure.
            #[cfg(target_os = "linux")]
            unsafe {
                *libc::__errno_location() = 0;
            }
            #[cfg(target_os = "macos")]
            unsafe {
                *libc::__error() = 0;
            }
            let entry = unsafe { libc::readdir(stream) };
            if entry.is_null() {
                let err = io::Error::last_os_error();
                unsafe {
                    libc::closedir(stream);
                }
                if err.raw_os_error() != Some(0) {
                    return Err(err);
                }
                break;
            }
            let name = unsafe { CStr::from_ptr((*entry).d_name.as_ptr()) };
            if let Ok(id) = name.to_str() {
                if valid_id(id) {
                    ids.push(id.to_owned());
                }
            }
        }
        ids.sort_unstable();
        Ok(ids)
    }
}

pub fn run(action: &str, store: &Path, input: Option<&Path>, id: Option<&str>) -> (Value, i32) {
    #[cfg(any(target_os = "linux", target_os = "macos", windows))]
    {
        let result = match action {
            "backup" => platform::backup(store, input.unwrap())
                .map(|id| json!({"schema_version": 1, "status": "ok", "id": id})),
            "restore" => platform::restore(store, id.unwrap(), input.unwrap())
                .map(|()| json!({"schema_version": 1, "status": "ok"})),
            "list" => platform::list(store)
                .map(|ids| json!({"schema_version": 1, "status": "ok", "ids": ids})),
            _ => unreachable!(),
        };
        match result {
            Ok(value) => (value, 0),
            Err(_) => (json!({"schema_version": 1, "status": "history_error"}), 1),
        }
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    {
        let _ = (action, store, input, id);
        (json!({"schema_version": 1, "status": "unsupported_os"}), 1)
    }
}
