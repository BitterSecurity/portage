//! Open one component at a time, anchored at an already-open directory. A private
//! descriptor is supplied at creation, never applied after writing the content.
use super::snapshot::{self, invalid, valid_id};
use std::{
    ffi::OsStr,
    fs::{File, OpenOptions},
    io::{Read, Result, Write},
    mem::size_of,
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Component, Path, Prefix},
    ptr::{addr_of_mut, null, null_mut},
};
use windows_sys::{
    Wdk::{Foundation::OBJECT_ATTRIBUTES, Storage::FileSystem as nt},
    Win32::{
        Foundation::{
            LocalFree, OBJ_CASE_INSENSITIVE, OBJ_DONT_REPARSE, STATUS_NO_MORE_FILES, UNICODE_STRING,
        },
        Security::{
            Authorization::{GetSecurityInfo, SE_FILE_OBJECT},
            *,
        },
        Storage::FileSystem::*,
        System::{
            SystemServices::{
                ACCESS_ALLOWED_ACE_TYPE, FILE_PERSISTENT_ACLS, SECURITY_DESCRIPTOR_REVISION,
            },
            Threading::{GetCurrentProcess, OpenProcessToken},
            IO::IO_STATUS_BLOCK,
        },
    },
};

// Compare the DACL on the opened object, not its pathname. Windows owns all
// pointers returned by GetSecurityInfo until LocalFree of the descriptor.
fn private(file: &File, user: PSID) -> bool {
    unsafe {
        let (mut owner, mut acl, mut sd) = (null_mut(), null_mut(), null_mut());
        if GetSecurityInfo(
            file.as_raw_handle(),
            SE_FILE_OBJECT,
            OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
            &mut owner,
            null_mut(),
            &mut acl,
            null_mut(),
            &mut sd,
        ) != 0
        {
            return false;
        }
        let (mut control, mut revision, mut ace) = (0, 0, null_mut());
        let valid = !owner.is_null()
            && EqualSid(owner, user) != 0
            && GetSecurityDescriptorControl(sd, &mut control, &mut revision) != 0
            && control & SE_DACL_PROTECTED != 0
            && !acl.is_null()
            && (*acl).AceCount == 1
            && GetAce(acl, 0, &mut ace) != 0
            && {
                let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
                (*allowed).Header.AceType as u32 == ACCESS_ALLOWED_ACE_TYPE
                    && (*allowed).Header.AceFlags == 0
                    && (*allowed).Mask == FILE_ALL_ACCESS
                    && EqualSid(addr_of_mut!((*allowed).SidStart).cast(), user) != 0
            };
        LocalFree(sd);
        valid
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Traverse,
    OpenStore,
    CreateStore,
    Source,
    Snapshot,
    CreateFile,
}

fn child(dir: &File, name: &OsStr, mode: Mode) -> Result<File> {
    let mut wide: Vec<_> = name.encode_wide().collect();
    if wide.is_empty()
        || wide.iter().any(|c| matches!(c, 0 | 47 | 58 | 92))
        || matches!(wide.last(), Some(32 | 46))
    {
        return Err(invalid());
    }
    let len = u16::try_from(wide.len() * 2).map_err(|_| invalid())?;
    let name = UNICODE_STRING {
        Length: len,
        MaximumLength: len,
        Buffer: wide.as_mut_ptr(),
    };
    let mut attrs = OBJECT_ATTRIBUTES {
        Length: size_of::<OBJECT_ATTRIBUTES>() as u32,
        RootDirectory: dir.as_raw_handle(),
        ObjectName: &name,
        Attributes: OBJ_CASE_INSENSITIVE | OBJ_DONT_REPARSE,
        ..Default::default()
    };
    let directory = matches!(mode, Mode::Traverse | Mode::OpenStore | Mode::CreateStore);
    let access = match mode {
        Mode::Traverse => FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE,
        Mode::CreateFile => FILE_GENERIC_WRITE | FILE_READ_ATTRIBUTES | READ_CONTROL,
        _ => FILE_GENERIC_READ,
    };
    let disposition = match mode {
        Mode::CreateFile => nt::FILE_CREATE,
        Mode::CreateStore => nt::FILE_OPEN_IF,
        _ => nt::FILE_OPEN,
    };
    let options = nt::FILE_OPEN_REPARSE_POINT
        | nt::FILE_SYNCHRONOUS_IO_NONALERT
        | if directory {
            nt::FILE_DIRECTORY_FILE
        } else {
            nt::FILE_NON_DIRECTORY_FILE
        };
    let protected = !matches!(mode, Mode::Traverse | Mode::Source);
    // TOKEN_USER and its variable-length SID need pointer alignment; the maximum
    // SID is 68 bytes. Keep the descriptor, SID and ACL live through creation.
    let mut token_buf = [0usize; 32];
    let mut acl_buf = [0u32; 32];
    let mut descriptor = SECURITY_DESCRIPTOR::default();
    let mut user = null_mut();
    if protected {
        unsafe {
            let mut handle = null_mut();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut handle) == 0 {
                return Err(invalid());
            }
            let token = OwnedHandle::from_raw_handle(handle);
            let mut size = 0;
            if GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                token_buf.as_mut_ptr().cast(),
                std::mem::size_of_val(&token_buf) as u32,
                &mut size,
            ) == 0
            {
                return Err(invalid());
            }
            user = (*token_buf.as_ptr().cast::<TOKEN_USER>()).User.Sid;
            if disposition != nt::FILE_OPEN {
                let acl = acl_buf.as_mut_ptr().cast::<ACL>();
                let sd = addr_of_mut!(descriptor).cast();
                if InitializeAcl(acl, std::mem::size_of_val(&acl_buf) as u32, ACL_REVISION) == 0
                    || AddAccessAllowedAce(acl, ACL_REVISION, FILE_ALL_ACCESS, user) == 0
                    || InitializeSecurityDescriptor(sd, SECURITY_DESCRIPTOR_REVISION) == 0
                    || SetSecurityDescriptorOwner(sd, user, 0) == 0
                    || SetSecurityDescriptorDacl(sd, 1, acl, 0) == 0
                    || SetSecurityDescriptorControl(sd, SE_DACL_PROTECTED, SE_DACL_PROTECTED) == 0
                {
                    return Err(invalid());
                }
                attrs.SecurityDescriptor = &descriptor;
            }
        }
    }
    let mut handle = null_mut();
    let mut ios = IO_STATUS_BLOCK::default();
    let share = if directory {
        FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE
    } else {
        FILE_SHARE_READ
    };
    // Synchronous open; no completion callback outlives the stack buffers.
    let status = unsafe {
        nt::NtCreateFile(
            &mut handle,
            access,
            &attrs,
            &mut ios,
            null(),
            FILE_ATTRIBUTE_NORMAL,
            share,
            disposition,
            options,
            null(),
            0,
        )
    };
    if status != 0 {
        return Err(invalid());
    }
    let file = unsafe { File::from_raw_handle(handle) };
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    if unsafe { GetFileInformationByHandle(handle, &mut info) } == 0
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || (!directory && info.nNumberOfLinks != 1)
        || (protected && !private(&file, user))
    {
        return Err(invalid());
    }
    Ok(file)
}

fn open(path: &Path, mode: Mode) -> Result<File> {
    let full = if path.is_absolute() {
        path.to_owned()
    } else {
        if path.has_root() || matches!(path.components().next(), Some(Component::Prefix(_))) {
            return Err(invalid());
        }
        std::env::current_dir()?.join(path)
    };
    let mut parts = full.components().peekable();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return Err(invalid());
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return Err(invalid());
    };
    if parts.next() != Some(Component::RootDir) {
        return Err(invalid());
    }
    let root = format!("{}:\\", letter as char);
    let wide = [letter as u16, 58, 92, 0];
    let mut flags = 0;
    // DRIVE_FIXED. Reject mapped network drives and filesystems ignoring ACLs.
    if unsafe { GetDriveTypeW(wide.as_ptr()) } != 3
        || unsafe {
            GetVolumeInformationW(
                wide.as_ptr(),
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                &mut flags,
                null_mut(),
                0,
            )
        } == 0
        || flags & FILE_PERSISTENT_ACLS == 0
    {
        return Err(invalid());
    }
    let mut dir = OpenOptions::new()
        .access_mode(FILE_TRAVERSE | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(root)?;
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return Err(invalid());
        };
        if parts.peek().is_none() {
            return child(&dir, name, mode);
        }
        dir = child(&dir, name, Mode::Traverse)?;
    }
    Err(invalid())
}

pub(super) fn backup(path: &Path, source: &Path) -> Result<String> {
    let mut data = Vec::new();
    open(source, Mode::Source)?.read_to_end(&mut data)?;
    let dir = open(path, Mode::CreateStore)?;
    let id = uuid::Uuid::new_v4().to_string();
    let mut file = child(&dir, OsStr::new(&id), Mode::CreateFile)?;
    snapshot::write(&mut file, &data)?;
    file.sync_all()?;
    Ok(id)
}

pub(super) fn restore(path: &Path, id: &str, destination: &Path) -> Result<()> {
    if !valid_id(id) {
        return Err(invalid());
    }
    let dir = open(path, Mode::OpenStore)?;
    let data = snapshot::read(child(&dir, OsStr::new(id), Mode::Snapshot)?)?;
    let mut file = open(destination, Mode::CreateFile)?;
    file.write_all(&data)?;
    file.sync_all()
}

pub(super) fn list(path: &Path) -> Result<Vec<String>> {
    let dir = open(path, Mode::OpenStore)?;
    let mut ids = Vec::new();
    let mut buffer = [0u32; 512];
    let mut ios = IO_STATUS_BLOCK::default();
    loop {
        // Request one FILE_NAMES_INFORMATION record. The fixed prefix contains
        // three u32s, then FileNameLength bytes of non-terminated UTF-16.
        let status = unsafe {
            nt::NtQueryDirectoryFile(
                dir.as_raw_handle(),
                null_mut(),
                None,
                null(),
                &mut ios,
                buffer.as_mut_ptr().cast(),
                std::mem::size_of_val(&buffer) as u32,
                nt::FileNamesInformation,
                true,
                null(),
                false,
            )
        };
        if status == STATUS_NO_MORE_FILES {
            break;
        }
        if status != 0 || ios.Information < 12 {
            return Err(invalid());
        }
        if buffer[2] != 72 || ios.Information < 84 {
            continue;
        }
        let units = unsafe { std::slice::from_raw_parts(buffer[3..].as_ptr().cast::<u16>(), 36) };
        if let Ok(id) = String::from_utf16(units) {
            if valid_id(&id) {
                ids.push(id);
            }
        }
    }
    ids.sort_unstable();
    Ok(ids)
}
