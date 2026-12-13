use crate::model::wide;
use serde::{Deserialize, Serialize};
use std::{
    env,
    ffi::{OsStr, c_void},
    fmt, fs,
    io::{self, Read, Seek, Write},
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    process::{self, Child, Command, Stdio},
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_INVALID_PARAMETER, GetLastError, HANDLE,
        WAIT_OBJECT_0,
    },
    Networking::WinHttp::*,
    Security::Cryptography::{
        BCRYPT_ALG_HANDLE, BCRYPT_HASH_HANDLE, BCRYPT_SHA256_ALGORITHM,
        BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptCloseAlgorithmProvider, BCryptCreateHash,
        BCryptDestroyHash, BCryptFinishHash, BCryptGenRandom, BCryptHashData,
        BCryptOpenAlgorithmProvider,
    },
    Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        MoveFileExW,
    },
    System::Threading::{
        CreateMutexW, OpenMutexW, OpenProcess, PROCESS_SYNCHRONIZE, SYNCHRONIZATION_SYNCHRONIZE,
        WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW},
};

const API_HOST: &str = "api.github.com";
const REPOSITORY: &str = "Smikee7/yolo4ka";
const RELEASES: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases");
pub const RELEASE_PAGE: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/latest");
const VERSIONED_DOWNLOAD: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/releases/download/v");
const ASSET: &str = if cfg!(target_arch = "x86") {
    "elochka-x86.exe"
} else {
    "elochka.exe"
};
const PE_MACHINE: u16 = if cfg!(target_arch = "x86") {
    0x014c
} else {
    0x8664
};
const MAX_ASSET: u32 = 32 * 1024 * 1024;
const CHECK_INTERVAL: i64 = 24 * 60 * 60;
const LOCK: &str = "Local\\Elochka.Updating";
const STAGE_PREFIX: &str = ".elochka-update-";
const HELPER: &str = "update-helper.exe";
const PAYLOAD: &str = "download.exe";
const BACKUP: &str = "previous.exe";
const APPLY: &str = "--elochka-apply-update";
const RESTART: &str = "--elochka-after-update";
const READY: &[u8] = b"ELOCHKA-UPDATE-READY\n";
const START_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Version(u32, u32, u32);

impl Version {
    fn parse(input: &str) -> Option<Self> {
        let mut parts = input.split('.');
        let mut part = || {
            let text = parts.next()?;
            if text.is_empty()
                || !text.bytes().all(|byte| byte.is_ascii_digit())
                || text.len() > 1 && text.starts_with('0')
            {
                return None;
            }
            text.parse().ok()
        };
        let version = Self(part()?, part()?, part()?);
        parts.next().is_none().then_some(version)
    }

    fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).expect("three-part application version")
    }
}

impl fmt::Display for Version {
    fn fmt(&self, format: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(format, "{}.{}.{}", self.0, self.1, self.2)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct Release {
    pub version: Version,
    #[serde(default)]
    machine: u16,
    size: u32,
    digest: [u8; 32],
}

impl Release {
    fn download_url(self) -> String {
        format!("{RELEASES}/download/v{}/{}", self.version, ASSET)
    }

    fn is_installable(self) -> bool {
        self.machine == PE_MACHINE && self.version > Version::current() && self.size <= MAX_ASSET
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub automatic: bool,
    pub checked_at: Option<i64>,
    pub available: Option<Release>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            automatic: true,
            checked_at: None,
            available: None,
        }
    }
}

impl Preferences {
    // One profile may be shared by x86 and x64. A cached checksum belongs to
    // one executable only; untagged legacy entries also require a fresh check.
    pub fn clear_incompatible_release(&mut self) {
        if self
            .available
            .is_some_and(|release| release.machine != PE_MACHINE)
        {
            self.available = None;
            self.checked_at = None;
        }
    }

    pub fn due(&self, now: i64) -> bool {
        self.automatic
            && self.checked_at.is_none_or(|checked| {
                checked > now || now.saturating_sub(checked) >= CHECK_INTERVAL
            })
    }

    pub fn available(&self) -> Option<Release> {
        self.available.filter(|release| release.is_installable())
    }
}

pub enum Work {
    Checked {
        manual: bool,
        result: io::Result<Option<Release>>,
    },
    Installed(io::Result<()>),
}

pub fn start<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> io::Result<Receiver<T>> {
    let (send, result) = mpsc::channel();
    thread::Builder::new()
        .name("elochka-update".into())
        .spawn(move || {
            let _ = send.send(job());
        })?;
    Ok(result)
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    state: String,
    size: u32,
    digest: Option<String>,
    browser_download_url: String,
}

pub fn check() -> io::Result<Option<Release>> {
    check_version(Version::current())
}

fn check_version(current: Version) -> io::Result<Option<Release>> {
    let url = format!("https://{API_HOST}/repos/{REPOSITORY}/releases/latest");
    match http_get(&url, 512 * 1024, true).and_then(|body| parse_release(&body, current)) {
        Ok(release) => Ok(release),
        Err(api_error) => check_public_release(current).map_err(|page_error| {
            problem(&format!(
                "Не удалось получить версию с GitHub.\n{api_error}\n{page_error}"
            ))
        }),
    }
}

fn check_public_release(current: Version) -> io::Result<Option<Release>> {
    let session = http_session()?;
    let checksum_link = format!("{RELEASES}/latest/download/{ASSET}.sha256");
    let response = match send_request(&session, &checksum_link, "HEAD", false) {
        Ok(response) if (502..=504).contains(&response.status) => {
            drop(response);
            send_request(&session, &checksum_link, "HEAD", false)?
        }
        Err(error) if retryable(&error) => send_request(&session, &checksum_link, "HEAD", false)?,
        result => result?,
    };
    if !is_redirect(response.status) {
        return Err(problem(&format!(
            "Файл контрольной суммы на GitHub вернул HTTP {}.",
            response.status
        )));
    }
    let version = parse_checksum_location(&redirect(&response.request)?)?;
    if version <= current {
        return Ok(None);
    }
    let mut release = Release {
        machine: PE_MACHINE,
        version,
        // The checksum file does not supply the size of the executable.
        size: 0,
        digest: [0; 32],
    };
    let checksum = http_get(&format!("{}.sha256", release.download_url()), 1024, false)?;
    release.digest = parse_checksum(&checksum)?;
    Ok(Some(release))
}

fn parse_checksum_location(location: &str) -> io::Result<Version> {
    let suffix = format!("/{ASSET}.sha256");
    let prefix = VERSIONED_DOWNLOAD
        .strip_prefix("https://github.com")
        .expect("GitHub download path");
    location
        .strip_prefix("https://github.com")
        .unwrap_or(location)
        .strip_prefix(prefix)
        .and_then(|tail| tail.strip_suffix(&suffix))
        .and_then(Version::parse)
        .ok_or_else(|| problem("GitHub не указал подходящий тег файла обновления."))
}

fn parse_checksum(bytes: &[u8]) -> io::Result<[u8; 32]> {
    parse_asset_checksum(bytes, ASSET)
}

fn parse_asset_checksum(bytes: &[u8], asset: &str) -> io::Result<[u8; 32]> {
    let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
    let mut tokens = text.split_whitespace();
    let digest = tokens.next().and_then(decode_digest);
    digest
        .filter(|_| tokens.next() == Some(asset) && tokens.next().is_none())
        .ok_or_else(|| problem("Контрольная сумма релиза GitHub имеет неверный формат."))
}

fn parse_release(bytes: &[u8], current: Version) -> io::Result<Option<Release>> {
    let source: GitHubRelease = serde_json::from_slice(bytes)?;
    if source.draft || source.prerelease {
        return Ok(None);
    }
    let version = source
        .tag_name
        .strip_prefix('v')
        .and_then(Version::parse)
        .ok_or_else(|| problem("В релизе GitHub указан неподдерживаемый номер версии."))?;
    if version <= current {
        return Ok(None);
    }
    let mut assets = source.assets.iter().filter(|asset| asset.name == ASSET);
    let asset = assets
        .next()
        .filter(|asset| {
            assets.next().is_none()
                && asset.state == "uploaded"
                && (1..=MAX_ASSET).contains(&asset.size)
        })
        .ok_or_else(|| problem(&format!("В релизе GitHub отсутствует файл {ASSET}.")))?;
    let digest = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .and_then(decode_digest)
        .ok_or_else(|| problem("В релизе GitHub нет контрольной суммы SHA-256."))?;
    let release = Release {
        machine: PE_MACHINE,
        version,
        size: asset.size,
        digest,
    };
    if asset.browser_download_url != release.download_url() {
        return Err(problem(
            "Адрес файла обновления не совпадает с адресом релиза.",
        ));
    }
    Ok(Some(release))
}

fn decode_digest(text: &str) -> Option<[u8; 32]> {
    if text.len() != 64 || !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let mut digest = [0; 32];
    for (index, byte) in digest.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16).ok()?;
    }
    Some(digest)
}

fn encode_hex(bytes: &[u8]) -> String {
    use fmt::Write;
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(output, "{byte:02x}");
    }
    output
}

fn verify(bytes: &[u8], expected_digest: [u8; 32]) -> io::Result<()> {
    verify_stream(bytes, expected_digest)
}

fn executable_machine(bytes: &[u8]) -> Option<u16> {
    if bytes.get(..2)? != b"MZ" {
        return None;
    }
    let offset = u32::from_le_bytes(bytes.get(60..64)?.try_into().ok()?) as usize;
    let header = bytes.get(offset..)?.get(..26)?;
    if offset < 64 || &header[..4] != b"PE\0\0" {
        return None;
    }
    let machine = u16::from_le_bytes(header[4..6].try_into().ok()?);
    let optional = u16::from_le_bytes(header[24..26].try_into().ok()?);
    matches!((machine, optional), (0x014c, 0x010b) | (0x8664, 0x020b)).then_some(machine)
}

fn verify_executable(bytes: &[u8], expected_digest: [u8; 32]) -> io::Result<()> {
    verify(bytes, expected_digest)?;
    if executable_machine(bytes) != Some(PE_MACHINE) {
        return Err(problem(
            "Архитектура файла обновления не подходит этой сборке.",
        ));
    }
    Ok(())
}

fn problem(message: &str) -> io::Error {
    io::Error::other(message)
}

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(handle: *mut c_void) -> io::Result<Self> {
        if handle.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn win32(status: i32) -> io::Result<()> {
    if status == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

fn https_target(url: &str, metadata: bool) -> io::Result<(&str, &str)> {
    let (host, path) = url
        .strip_prefix("https://")
        .and_then(|address| address.split_once('/'))
        .filter(|(host, path)| {
            !path
                .bytes()
                .any(|byte| byte <= b' ' || matches!(byte, b'\\' | b'#'))
                && if metadata {
                    *host == API_HOST
                } else {
                    matches!(
                        *host,
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                }
        })
        .ok_or_else(|| problem("GitHub перенаправил запрос на неподдерживаемый адрес."))?;
    Ok((host, path))
}

fn http_session() -> io::Result<HttpHandle> {
    let agent = wide(concat!("Elochka/", env!("CARGO_PKG_VERSION")));
    let open =
        |access| HttpHandle::new(unsafe { WinHttpOpen(agent.as_ptr(), access, null(), null(), 0) });
    let session = match open(WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY) {
        Err(error) if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) => {
            let session = open(WINHTTP_ACCESS_TYPE_DEFAULT_PROXY)?;
            let protocols = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2;
            win32(unsafe {
                WinHttpSetOption(
                    session.0,
                    WINHTTP_OPTION_SECURE_PROTOCOLS,
                    (&raw const protocols).cast(),
                    size_of_val(&protocols) as u32,
                )
            })?;
            session
        }
        result => result?,
    };
    win32(unsafe { WinHttpSetTimeouts(session.0, 10_000, 12_000, 12_000, 18_000) })?;
    Ok(session)
}

struct Response {
    request: HttpHandle,
    _connection: HttpHandle,
    status: u32,
}

fn send_request(
    session: &HttpHandle,
    url: &str,
    method: &str,
    metadata: bool,
) -> io::Result<Response> {
    let headers = if metadata {
        wide("Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n")
    } else {
        wide("Accept: application/octet-stream\r\n")
    };
    let (host, path) = https_target(url, metadata)?;
    let connection = HttpHandle::new(unsafe {
        WinHttpConnect(
            session.0,
            wide(host).as_ptr(),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        )
    })?;
    let path = wide(&format!("/{path}"));
    let request = HttpHandle::new(unsafe {
        WinHttpOpenRequest(
            connection.0,
            wide(method).as_ptr(),
            path.as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        )
    })?;
    let policy = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
    win32(unsafe {
        WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&raw const policy).cast(),
            size_of::<u32>() as u32,
        )
    })?;
    win32(unsafe { WinHttpSendRequest(request.0, headers.as_ptr(), u32::MAX, null(), 0, 0, 0) })?;
    win32(unsafe { WinHttpReceiveResponse(request.0, null_mut()) })?;
    let mut status = 0u32;
    let mut length = size_of::<u32>() as u32;
    win32(unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&raw mut status).cast(),
            &mut length,
            null_mut(),
        )
    })?;
    Ok(Response {
        request,
        _connection: connection,
        status,
    })
}

fn is_redirect(status: u32) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

fn http_get(url: &str, limit: usize, metadata: bool) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    http_get_into(
        url,
        limit,
        metadata,
        Some(Duration::from_secs(65)),
        &mut bytes,
        |_| Ok(()),
    )?;
    Ok(bytes)
}

fn http_get_into(
    url: &str,
    limit: usize,
    metadata: bool,
    timeout: Option<Duration>,
    output: &mut impl Write,
    progress: impl FnMut(usize) -> io::Result<()>,
) -> io::Result<usize> {
    let session = http_session()?;
    let deadline = timeout.map(|limit| Instant::now() + limit);
    let mut url = url.to_owned();
    for _ in 0..4 {
        let response = send_request(&session, &url, "GET", metadata)?;
        if response.status == 200 {
            return read_response(&response.request, limit, deadline, output, progress);
        }
        if !metadata && is_redirect(response.status) {
            url = redirect(&response.request)?;
            continue;
        }
        return Err(problem(&format!("GitHub вернул HTTP {}.", response.status)));
    }
    Err(problem(
        "Слишком много перенаправлений при загрузке обновления.",
    ))
}

fn redirect(request: &HttpHandle) -> io::Result<String> {
    let mut value = [0u16; 4096];
    let mut bytes = size_of_val(&value) as u32;
    win32(unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_LOCATION,
            null(),
            value.as_mut_ptr().cast(),
            &mut bytes,
            null_mut(),
        )
    })?;
    let length = (bytes as usize / 2).min(value.len());
    let end = value[..length]
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(length);
    String::from_utf16(&value[..end]).map_err(io::Error::other)
}

fn read_response(
    request: &HttpHandle,
    limit: usize,
    deadline: Option<Instant>,
    output: &mut impl Write,
    mut progress: impl FnMut(usize) -> io::Result<()>,
) -> io::Result<usize> {
    let mut total = 0;
    let mut buffer = [0u8; 32 * 1024];
    while deadline.is_none_or(|end| Instant::now() < end) {
        progress(total)?;
        let mut read = 0;
        win32(unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )
        })?;
        if read == 0 {
            return Ok(total);
        }
        total += read as usize;
        if total > limit {
            return Err(problem("Файл обновления превышает ожидаемый размер."));
        }
        output.write_all(&buffer[..read as usize])?;
    }
    Err(problem("Истекло время загрузки обновления."))
}

struct ProcessHandle(HANDLE);

impl Drop for ProcessHandle {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

pub fn launching_update() -> bool {
    let lock = unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide(LOCK).as_ptr()) };
    if lock.is_null() {
        false
    } else {
        drop(ProcessHandle(lock));
        true
    }
}

fn lock_update() -> io::Result<ProcessHandle> {
    unsafe {
        let handle = CreateMutexW(null(), 0, wide(LOCK).as_ptr());
        if handle.is_null() {
            return Err(io::Error::last_os_error());
        }
        let existing = GetLastError() == ERROR_ALREADY_EXISTS;
        let lock = ProcessHandle(handle);
        if existing {
            Err(problem("Обновление уже выполняется."))
        } else {
            Ok(lock)
        }
    }
}

fn wait_process(pid: u32) -> io::Result<()> {
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        return if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            Ok(())
        } else {
            Err(error)
        };
    }
    let handle = ProcessHandle(handle);
    let result = unsafe { WaitForSingleObject(handle.0, 45_000) };
    if result == WAIT_OBJECT_0 {
        Ok(())
    } else {
        Err(problem(
            "Предыдущий процесс «Ёлочки» не завершился вовремя.",
        ))
    }
}

fn make_stage(parent: &Path) -> io::Result<PathBuf> {
    let mut nonce = [0; 12];
    if unsafe {
        BCryptGenRandom(
            null_mut(),
            nonce.as_mut_ptr(),
            nonce.len() as u32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return Err(problem("Не удалось создать папку обновления."));
    }
    let folder = parent.join(format!("{STAGE_PREFIX}{}", encode_hex(&nonce)));
    fs::create_dir(&folder)?;
    Ok(folder)
}

fn valid_stage(folder: &Path, exe: &Path) -> bool {
    folder.is_absolute()
        && exe.is_absolute()
        && folder.parent() == exe.parent()
        && folder
            .file_name()
            .and_then(OsStr::to_str)
            .and_then(|name| name.strip_prefix(STAGE_PREFIX))
            .is_some_and(|nonce| nonce.len() == 24 && nonce.bytes().all(|b| b.is_ascii_hexdigit()))
        && fs::symlink_metadata(folder).is_ok_and(|metadata| {
            metadata.is_dir() && metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
        })
}

fn clean_stage(folder: &Path) {
    for name in [PAYLOAD, BACKUP, HELPER] {
        let _ = fs::remove_file(folder.join(name));
    }
    let _ = fs::remove_dir(folder);
}

pub fn install(release: Release) -> io::Result<()> {
    if !release.is_installable() {
        return Err(problem("Версия обновления больше не подходит."));
    }
    let limit = if release.size == 0 {
        MAX_ASSET
    } else {
        release.size
    };
    let bytes = download(release, limit)?;
    if bytes.is_empty() || release.size != 0 && bytes.len() != release.size as usize {
        return Err(problem("Не удалось скачать файл обновления целиком."));
    }
    verify_executable(&bytes, release.digest)?;
    stage_and_launch(&bytes, release.digest)
}

pub fn download_companion(
    asset: &str,
    size: usize,
    expected_sha256: &str,
    output: &mut fs::File,
    progress: impl FnMut(usize) -> io::Result<()>,
) -> io::Result<()> {
    let url = format!("{RELEASES}/download/v{}/{asset}", Version::current());
    let checksum = http_get(&format!("{url}.sha256"), 1024, false)?;
    let digest = parse_asset_checksum(&checksum, asset)?;
    if Some(digest) != decode_digest(expected_sha256) {
        return Err(problem(
            "Эта версия пакета не подходит для установленной «Ёлочки».",
        ));
    }
    let received = http_get_into(
        &url, size, false,
        // The large pack may need more than 15 min. Keep WinHTTP's
        // per-receive timeout and cancellation, not a whole-file deadline.
        None, output, progress,
    )?;
    if received != size {
        return Err(problem("Не удалось скачать пакет анимаций целиком."));
    }
    Ok(())
}

pub fn verify_companion(output: &mut fs::File, expected_sha256: &str) -> io::Result<()> {
    output.rewind()?;
    let expected = decode_digest(expected_sha256)
        .ok_or_else(|| problem("Неверная контрольная сумма пакета."))?;
    verify_stream(output, expected)
}

struct StreamHash {
    algorithm: BCRYPT_ALG_HANDLE,
    hash: BCRYPT_HASH_HANDLE,
}

impl Drop for StreamHash {
    fn drop(&mut self) {
        unsafe {
            if !self.hash.is_null() {
                BCryptDestroyHash(self.hash);
            }
            if !self.algorithm.is_null() {
                BCryptCloseAlgorithmProvider(self.algorithm, 0);
            }
        }
    }
}

fn verify_stream(mut input: impl Read, expected: [u8; 32]) -> io::Result<()> {
    let mut state = StreamHash {
        algorithm: null_mut(),
        hash: null_mut(),
    };
    let check = |status| {
        if status == 0 {
            Ok(())
        } else {
            Err(problem("Windows не смогла вычислить SHA-256."))
        }
    };
    unsafe {
        check(BCryptOpenAlgorithmProvider(
            &mut state.algorithm,
            BCRYPT_SHA256_ALGORITHM,
            null(),
            0,
        ))?;
        check(BCryptCreateHash(
            state.algorithm,
            &mut state.hash,
            null_mut(),
            0,
            null(),
            0,
            0,
        ))?;
    }
    let mut buffer = [0; 64 * 1024];
    loop {
        let read = input.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        check(unsafe { BCryptHashData(state.hash, buffer.as_ptr(), read as u32, 0) })?;
    }
    let mut actual = [0; 32];
    check(unsafe { BCryptFinishHash(state.hash, actual.as_mut_ptr(), actual.len() as u32, 0) })?;
    if actual != expected {
        return Err(problem("Контрольная сумма файла не совпала."));
    }
    Ok(())
}

fn download(release: Release, limit: u32) -> io::Result<Vec<u8>> {
    let url = release.download_url();
    match http_get(&url, limit as usize, false) {
        Err(error) if retryable(&error) => http_get(&url, limit as usize, false),
        result => result,
    }
}

fn retryable(error: &io::Error) -> bool {
    error.raw_os_error().is_some_and(|code| {
        matches!(
            code as u32,
            ERROR_WINHTTP_TIMEOUT | ERROR_WINHTTP_CANNOT_CONNECT | ERROR_WINHTTP_CONNECTION_ERROR
        )
    })
}

fn stage_and_launch(bytes: &[u8], digest: [u8; 32]) -> io::Result<()> {
    let exe = env::current_exe()?;
    let parent = exe
        .parent()
        .ok_or_else(|| problem("Папка «Ёлочки» не найдена."))?;
    let folder = make_stage(parent)?;
    let result = (|| {
        let mut payload = fs::File::create_new(folder.join(PAYLOAD))?;
        payload.write_all(bytes)?;
        payload.sync_all()?;
        drop(payload);
        let helper = folder.join(HELPER);
        fs::copy(&exe, &helper)?;
        let mut child = Command::new(helper)
            .arg(APPLY)
            .arg(&exe)
            .arg(process::id().to_string())
            .arg(encode_hex(&digest))
            .current_dir(parent)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        await_ready(&mut child)
    })();
    if result.is_err() {
        clean_stage(&folder);
    }
    result
}

fn ready() -> io::Result<()> {
    let mut output = io::stdout().lock();
    output.write_all(READY)?;
    output.flush()
}

fn await_ready(child: &mut Child) -> io::Result<()> {
    let mut output = child
        .stdout
        .take()
        .ok_or_else(|| problem("Нет связи с новым процессом."))?;
    let (send, result) = mpsc::channel();
    thread::spawn(move || {
        let mut marker = [0; READY.len()];
        let live = output.read_exact(&mut marker).is_ok() && marker == READY;
        let _ = send.send(live);
    });
    if result.recv_timeout(START_TIMEOUT) == Ok(true) {
        Ok(())
    } else {
        let _ = child.kill();
        let _ = child.wait();
        Err(problem("Новый процесс «Ёлочки» не подтвердил запуск."))
    }
}

fn replace_file(replacement: &Path, target: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let terminated = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain([0])
            .collect::<Vec<_>>()
    };
    let source = terminated(replacement);
    let target = terminated(target);
    win32(unsafe {
        MoveFileExW(
            source.as_ptr(),
            target.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    })
}

fn restart(exe: &Path, folder: &Path, confirm: bool) -> io::Result<()> {
    let mut command = Command::new(exe);
    command
        .arg(RESTART)
        .arg(folder)
        .arg(process::id().to_string())
        .arg(if confirm { "ready" } else { "cleanup" })
        .current_dir(
            exe.parent()
                .ok_or_else(|| problem("Папка «Ёлочки» не найдена."))?,
        )
        .stdin(Stdio::null())
        .stdout(if confirm {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stderr(Stdio::null());
    let mut child = command.spawn()?;
    if confirm {
        await_ready(&mut child)?;
    }
    Ok(())
}

fn apply(exe: &Path, pid: u32, digest: [u8; 32]) -> io::Result<()> {
    let helper = env::current_exe()?;
    let folder = helper
        .parent()
        .ok_or_else(|| problem("Папка обновления не найдена."))?;
    if helper.file_name() != Some(OsStr::new(HELPER)) || !valid_stage(folder, exe) || pid == 0 {
        return Err(problem("Недопустимая папка обновления."));
    }
    let _lock = lock_update()?;
    let payload = folder.join(PAYLOAD);
    let backup = folder.join(BACKUP);
    let mut bytes = Vec::new();
    fs::File::open(&payload)?
        .take(u64::from(MAX_ASSET) + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_ASSET as usize {
        return Err(problem("Файл обновления превышает допустимый размер."));
    }
    verify_executable(&bytes, digest)?;
    fs::copy(exe, &backup)?;
    ready()?;
    let result = finish_install(exe, folder, &payload, &backup, pid);
    if let Err(error) = &result {
        unsafe {
            MessageBoxW(
                null_mut(),
                wide(&format!("Не удалось установить обновление.\n{error}")).as_ptr(),
                wide("Ёлочка").as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }
    result
}

fn finish_install(
    exe: &Path,
    folder: &Path,
    payload: &Path,
    backup: &Path,
    pid: u32,
) -> io::Result<()> {
    wait_process(pid)?;
    if let Err(error) = replace_file(payload, exe) {
        restart(exe, folder, false)?;
        return Err(error);
    }
    if let Err(error) = restart(exe, folder, true) {
        if let Err(rollback) = replace_file(backup, exe) {
            return Err(problem(&format!(
                "Не удалось запустить новую версию и восстановить предыдущую.\n\
                 Предыдущий файл сохранён в {}.\n{rollback}",
                backup.display()
            )));
        }
        restart(exe, folder, false)?;
        return Err(error);
    }
    Ok(())
}

pub enum Startup {
    Normal,
    Apply(io::Result<()>),
    Restart {
        folder: PathBuf,
        helper: u32,
        confirm: bool,
    },
}

impl Startup {
    pub fn from_args() -> Self {
        let mut args = env::args_os().skip(1);
        let Some(argument) = args.next() else {
            return Self::Normal;
        };
        let read_pid = |value: std::ffi::OsString| value.to_str()?.parse::<u32>().ok();
        if argument == APPLY {
            let mut apply_args = || -> Option<_> {
                let exe = PathBuf::from(args.next()?);
                let pid = read_pid(args.next()?)?;
                let digest = decode_digest(args.next()?.to_str()?)?;
                args.next().is_none().then_some((exe, pid, digest))
            };
            return Self::Apply(
                apply_args()
                    .ok_or_else(|| problem("Недопустимые параметры обновления."))
                    .and_then(|(exe, pid, digest)| apply(&exe, pid, digest)),
            );
        }
        if argument == RESTART {
            let mut restart_args = || -> Option<_> {
                let folder = PathBuf::from(args.next()?);
                let helper = read_pid(args.next()?)?;
                let confirm = match args.next()?.to_str()? {
                    "ready" => true,
                    "cleanup" => false,
                    _ => return None,
                };
                let exe = env::current_exe().ok()?;
                (args.next().is_none() && helper != 0 && valid_stage(&folder, &exe)).then_some(
                    Self::Restart {
                        folder,
                        helper,
                        confirm,
                    },
                )
            };
            return restart_args().unwrap_or(Self::Normal);
        }
        Self::Normal
    }

    pub fn started(&self) -> io::Result<()> {
        if let Self::Restart {
            folder,
            helper,
            confirm,
        } = self
        {
            if *confirm {
                ready()?;
            }
            let folder = folder.clone();
            let helper = *helper;
            thread::spawn(move || {
                if wait_process(helper).is_ok() {
                    clean_stage(&folder);
                }
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const HASH: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    fn release() -> Value {
        json!({
            "tag_name": "v0.5.10",
            "draft": false,
            "prerelease": false,
            "assets": [{
                "name": ASSET,
                "state": "uploaded",
                "size": 3,
                "digest": format!("sha256:{HASH}"),
                "browser_download_url": format!("{RELEASES}/download/v0.5.10/{ASSET}")
            }]
        })
    }

    fn parse(value: &Value) -> io::Result<Option<Release>> {
        parse_release(&serde_json::to_vec(value)?, Version(0, 5, 2))
    }

    #[test]
    fn selects_only_newer_stable_releases() {
        let mut document = release();
        assert_eq!(
            parse(&document).unwrap().unwrap().version,
            Version(0, 5, 10)
        );
        document["tag_name"] = json!("v0.5.1");
        assert!(parse(&document).unwrap().is_none());
        document["tag_name"] = json!("v0.6.0-beta");
        document["prerelease"] = json!(true);
        assert!(parse(&document).unwrap().is_none());
    }

    #[test]
    fn rejects_unknown_urls_and_unverifiable_or_oversized_assets() {
        let mut document = release();
        document["assets"][0]["browser_download_url"] = json!("https://example.org/app.exe");
        assert!(parse(&document).is_err());
        document = release();
        document["assets"][0]["digest"] = Value::Null;
        assert!(parse(&document).is_err());
        document = release();
        document["assets"][0]["size"] = json!(MAX_ASSET + 1);
        assert!(parse(&document).is_err());
        assert!(https_target("http://github.com/file", false).is_err());
        assert!(https_target("https://github.com@invalid.test/file", false).is_err());
        assert!(https_target("https://github.com.invalid.test/file", false).is_err());
        assert!(https_target("https://release-assets.githubusercontent.com/file", false).is_ok());
    }

    #[test]
    fn verifies_the_downloaded_bytes_with_windows_sha256() {
        let digest = decode_digest(HASH).unwrap();
        assert!(verify(b"abc", digest).is_ok());
        assert!(verify(b"abcd", digest).is_err());
    }

    #[test]
    fn companion_hash_can_be_checked_across_multiple_reads() {
        let data = vec![b'a'; 1_000_000];
        let digest =
            decode_digest("cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0")
                .unwrap();
        verify_stream(data.as_slice(), digest).unwrap();
        assert!(verify_stream(&data[..data.len() - 1], digest).is_err());
    }

    #[test]
    fn updater_requires_the_running_architecture() {
        let current = fs::read(env::current_exe().unwrap()).unwrap();
        assert_eq!(executable_machine(&current), Some(PE_MACHINE));
        assert_eq!(executable_machine(b"MZ"), None);
        let checksum = [0; 32];
        assert!(verify_executable(&current, checksum).is_err());
        let mut other = current;
        let header = u32::from_le_bytes(other[60..64].try_into().unwrap()) as usize;
        let (machine, magic) = if PE_MACHINE == 0x014c {
            (0x8664_u16, 0x020b_u16)
        } else {
            (0x014c, 0x010b)
        };
        other[header + 4..header + 6].copy_from_slice(&machine.to_le_bytes());
        other[header + 24..header + 26].copy_from_slice(&magic.to_le_bytes());
        assert_eq!(executable_machine(&other), Some(machine));
        let mut hash = [0; 32];
        let mut state = StreamHash {
            algorithm: null_mut(),
            hash: null_mut(),
        };
        unsafe {
            assert_eq!(
                BCryptOpenAlgorithmProvider(
                    &mut state.algorithm,
                    BCRYPT_SHA256_ALGORITHM,
                    null(),
                    0
                ),
                0
            );
            assert_eq!(
                BCryptCreateHash(
                    state.algorithm,
                    &mut state.hash,
                    null_mut(),
                    0,
                    null(),
                    0,
                    0
                ),
                0
            );
            assert_eq!(
                BCryptHashData(state.hash, other.as_ptr(), other.len() as u32, 0),
                0
            );
            assert_eq!(
                BCryptFinishHash(state.hash, hash.as_mut_ptr(), hash.len() as u32, 0),
                0
            );
        }
        assert!(verify_executable(&other, hash).is_err());
    }

    #[test]
    fn public_release_fallback_requires_the_project_tag_and_asset_checksum() {
        assert_eq!(
            parse_checksum_location(&format!("{VERSIONED_DOWNLOAD}0.5.10/{ASSET}.sha256")).unwrap(),
            Version(0, 5, 10)
        );
        assert_eq!(
            parse_checksum_location(&format!(
                "/Smikee7/yolo4ka/releases/download/v0.5.10/{ASSET}.sha256"
            ))
            .unwrap(),
            Version(0, 5, 10)
        );
        assert!(
            parse_checksum_location(&format!(
                "https://invalid.test/Smikee7/yolo4ka/releases/download/v0.5.10/{ASSET}.sha256"
            ))
            .is_err()
        );
        assert!(
            parse_checksum_location(&format!(
                "/Smikee7/yolo4ka/releases/download/v0.5.10-beta/{ASSET}.sha256"
            ))
            .is_err()
        );
        assert_eq!(
            parse_checksum(format!("{HASH}  {ASSET}\r\n").as_bytes()).unwrap(),
            decode_digest(HASH).unwrap()
        );
        assert!(parse_checksum(format!("{HASH}  other.exe\n").as_bytes()).is_err());
    }

    #[test]
    fn releases_are_not_reused_for_another_architecture() {
        let mut options = Preferences {
            checked_at: Some(10),
            available: Some(Release {
                version: Version(99, 0, 0),
                machine: PE_MACHINE,
                size: 1,
                digest: [0; 32],
            }),
            ..Preferences::default()
        };
        options.clear_incompatible_release();
        assert!(options.available().is_some());
        assert!(!options.due(11));
        for machine in [0, PE_MACHINE ^ 1] {
            let mut other = options.clone();
            other.available.as_mut().unwrap().machine = machine;
            assert!(other.available().is_none());
            other.clear_incompatible_release();
            assert!(other.available.is_none());
            assert!(other.due(11));
        }
    }

    #[test]
    fn automatic_checks_follow_the_last_attempt_and_can_be_disabled() {
        let mut options = Preferences::default();
        assert!(options.due(10));
        options.checked_at = Some(10);
        assert!(!options.due(10 + CHECK_INTERVAL - 1));
        assert!(options.due(10 + CHECK_INTERVAL));
        options.automatic = false;
        assert!(!options.due(10 + CHECK_INTERVAL));
    }
}
