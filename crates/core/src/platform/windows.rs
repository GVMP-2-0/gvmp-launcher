use std::ffi::c_void;
use std::io::{Read, Seek, SeekFrom, Write};
use std::mem::{size_of, zeroed};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows::core::{Interface, HSTRING};
use windows::Win32::Storage::FileSystem::GetLongPathNameW;
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile,
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
};
use windows::Win32::UI::Shell::{
    FOLDERID_Desktop, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT,
};
use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, BOOL, ERROR_CANCELLED, ERROR_SEM_TIMEOUT, HANDLE, HWND,
    INVALID_HANDLE_VALUE, LPARAM,
};
use windows_sys::Win32::Security::Cryptography::{
    CertGetNameStringW, CERT_NAME_SIMPLE_DISPLAY_TYPE,
};
use windows_sys::Win32::Security::WinTrust::{
    WTHelperGetProvCertFromChain, WTHelperGetProvSignerFromChain, WTHelperProvDataFromStateData,
    WinVerifyTrust, WINTRUST_ACTION_GENERIC_VERIFY_V2, WINTRUST_DATA, WINTRUST_FILE_INFO,
    WTD_CHOICE_FILE, WTD_REVOCATION_CHECK_NONE, WTD_REVOKE_NONE, WTD_STATEACTION_CLOSE,
    WTD_STATEACTION_VERIFY, WTD_UI_NONE,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Pipes::{PeekNamedPipe, WaitNamedPipeW};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW,
    TerminateProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_TERMINATE,
};
use windows_sys::Win32::UI::Shell::{
    ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsWindowVisible, MessageBoxW, PostMessageW, IDOK,
    MB_ICONINFORMATION, MB_OKCANCEL, MB_SETFOREGROUND, SW_SHOWNORMAL, WM_CLOSE,
};
use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use winreg::RegKey;

use super::{
    decode_text, is_fivem_process, local_get, plain_http, sha256_hex, shell_target_supported,
    GameSettingsError, Hive, KnownDir, LocalReply, PlainReply, PlainRequest, Platform,
    PlatformError, Signature,
};
use crate::winpath;

const MAX_TEXT_BYTES: u64 = 8 * 1024 * 1024;
const PORT_TIMEOUT: Duration = Duration::from_millis(250);
const PLAIN_HTTP_TIMEOUT: Duration = Duration::from_secs(6);
const LOCAL_READ_TIMEOUT: Duration = Duration::from_millis(1500);
const PIPE_TIMEOUT: Duration = Duration::from_secs(2);
const PIPE_POLL: Duration = Duration::from_millis(20);
const PIPE_HEADER_BYTES: usize = 8;
const MAX_PIPE_FRAME: usize = 1024 * 1024;
const IMAGE_PATH_UNITS: usize = 1024;

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsPlatform;

impl WindowsPlatform {
    pub fn new() -> Self {
        Self
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

pub fn confirm(title: &str, text: &str) -> bool {
    let (title, text) = (wide(title), wide(text));
    let style = MB_OKCANCEL | MB_ICONINFORMATION | MB_SETFOREGROUND;
    unsafe { MessageBoxW(null_mut(), text.as_ptr(), title.as_ptr(), style) == IDOK }
}

fn desktop_dir() -> Option<String> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Desktop, KF_FLAG_DEFAULT, None).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.as_ptr() as *const c_void));
        text
    }
}

fn save_shortcut(link: &str, target: &str, description: &str) -> windows::core::Result<()> {
    unsafe {
        let shortcut: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shortcut.SetPath(&HSTRING::from(target))?;
        if let Some(directory) = winpath::parent(target) {
            shortcut.SetWorkingDirectory(&HSTRING::from(directory))?;
        }
        shortcut.SetDescription(&HSTRING::from(description))?;
        shortcut.SetIconLocation(&HSTRING::from(target), 0)?;
        shortcut
            .cast::<IPersistFile>()?
            .Save(&HSTRING::from(link), true)
    }
}

fn shell_execute(
    file: &str,
    arguments: &[String],
    directory: Option<&str>,
    wait: bool,
) -> Result<u32, PlatformError> {
    let verb = wide("open");
    let file_wide = wide(file);
    let parameters = arguments
        .iter()
        .map(|argument| winpath::quote_argument(argument))
        .collect::<Vec<_>>()
        .join(" ");
    let parameters_wide = wide(&parameters);
    let directory_wide = directory.map(wide);

    let mut info: SHELLEXECUTEINFOW = unsafe { zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb.as_ptr();
    info.lpFile = file_wide.as_ptr();
    info.lpParameters = if arguments.is_empty() {
        null()
    } else {
        parameters_wide.as_ptr()
    };
    info.lpDirectory = directory_wide
        .as_ref()
        .map_or(null(), |value| value.as_ptr());
    info.nShow = SW_SHOWNORMAL;

    if unsafe { ShellExecuteExW(&mut info) } == 0 {
        let code = unsafe { GetLastError() };
        return Err(if code == ERROR_CANCELLED {
            PlatformError::Cancelled
        } else {
            PlatformError::Failed(format!("ShellExecuteEx failed with code {code}"))
        });
    }

    let process: HANDLE = info.hProcess;
    if process.is_null() {
        return Ok(0);
    }
    let mut exit_code = 0u32;
    if wait {
        unsafe {
            WaitForSingleObject(process, INFINITE);
            GetExitCodeProcess(process, &mut exit_code);
        }
    }
    unsafe { CloseHandle(process) };
    Ok(exit_code)
}

fn pointer(data: &mut WINTRUST_DATA) -> *mut c_void {
    data as *mut WINTRUST_DATA as *mut c_void
}

fn signer_name(state: HANDLE) -> Option<String> {
    unsafe {
        let provider = WTHelperProvDataFromStateData(state);
        if provider.is_null() {
            return None;
        }
        let signer = WTHelperGetProvSignerFromChain(provider, 0, 0, 0);
        if signer.is_null() {
            return None;
        }
        let certificate = WTHelperGetProvCertFromChain(signer, 0);
        if certificate.is_null() || (*certificate).pCert.is_null() {
            return None;
        }
        let context = (*certificate).pCert;
        let length = CertGetNameStringW(
            context,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            null(),
            null_mut(),
            0,
        );
        if length <= 1 {
            return None;
        }
        let mut buffer = vec![0u16; length as usize];
        CertGetNameStringW(
            context,
            CERT_NAME_SIMPLE_DISPLAY_TYPE,
            0,
            null(),
            buffer.as_mut_ptr(),
            length,
        );
        Some(from_wide(&buffer))
    }
}

fn image_path(process: HANDLE) -> Option<String> {
    unsafe {
        let mut buffer = vec![0u16; IMAGE_PATH_UNITS];
        let mut length = buffer.len() as u32;
        let found = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length) != 0;
        found.then(|| winpath::normalize(&String::from_utf16_lossy(&buffer[..length as usize])))
    }
}

fn long_path_name(path: &str) -> Option<String> {
    if path.contains('\0') {
        return None;
    }
    let mut buffer = [0u16; IMAGE_PATH_UNITS];
    let len = unsafe { GetLongPathNameW(&HSTRING::from(path), Some(&mut buffer)) } as usize;
    if len == 0 || len >= buffer.len() {
        return None;
    }
    String::from_utf16(&buffer[..len]).ok()
}

fn matches_fivem_image(path: &str, dir: &str) -> bool {
    if is_fivem_process(path, dir) {
        return true;
    }
    let (Some(path), Some(dir)) = (long_path_name(path), long_path_name(dir)) else {
        return false;
    };
    is_fivem_process(&path, &dir)
}

fn visit_fivem_processes(dir: &str, access: u32, mut visit: impl FnMut(u32, HANDLE)) {
    unsafe {
        let own = GetCurrentProcessId();
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snapshot, &mut entry);
        while more != 0 {
            let id = entry.th32ProcessID;
            if id != own
                && from_wide(&entry.szExeFile)
                    .get(..5)
                    .is_some_and(|prefix| prefix.eq_ignore_ascii_case("FiveM"))
            {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | access, 0, id);
                if !process.is_null() {
                    if image_path(process).is_some_and(|path| matches_fivem_image(&path, dir)) {
                        visit(id, process);
                    }
                    CloseHandle(process);
                }
            }
            more = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
}

unsafe extern "system" fn close_process_window(window: HWND, parameter: LPARAM) -> BOOL {
    let mut id = 0u32;
    GetWindowThreadProcessId(window, &mut id);
    if id == parameter as u32 && IsWindowVisible(window) != 0 {
        PostMessageW(window, WM_CLOSE, 0, 0);
    }
    1
}

fn read_pipe(pipe: &mut std::fs::File, wanted: usize, deadline: Instant) -> Option<Vec<u8>> {
    let handle = pipe.as_raw_handle() as HANDLE;
    let mut data = Vec::with_capacity(wanted);
    while data.len() < wanted {
        let mut available = 0u32;
        let peeked = unsafe {
            PeekNamedPipe(
                handle,
                null_mut(),
                0,
                null_mut(),
                &mut available,
                null_mut(),
            )
        };
        if peeked == 0 {
            return None;
        }
        if available == 0 {
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(PIPE_POLL);
            continue;
        }
        let mut chunk = vec![0u8; (wanted - data.len()).min(available as usize)];
        pipe.read_exact(&mut chunk).ok()?;
        data.extend_from_slice(&chunk);
    }
    Some(data)
}

impl Platform for WindowsPlatform {
    fn known_dir(&self, dir: KnownDir) -> Option<String> {
        let variable = match dir {
            KnownDir::Desktop => {
                return desktop_dir()
                    .map(|value| winpath::normalize(&value))
                    .filter(|value| !value.is_empty())
            }
            KnownDir::LocalAppData => "LOCALAPPDATA",
            KnownDir::RoamingAppData => "APPDATA",
            KnownDir::ProgramFiles => "ProgramFiles",
            KnownDir::ProgramFilesX86 => "ProgramFiles(x86)",
            KnownDir::ProgramData => "ProgramData",
        };
        std::env::var(variable)
            .ok()
            .map(|value| winpath::normalize(&value))
            .filter(|value| !value.is_empty())
    }

    fn registry_string(&self, hive: Hive, key: &str, value: &str) -> Option<String> {
        let root = RegKey::predef(match hive {
            Hive::CurrentUser => HKEY_CURRENT_USER,
            Hive::LocalMachine => HKEY_LOCAL_MACHINE,
        });
        let key = root.open_subkey_with_flags(key, KEY_READ).ok()?;
        key.get_value::<String, _>(value).ok()
    }

    fn file_exists(&self, path: &str) -> bool {
        Path::new(path).is_file()
    }

    fn dir_exists(&self, path: &str) -> bool {
        Path::new(path).is_dir()
    }

    fn read_text(&self, path: &str) -> Option<String> {
        let file = std::fs::File::open(path).ok()?;
        let mut bytes = Vec::new();
        file.take(MAX_TEXT_BYTES).read_to_end(&mut bytes).ok()?;
        Some(decode_text(&bytes))
    }

    fn file_len(&self, path: &str) -> Option<u64> {
        std::fs::metadata(path).ok().map(|metadata| metadata.len())
    }

    fn file_modified(&self, path: &str) -> Option<std::time::SystemTime> {
        std::fs::metadata(path).ok()?.modified().ok()
    }

    fn read_from(&self, path: &str, offset: u64) -> Option<Vec<u8>> {
        let mut file = std::fs::File::open(path).ok()?;
        file.seek(SeekFrom::Start(offset)).ok()?;
        let mut bytes = Vec::new();
        file.take(MAX_TEXT_BYTES).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    fn list_dir(&self, path: &str) -> Vec<String> {
        std::fs::read_dir(path)
            .map(|entries| {
                entries
                    .flatten()
                    .filter_map(|entry| entry.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn create_dir_all(&self, path: &str) -> bool {
        std::fs::create_dir_all(path).is_ok()
    }

    fn remove_file(&self, path: &str) {
        let _ = std::fs::remove_file(path);
    }

    fn sha256_file(&self, path: &str) -> Option<String> {
        let mut file = std::fs::File::open(path).ok()?;
        sha256_hex(&mut file).ok()
    }

    fn process_running(&self, exe_name: &str) -> bool {
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut entry: PROCESSENTRY32W = zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut found = false;
            let mut more = Process32FirstW(snapshot, &mut entry);
            while more != 0 {
                if from_wide(&entry.szExeFile).eq_ignore_ascii_case(exe_name) {
                    found = true;
                    break;
                }
                more = Process32NextW(snapshot, &mut entry);
            }
            CloseHandle(snapshot);
            found
        }
    }

    fn processes_in(&self, dir: &str) -> usize {
        let mut count = 0;
        visit_fivem_processes(dir, 0, |_, _| count += 1);
        count
    }

    fn sync_game_settings(
        &self,
        dir: &str,
        entries: &[(&str, String)],
    ) -> Result<(), GameSettingsError> {
        let path = Path::new(dir).join("FiveM.app").join("CitizenFX.ini");
        super::game_ini::synchronize(&path, entries, || self.processes_in(dir) != 0)
    }

    fn close_windows_in(&self, dir: &str) {
        visit_fivem_processes(dir, 0, |id, _| unsafe {
            EnumWindows(Some(close_process_window), id as LPARAM);
        });
    }

    fn terminate_in(&self, dir: &str) {
        visit_fivem_processes(dir, PROCESS_TERMINATE, |_, process| unsafe {
            TerminateProcess(process, 1);
        });
    }

    fn pipe_exists(&self, name: &str) -> bool {
        let path = wide(&format!("\\\\.\\pipe\\{name}"));
        unsafe { WaitNamedPipeW(path.as_ptr(), 1) != 0 || GetLastError() == ERROR_SEM_TIMEOUT }
    }

    fn pipe_exchange(&self, name: &str, request: &[u8]) -> Option<Vec<u8>> {
        let mut pipe = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!("\\\\.\\pipe\\{name}"))
            .ok()?;
        pipe.write_all(request).ok()?;
        let deadline = Instant::now() + PIPE_TIMEOUT;
        let mut frame = read_pipe(&mut pipe, PIPE_HEADER_BYTES, deadline)?;
        let length = u32::from_le_bytes([frame[4], frame[5], frame[6], frame[7]]) as usize;
        if length > MAX_PIPE_FRAME {
            return None;
        }
        frame.extend(read_pipe(&mut pipe, length, deadline)?);
        Some(frame)
    }

    fn local_port_open(&self, port: u16) -> bool {
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        TcpStream::connect_timeout(&address, PORT_TIMEOUT).is_ok()
    }

    fn open_uri(&self, uri: &str) -> Result<(), PlatformError> {
        shell_execute(uri, &[], None, false).map(|_| ())
    }

    fn open_from_shell(&self, target: &str) -> Result<(), PlatformError> {
        if !shell_target_supported(target) {
            return Err(PlatformError::Failed(
                "unsupported shell target".to_string(),
            ));
        }
        let explorer = std::env::var("WINDIR")
            .map(|dir| winpath::join(&dir, "explorer.exe"))
            .unwrap_or_else(|_| "explorer.exe".to_string());
        std::process::Command::new(explorer)
            .arg(target)
            .spawn()
            .map(|_| ())
            .map_err(|error| PlatformError::Failed(error.to_string()))
    }

    fn local_get(&self, port: u16, path: &str) -> Option<LocalReply> {
        local_get(port, path, PORT_TIMEOUT, LOCAL_READ_TIMEOUT)
    }

    fn plain_http(&self, endpoint: &str, request: &PlainRequest) -> Option<PlainReply> {
        plain_http(endpoint, request, PLAIN_HTTP_TIMEOUT)
    }

    fn server_info(&self, endpoint: &str) -> Option<super::ServerInfo> {
        super::server_info::fetch(endpoint)
    }

    fn start(&self, exe: &str, args: &[String]) -> Result<(), PlatformError> {
        shell_execute(exe, args, winpath::parent(exe), false).map(|_| ())
    }

    fn run_and_wait(&self, exe: &str, args: &[String]) -> Result<u32, PlatformError> {
        shell_execute(exe, args, winpath::parent(exe), true)
    }

    fn verify_signature(&self, path: &str) -> Signature {
        let path_wide = wide(path);
        let mut file_info = WINTRUST_FILE_INFO {
            cbStruct: size_of::<WINTRUST_FILE_INFO>() as u32,
            pcwszFilePath: path_wide.as_ptr(),
            hFile: null_mut(),
            pgKnownSubject: null_mut(),
        };
        let mut data: WINTRUST_DATA = unsafe { zeroed() };
        data.cbStruct = size_of::<WINTRUST_DATA>() as u32;
        data.dwUIChoice = WTD_UI_NONE;
        data.fdwRevocationChecks = WTD_REVOKE_NONE;
        data.dwUnionChoice = WTD_CHOICE_FILE;
        data.Anonymous.pFile = &mut file_info;
        data.dwStateAction = WTD_STATEACTION_VERIFY;
        data.dwProvFlags = WTD_REVOCATION_CHECK_NONE;

        let mut action = WINTRUST_ACTION_GENERIC_VERIFY_V2;
        let status =
            unsafe { WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, pointer(&mut data)) };
        let publisher = if status == 0 {
            signer_name(data.hWVTStateData)
        } else {
            None
        };
        data.dwStateAction = WTD_STATEACTION_CLOSE;
        unsafe { WinVerifyTrust(INVALID_HANDLE_VALUE, &mut action, pointer(&mut data)) };

        Signature {
            trusted: status == 0 && publisher.is_some(),
            publisher,
        }
    }

    fn create_shortcut(
        &self,
        link: &str,
        target: &str,
        description: &str,
    ) -> Result<(), PlatformError> {
        let (link, target, description) = (
            link.to_string(),
            target.to_string(),
            description.to_string(),
        );
        std::thread::spawn(move || unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let result = save_shortcut(&link, &target, &description);
            if initialized {
                CoUninitialize();
            }
            result
        })
        .join()
        .map_err(|_| PlatformError::Failed("shortcut worker stopped".to_string()))?
        .map_err(|error| PlatformError::Failed(error.message()))
    }

    fn sleep_ms(&self, ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Storage::FileSystem::GetShortPathNameW;
    use windows_sys::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, PIPE_TYPE_BYTE, PIPE_WAIT,
    };

    use super::*;
    use crate::detect::discord::{self, DiscordAccount};

    fn unique(label: &str) -> String {
        format!("gvmp-launcher-test-{label}-{}", std::process::id())
    }

    fn serve_pipe(name: &str, reply: Option<Vec<u8>>) -> std::thread::JoinHandle<Vec<u8>> {
        let path = wide(&format!("\\\\.\\pipe\\{name}"));
        let handle = unsafe {
            CreateNamedPipeW(
                path.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_WAIT,
                1,
                4096,
                4096,
                0,
                null(),
            )
        };
        assert!(handle != INVALID_HANDLE_VALUE);
        let handle = handle as usize;
        std::thread::spawn(move || {
            let handle = handle as HANDLE;
            unsafe { ConnectNamedPipe(handle, null_mut()) };
            let mut pipe = unsafe { std::fs::File::from_raw_handle(handle as _) };
            let mut header = [0u8; PIPE_HEADER_BYTES];
            pipe.read_exact(&mut header).unwrap();
            let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
            let mut payload = vec![0u8; length];
            pipe.read_exact(&mut payload).unwrap();
            if let Some(reply) = reply {
                pipe.write_all(&reply[..5]).unwrap();
                std::thread::sleep(Duration::from_millis(150));
                pipe.write_all(&reply[5..]).unwrap();
            }
            std::thread::sleep(Duration::from_millis(2500));
            payload
        })
    }

    fn ready_frame() -> Vec<u8> {
        let payload = "{\"cmd\":\"DISPATCH\",\"evt\":\"READY\",\"data\":{\"user\":{\"id\":\"42\",\"username\":\"example\",\"global_name\":\"Example\"}}}";
        let mut frame = 1u32.to_le_bytes().to_vec();
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.extend_from_slice(payload.as_bytes());
        frame
    }

    #[test]
    fn exchanges_one_frame_over_a_named_pipe() {
        let name = unique("answer");
        let server = serve_pipe(&name, Some(ready_frame()));
        let platform = WindowsPlatform::new();
        assert!(platform.pipe_exists(&name));
        let request = discord::handshake_frame("1234567890");
        let reply = platform.pipe_exchange(&name, &request).unwrap();
        assert_eq!(
            discord::parse_reply(&reply),
            DiscordAccount::SignedIn {
                name: "Example".to_string()
            }
        );
        let received = server.join().unwrap();
        assert_eq!(received, request[PIPE_HEADER_BYTES..]);
    }

    #[test]
    fn gives_up_on_a_pipe_that_stays_silent() {
        let name = unique("silent");
        let server = serve_pipe(&name, None);
        let platform = WindowsPlatform::new();
        let started = Instant::now();
        assert_eq!(
            platform.pipe_exchange(&name, &[0, 0, 0, 0, 0, 0, 0, 0]),
            None
        );
        assert!(started.elapsed() >= PIPE_TIMEOUT);
        assert!(started.elapsed() < PIPE_TIMEOUT + Duration::from_secs(1));
        server.join().unwrap();
        assert_eq!(platform.pipe_exchange(&unique("missing"), &[0; 8]), None);
    }

    #[test]
    fn reads_a_file_from_an_offset() {
        let file = std::env::temp_dir().join(unique("log.txt"));
        std::fs::write(&file, "one\ntwo\n").unwrap();
        let path = file.to_string_lossy().into_owned();
        let platform = WindowsPlatform::new();
        assert_eq!(platform.file_len(&path), Some(8));
        assert_eq!(platform.read_from(&path, 4), Some(b"two\n".to_vec()));
        assert_eq!(platform.read_from(&path, 20), Some(Vec::new()));
        assert_eq!(platform.file_len(&format!("{path}.missing")), None);
        let _ = std::fs::remove_file(&file);
    }

    fn shortcut_target(link: &str) -> Option<String> {
        use windows::Win32::System::Com::STGM_READ;
        unsafe {
            let initialized = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let read = || -> windows::core::Result<String> {
                let shortcut: IShellLinkW =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                shortcut
                    .cast::<IPersistFile>()?
                    .Load(&HSTRING::from(link), STGM_READ)?;
                let mut buffer = [0u16; IMAGE_PATH_UNITS];
                shortcut.GetPath(&mut buffer, null_mut(), 0)?;
                Ok(from_wide(&buffer))
            };
            let target = read().ok();
            if initialized {
                CoUninitialize();
            }
            target
        }
    }

    #[test]
    fn creates_a_shortcut_that_points_to_the_program() {
        let base = std::env::temp_dir().join(unique("shortcut"));
        std::fs::create_dir_all(&base).unwrap();
        let target = long_path(&std::env::current_exe().unwrap());
        let link = format!("{}\\GVMP Launcher.lnk", long_path(&base));
        let platform = WindowsPlatform::new();

        assert_eq!(
            platform.create_shortcut(&link, &target, "GVMP Launcher"),
            Ok(())
        );
        assert!(platform.file_exists(&link));
        let stored = shortcut_target(&link).unwrap();
        assert!(stored.eq_ignore_ascii_case(&target), "{stored} != {target}");
        assert_eq!(
            platform.create_shortcut(&link, &target, "GVMP Launcher"),
            Ok(())
        );
        assert!(platform
            .create_shortcut(
                &format!("{}\\missing\\x.lnk", long_path(&base)),
                &target,
                "x"
            )
            .is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn finds_the_desktop_folder() {
        let platform = WindowsPlatform::new();
        let desktop = platform.known_dir(KnownDir::Desktop).unwrap();
        assert!(platform.dir_exists(&desktop), "{desktop}");
    }

    #[test]
    #[ignore]
    fn sleeper() {
        std::thread::sleep(Duration::from_secs(60));
    }

    fn long_path(path: &Path) -> String {
        let full = std::fs::canonicalize(path).unwrap();
        let text = full.to_string_lossy();
        winpath::normalize(text.strip_prefix("\\\\?\\").unwrap_or(&text))
    }

    fn short_path(path: &str) -> String {
        let mut buffer = [0u16; IMAGE_PATH_UNITS];
        let len = unsafe { GetShortPathNameW(&HSTRING::from(path), Some(&mut buffer)) } as usize;
        assert!(len > 0 && len < buffer.len());
        String::from_utf16(&buffer[..len]).unwrap()
    }

    struct Sleeper {
        child: std::process::Child,
    }

    impl Drop for Sleeper {
        fn drop(&mut self) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }

    #[test]
    fn ends_only_fivem_and_leaves_other_apps_in_its_folder_running() {
        let base = std::env::temp_dir().join(unique("processes"));
        let inside = base.join(r"FiveM\FiveM.app\data\cache\subprocess");
        std::fs::create_dir_all(&inside).unwrap();
        std::fs::create_dir_all(base.join("Other")).unwrap();
        let spawn = |name| {
            let exe = inside.join(name);
            std::fs::copy(std::env::current_exe().unwrap(), &exe).unwrap();
            let child = std::process::Command::new(&exe)
                .args(["--exact", "platform::windows::tests::sleeper", "--ignored"])
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            Sleeper { child }
        };
        let mut game = spawn("FiveM_b3889_GTAProcess.exe");
        let mut unrelated = spawn("FiveM_Unrelated.exe");

        let platform = WindowsPlatform::new();
        let folder = long_path(&base.join("FiveM"));
        let other = long_path(&base.join("Other"));
        let deadline = Instant::now() + Duration::from_secs(10);
        while platform.processes_in(&folder) == 0 && Instant::now() < deadline {
            assert_eq!(game.child.try_wait().unwrap(), None, "game helper exited");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(
            platform.processes_in(&folder),
            1,
            "expected one game in {folder}, got image {:?}",
            image_path(game.child.as_raw_handle())
        );
        assert_eq!(platform.processes_in(&short_path(&folder)), 1);
        assert_eq!(platform.processes_in(&other), 0);

        platform.terminate_in(&other);
        platform.close_windows_in(&folder);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(platform.processes_in(&folder), 1);

        platform.terminate_in(&folder);
        let status = game.child.wait().unwrap();
        assert_eq!(status.code(), Some(1));
        assert_eq!(platform.processes_in(&folder), 0);
        assert!(unrelated.child.try_wait().unwrap().is_none());
        drop(unrelated);
        let _ = std::fs::remove_dir_all(&base);
    }
}
