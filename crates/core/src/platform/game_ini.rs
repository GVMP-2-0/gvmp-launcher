use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::null;
use std::sync::atomic::{AtomicU64, Ordering};

use windows::core::HSTRING;
use windows_sys::w;
use windows_sys::Win32::Storage::FileSystem::{
    GetFileInformationByHandle, MoveFileExW, ReplaceFileW, BY_HANDLE_FILE_INFORMATION,
    FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    MOVEFILE_WRITE_THROUGH,
};
use windows_sys::Win32::System::WindowsProgramming::{
    GetPrivateProfileStringW, WritePrivateProfileStringW,
};

use super::GameSettingsError::{self, Running, Unavailable};

static NEXT_FILE: AtomicU64 = AtomicU64::new(0);

fn snapshot(path: &Path) -> Result<Option<Vec<u8>>, GameSettingsError> {
    let parent =
        fs::symlink_metadata(path.parent().ok_or(Unavailable)?).map_err(|_| Unavailable)?;
    if !path.is_absolute()
        || !parent.is_dir()
        || parent.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    {
        return Err(Unavailable);
    }
    let mut file = match OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
    {
        Ok(file) => file,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(Unavailable),
    };
    let meta = file.metadata().map_err(|_| Unavailable)?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > 1024 * 1024
        || unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0
        || info.nNumberOfLinks != 1
    {
        return Err(Unavailable);
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).map_err(|_| Unavailable)?;
    Ok(Some(bytes))
}

fn matches(path: &HSTRING, key: &str, value: &str) -> bool {
    let mut buffer = [0; 2048];
    let len = unsafe {
        GetPrivateProfileStringW(
            w!("Game"),
            HSTRING::from(key).as_ptr(),
            w!(""),
            buffer.as_mut_ptr(),
            buffer.len() as u32,
            path.as_ptr(),
        )
    } as usize;
    let actual = String::from_utf16_lossy(&buffer[..len]);
    if actual == value || (key == "PureLevel" && actual == "2" && value == "1") {
        return true;
    }
    if key != "PoolSizesIncrease" {
        return false;
    }
    let pools = |s: &str| {
        serde_json::from_str::<serde_json::Value>(if s.is_empty() { "{}" } else { s }).ok()
    };
    pools(value).is_some_and(|expected| pools(&actual) == Some(expected))
}

pub(super) fn synchronize(
    path: &Path,
    entries: &[(&str, String)],
    running: impl Fn() -> bool,
) -> Result<(), GameSettingsError> {
    let original = snapshot(path)?;
    let target = HSTRING::from(path);
    let changes: Vec<_> = entries
        .iter()
        .filter(|(key, value)| !matches(&target, key, value))
        .collect();
    if changes.is_empty() {
        return Ok(());
    }
    if running() {
        return Err(Running);
    }
    if original.is_some()
        && fs::metadata(path)
            .map_err(|_| Unavailable)?
            .permissions()
            .readonly()
    {
        return Err(Unavailable);
    }
    let temp = path.with_file_name(format!(
        "CitizenFX.gvmp-{}-{}.tmp",
        std::process::id(),
        NEXT_FILE.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = File::create_new(&temp).map_err(|_| Unavailable)?;
    let result = (|| {
        file.write_all(original.as_deref().unwrap_or_default())
            .map_err(|_| Unavailable)?;
        drop(file);
        let copy = HSTRING::from(temp.as_path());
        for (key, value) in changes {
            let written = unsafe {
                WritePrivateProfileStringW(
                    w!("Game"),
                    HSTRING::from(*key).as_ptr(),
                    HSTRING::from(value.as_str()).as_ptr(),
                    copy.as_ptr(),
                )
            };
            if written == 0 {
                return Err(Unavailable);
            }
        }
        if !entries
            .iter()
            .all(|(key, value)| matches(&copy, key, value))
        {
            return Err(Unavailable);
        }
        if running() {
            return Err(Running);
        }
        if snapshot(path)? != original {
            return Err(Unavailable);
        }
        let moved = unsafe {
            if original.is_some() {
                ReplaceFileW(target.as_ptr(), copy.as_ptr(), null(), 0, null(), null())
            } else {
                MoveFileExW(copy.as_ptr(), target.as_ptr(), MOVEFILE_WRITE_THROUGH)
            }
        };
        if moved == 0 {
            return Err(Unavailable);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    fn fixture(test: impl FnOnce(&Path)) {
        let dir = std::env::temp_dir().join(format!(
            "gvmp-ini-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("CitizenFX.ini");
        test(&path);
        fs::remove_file(path).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn creates_missing_ini_and_accepts_matching_pools_and_stricter_pure_level() {
        fixture(|path| {
            let mut entries = [
                ("SavedBuildNumber", "3751".into()),
                ("DefaultBuild", "3889".into()),
                ("PureLevel", "2".into()),
                (
                    "PoolSizesIncrease",
                    r#"{"FragmentStore":30000,"A":10}"#.into(),
                ),
            ];
            synchronize(path, &entries, || false).unwrap();
            let before = fs::read(path).unwrap();
            entries[2].1 = "1".into();
            entries[3].1 = r#"{"A":10, "FragmentStore":30000}"#.into();
            synchronize(path, &entries, || true).unwrap();
            assert_eq!(fs::read(path).unwrap(), before);
        });
    }

    #[test]
    fn preserves_unicode_paths_and_unrelated_sections() {
        fixture(|path| {
            let original = "\u{feff}[Game]\r\nIVPath=D:\\Spiele\\Öl\\東京\r\nPureLevel=1\r\n[Other]\r\nPureLevel=0\r\n";
            let bytes: Vec<_> = original.encode_utf16().flat_map(u16::to_le_bytes).collect();
            fs::write(path, bytes).unwrap();
            synchronize(path, &[("PureLevel", "2".into())], || false).unwrap();
            let expected: Vec<_> = original
                .replace("PureLevel=1", "PureLevel=2")
                .encode_utf16()
                .flat_map(u16::to_le_bytes)
                .collect();
            assert_eq!(fs::read(path).unwrap(), expected);
        });
    }

    #[test]
    fn applies_the_embedded_profile_once_without_changing_the_gta_path() {
        fixture(|path| {
            let entries = crate::config::Config::embedded()
                .server
                .client_settings
                .ini_entries()
                .unwrap();
            let original = "[Game]\r\nIVPath=D:\\GTAV\r\nSavedBuildNumber=3258\r\nPureLevel=0\r\nPoolSizesIncrease={\"TxdStore\":500}\r\n[Other]\r\nOtherKey=42\r\n";
            fs::write(path, original).unwrap();
            assert_eq!(synchronize(path, &entries, || true), Err(Running));
            assert_eq!(fs::read_to_string(path).unwrap(), original);
            synchronize(path, &entries, || false).unwrap();
            let updated = fs::read_to_string(path).unwrap();
            for (key, value) in &entries {
                assert_eq!(
                    crate::detect::gta::ini_value(&updated, "Game", key).as_ref(),
                    Some(value)
                );
            }
            assert!(updated.contains("IVPath=D:\\GTAV"));
            assert!(updated.contains("[Other]\r\nOtherKey=42"));
            synchronize(path, &entries, || true).unwrap();
            assert_eq!(fs::read_to_string(path).unwrap(), updated);
        });
    }

    #[test]
    fn does_not_overwrite_a_running_game_or_a_concurrent_change() {
        fixture(|path| {
            let entries = [("PureLevel", "2".into())];
            let original = "[Game]\r\nPureLevel=1\r\n";
            fs::write(path, original).unwrap();
            let checked = Cell::new(false);
            assert!(matches!(
                synchronize(path, &entries, || checked.replace(true)),
                Err(Running)
            ));
            assert_eq!(fs::read_to_string(path).unwrap(), original);
            let changed = "[Game]\r\nPureLevel=1\r\nCustom=1\r\n";
            let result = synchronize(path, &entries, || {
                fs::write(path, changed).unwrap();
                false
            });
            assert!(matches!(result, Err(Unavailable)));
            assert_eq!(fs::read_to_string(path).unwrap(), changed);
        });
    }

    #[test]
    fn refuses_read_only_and_linked_files() {
        fixture(|path| {
            let entries = [("PureLevel", "1".into())];
            fs::write(path, "[Game]\r\n").unwrap();
            let permissions = fs::metadata(path).unwrap().permissions();
            let mut locked = permissions.clone();
            locked.set_readonly(true);
            fs::set_permissions(path, locked).unwrap();
            synchronize(path, &[("PoolSizesIncrease", "{}".into())], || true).unwrap();
            assert!(matches!(
                synchronize(path, &entries, || false),
                Err(Unavailable)
            ));
            fs::set_permissions(path, permissions).unwrap();
            let alias = path.with_extension("alias");
            fs::hard_link(path, &alias).unwrap();
            assert!(matches!(
                synchronize(path, &entries, || false),
                Err(Unavailable)
            ));
            fs::remove_file(alias).unwrap();
            assert_eq!(fs::read_to_string(path).unwrap(), "[Game]\r\n");
        });
    }
}
