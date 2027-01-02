use std::ffi::OsString;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

const FRESH_SUFFIX: &str = "new";
const PREVIOUS_SUFFIX: &str = "old";
const UNCONFIRMED_SUFFIX: &str = "old.pending";
const PE_POINTER_OFFSET: usize = 0x3C;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceError {
    NotAProgram,
    Write(String),
    Swap(String),
}

impl std::fmt::Display for ReplaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReplaceError::NotAProgram => write!(f, "the download is not a Windows program"),
            ReplaceError::Write(message) => write!(f, "could not store the new version: {message}"),
            ReplaceError::Swap(message) => write!(f, "could not swap the program file: {message}"),
        }
    }
}

fn sidecar(exe: &Path, suffix: &str) -> PathBuf {
    let mut name: OsString = exe.file_name().map(OsString::from).unwrap_or_default();
    name.push(".");
    name.push(suffix);
    exe.with_file_name(name)
}

fn remove_if_present(path: &Path) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

pub fn is_windows_program(bytes: &[u8]) -> bool {
    if !bytes.starts_with(b"MZ") {
        return false;
    }
    let Some(pointer) = bytes.get(PE_POINTER_OFFSET..PE_POINTER_OFFSET + 4) else {
        return false;
    };
    let header = u32::from_le_bytes([pointer[0], pointer[1], pointer[2], pointer[3]]) as usize;
    header
        .checked_add(4)
        .and_then(|end| bytes.get(header..end))
        .is_some_and(|signature| signature == b"PE\0\0")
}

pub fn replace(exe: &Path, bytes: &[u8]) -> Result<(), ReplaceError> {
    replace_with_backup(exe, bytes, PREVIOUS_SUFFIX)
}

// A follow-up update can arrive before the current version has finished starting.
pub fn replace_before_ready(exe: &Path, bytes: &[u8]) -> Result<(), ReplaceError> {
    if sidecar(exe, PREVIOUS_SUFFIX).try_exists().unwrap_or(true) {
        replace_with_backup(exe, bytes, UNCONFIRMED_SUFFIX)
    } else {
        replace(exe, bytes)
    }
}

fn replace_with_backup(exe: &Path, bytes: &[u8], suffix: &str) -> Result<(), ReplaceError> {
    if !is_windows_program(bytes) {
        return Err(ReplaceError::NotAProgram);
    }
    let fresh = sidecar(exe, FRESH_SUFFIX);
    let previous = sidecar(exe, suffix);

    if let Err(error) = store(&fresh, bytes) {
        let _ = fs::remove_file(&fresh);
        return Err(ReplaceError::Write(error.to_string()));
    }
    let moved_aside = remove_if_present(&previous).and_then(|()| fs::rename(exe, &previous));
    if let Err(error) = moved_aside {
        let _ = fs::remove_file(&fresh);
        return Err(ReplaceError::Swap(error.to_string()));
    }
    if let Err(error) = fs::rename(&fresh, exe) {
        let _ = fs::rename(&previous, exe);
        let _ = fs::remove_file(&fresh);
        return Err(ReplaceError::Swap(error.to_string()));
    }
    Ok(())
}

pub fn cleanup(exe: &Path) -> bool {
    let fresh = remove_if_present(&sidecar(exe, FRESH_SUFFIX)).is_ok();
    let previous = remove_if_present(&sidecar(exe, PREVIOUS_SUFFIX)).is_ok();
    let unconfirmed = remove_if_present(&sidecar(exe, UNCONFIRMED_SUFFIX)).is_ok();
    fresh && previous && unconfirmed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(marker: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x48];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[PE_POINTER_OFFSET..PE_POINTER_OFFSET + 4].copy_from_slice(&0x40u32.to_le_bytes());
        bytes[0x40..0x44].copy_from_slice(b"PE\0\0");
        bytes.extend_from_slice(marker);
        bytes
    }

    fn workspace(label: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "gvmp-launcher-test-selfupdate-{label}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn recognises_windows_programs_by_their_headers() {
        assert!(is_windows_program(&program(b"")));
        assert!(!is_windows_program(b""));
        assert!(!is_windows_program(b"MZ"));
        assert!(!is_windows_program(b"<!DOCTYPE html><html></html>"));
        let mut wrong_signature = program(b"");
        wrong_signature[0x40] = b'N';
        assert!(!is_windows_program(&wrong_signature));
        let mut pointer_outside = program(b"");
        pointer_outside[PE_POINTER_OFFSET..PE_POINTER_OFFSET + 4]
            .copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(!is_windows_program(&pointer_outside));
    }

    #[test]
    fn swaps_the_program_and_keeps_the_previous_one_until_cleanup() {
        let dir = workspace("swap");
        let exe = dir.join("GVMP-Launcher.exe");
        fs::write(&exe, program(b"one")).unwrap();

        assert_eq!(replace(&exe, &program(b"two")), Ok(()));
        assert_eq!(fs::read(&exe).unwrap(), program(b"two"));
        assert_eq!(
            fs::read(dir.join("GVMP-Launcher.exe.old")).unwrap(),
            program(b"one")
        );
        assert_eq!(
            names(&dir),
            vec!["GVMP-Launcher.exe", "GVMP-Launcher.exe.old"]
        );

        assert!(cleanup(&exe));
        assert_eq!(names(&dir), vec!["GVMP-Launcher.exe"]);
        assert!(cleanup(&exe));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn consecutive_updates_keep_the_original_backup_until_startup_succeeds() {
        let dir = workspace("pending");
        let exe = dir.join("GVMP-Launcher.exe");
        fs::write(&exe, program(b"one")).unwrap();

        replace_before_ready(&exe, &program(b"two")).unwrap();
        replace_before_ready(&exe, &program(b"three")).unwrap();
        assert_eq!(fs::read(&exe).unwrap(), program(b"three"));
        assert_eq!(
            fs::read(dir.join("GVMP-Launcher.exe.old")).unwrap(),
            program(b"one")
        );
        assert_eq!(
            fs::read(dir.join("GVMP-Launcher.exe.old.pending")).unwrap(),
            program(b"two")
        );
        assert!(cleanup(&exe));
        assert_eq!(names(&dir), vec!["GVMP-Launcher.exe"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn replaces_a_leftover_from_an_earlier_update() {
        let dir = workspace("leftover");
        let exe = dir.join("GVMP Launcher (1).exe");
        fs::write(&exe, program(b"two")).unwrap();
        fs::write(dir.join("GVMP Launcher (1).exe.old"), program(b"one")).unwrap();
        fs::write(dir.join("GVMP Launcher (1).exe.new"), b"half a download").unwrap();

        assert_eq!(replace(&exe, &program(b"three")), Ok(()));
        assert_eq!(fs::read(&exe).unwrap(), program(b"three"));
        assert_eq!(
            fs::read(dir.join("GVMP Launcher (1).exe.old")).unwrap(),
            program(b"two")
        );
        assert_eq!(
            names(&dir),
            vec!["GVMP Launcher (1).exe", "GVMP Launcher (1).exe.old"]
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_anything_that_is_not_a_program_and_touches_nothing() {
        let dir = workspace("refuse");
        let exe = dir.join("GVMP-Launcher.exe");
        fs::write(&exe, program(b"one")).unwrap();

        assert_eq!(
            replace(&exe, b"<html>Not Found</html>"),
            Err(ReplaceError::NotAProgram)
        );
        assert_eq!(fs::read(&exe).unwrap(), program(b"one"));
        assert_eq!(names(&dir), vec!["GVMP-Launcher.exe"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn leaves_no_download_behind_when_the_program_cannot_be_moved() {
        let dir = workspace("missing");
        let exe = dir.join("GVMP-Launcher.exe");

        assert!(matches!(
            replace(&exe, &program(b"two")),
            Err(ReplaceError::Swap(_))
        ));
        assert!(names(&dir).is_empty());

        let outside = dir.join("gone").join("GVMP-Launcher.exe");
        assert!(matches!(
            replace(&outside, &program(b"two")),
            Err(ReplaceError::Write(_))
        ));
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    const PAYLOAD_VARIABLE: &str = "GVMP_LAUNCHER_TEST_PAYLOAD";

    #[cfg(windows)]
    #[test]
    #[ignore]
    fn child_replaces_its_own_program_file() {
        let payload = fs::read(std::env::var(PAYLOAD_VARIABLE).unwrap()).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert_eq!(replace(&exe, &payload), Ok(()));
    }

    #[cfg(windows)]
    #[test]
    fn a_running_program_replaces_itself_and_the_new_one_starts() {
        let dir = workspace("running");
        let exe = dir.join("GVMP-Launcher.exe");
        let own = fs::read(std::env::current_exe().unwrap()).unwrap();
        fs::write(&exe, &own).unwrap();
        let mut newer = own.clone();
        newer.extend_from_slice(b"newer build");
        let payload = dir.join("payload.bin");
        fs::write(&payload, &newer).unwrap();

        let quiet = || (std::process::Stdio::null(), std::process::Stdio::null());
        let (stdout, stderr) = quiet();
        let status = std::process::Command::new(&exe)
            .args([
                "--exact",
                "selfupdate::tests::child_replaces_its_own_program_file",
                "--ignored",
            ])
            .env(PAYLOAD_VARIABLE, &payload)
            .stdout(stdout)
            .stderr(stderr)
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(fs::read(&exe).unwrap(), newer);
        assert_eq!(fs::read(dir.join("GVMP-Launcher.exe.old")).unwrap(), own);

        let (stdout, stderr) = quiet();
        let restarted = std::process::Command::new(&exe)
            .args(["--exact", "selfupdate::tests::no_such_test"])
            .stdout(stdout)
            .stderr(stderr)
            .status()
            .unwrap();
        assert!(restarted.success());

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !cleanup(&exe) && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        assert_eq!(names(&dir), vec!["GVMP-Launcher.exe", "payload.bin"]);
        let _ = fs::remove_dir_all(&dir);
    }
}
