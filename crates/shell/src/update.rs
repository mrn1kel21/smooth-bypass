//! Updating. The new version is fetched, checked and tried before anything is replaced. The old file
//! stays next to it, and that old program watches over the first seconds of the new one: if it does not
//! start, everything goes back to how it was.
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{sha256, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_beside(&exe());
}
pub fn clean_beside(exe: &Path) {
    for f in [new(exe), old(exe)] {
        let _ = std::fs::remove_file(f);
    }
}

/// GitHub shows a private repository only to those who have signed in, and `gh` has, if it is there.
/// Smooth U itself never sees a password or a token.
fn gh(args: &[&str]) -> Option<Vec<u8>> {
    let out = Command::new("gh").arg("api").args(args).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).output().ok()?;
    out.status.success().then_some(out.stdout)
}

const MIRROR: &str = "https://smoothu.walifun.com/updates";
pub fn sources() -> &'static str {
    match smooth_core::i18n::language_code() {
        "zh-cn" => "优先检查 GitHub，失败时自动尝试 smoothu.walifun.com。安装前会征求确认。",
        "zh-tw" => "優先檢查 GitHub，失敗時自動嘗試 smoothu.walifun.com。安裝前會徵求確認。",
        _ => "Checks GitHub first, then smoothu.walifun.com if needed. Installation requires confirmation.",
    }
}
pub fn unavailable() -> &'static str {
    match smooth_core::i18n::language_code() {
        "zh-cn" => "GitHub 和备用源均未返回有效更新信息",
        "zh-tw" => "GitHub 和備用來源均未傳回有效更新資訊",
        _ => "Neither GitHub nor the mirror returned valid update information",
    }
}

fn hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut bytes = [0; N];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(bytes)
}
fn valid_signature(payload: &str, signature: &str) -> Option<()> {
    use windows::Win32::Security::Cryptography::*;
    let public = hex::<64>(include_str!("../../../scripts/mirror/update-key.hex").trim())?;
    let signature = hex::<64>(signature)?;
    // BCRYPT_ECCKEY_BLOB: P-256 public key header followed by X and Y.
    let mut blob = Vec::from(BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend_from_slice(&32u32.to_le_bytes());
    blob.extend_from_slice(&public);
    let mut key = BCRYPT_KEY_HANDLE::default();
    let mut digest = [0; 32];
    unsafe {
        BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, payload.as_bytes(), &mut digest).ok().ok()?;
        BCryptImportKeyPair(BCRYPT_ECDSA_P256_ALG_HANDLE, None, BCRYPT_ECCPUBLIC_BLOB, &mut key, &blob, 0).ok().ok()?;
        let ok = BCryptVerifySignature(key, None, &digest, &signature, BCRYPT_FLAGS(0));
        let _ = BCryptDestroyKey(key);
        ok.ok().ok()
    }
}
fn signed_release(document: &str) -> Option<Release> {
    let envelope: serde_json::Value = serde_json::from_str(document).ok()?;
    let payload = envelope["payload"].as_str()?;
    valid_signature(payload, envelope["signature"].as_str()?)?;
    let data: serde_json::Value = serde_json::from_str(payload).ok()?;
    let tag = data["tag"].as_str()?;
    let version = release::Version::parse(tag)?;
    let size = data["size"].as_u64()?;
    let sum = data["sha256"].as_str()?;
    hex::<32>(sum)?;
    if data["repo"].as_str() != Some(REPO) || tag != format!("v{version}") || !(1..=LARGEST).contains(&size) {
        return None;
    }
    Some(Release {
        version,
        mirrored: true,
        notes: release::notes(data["notes"].as_str()?),
        size,
        sum: sum.to_owned(),
        api: String::new(),
        url: format!("https://github.com/{REPO}/releases/download/{tag}/Smooth-U.exe"),
        page: format!("https://github.com/{REPO}/releases/tag/{tag}"),
    })
}

fn latest(mut get: impl FnMut(&str) -> Option<String>) -> Option<Release> {
    get(&format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .and_then(|s| release::read(&s))
        .or_else(|| get(&format!("{MIRROR}/latest.json")).and_then(|s| signed_release(&s)))
        .filter(|r| r.version >= release::Version::own() || !r.mirrored)
}
pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        let mut missing = false;
        let found = latest(|url| match web::get(url) {
            Ok(s) => Some(s),
            Err(e) => {
                missing |= url.starts_with("https://api.github.com/") && web::missing(&e);
                None
            }
        })
        .or_else(|| {
            if !missing {
                return None;
            }
            let b = gh(&[&format!("repos/{REPO}/releases/latest")])?;
            release::read(std::str::from_utf8(&b).ok()?)
        });
        link.send(Msg::Release(found.map_or(Answer::Silence, Answer::Newest)));
    });
}

/// Fetch it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| replace(&exe(), &b, &r));
        link.send(Msg::Updated(done));
    });
}
fn download(r: &Release, mut fetch: impl FnMut(&str) -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    let mirror = format!("{MIRROR}/v{}/Smooth-U.exe", r.version);
    let urls = if r.mirrored { [mirror.as_str(), r.url.as_str()] } else { [r.url.as_str(), mirror.as_str()] };
    let mut bad = false;
    for url in urls {
        if let Ok(bytes) = fetch(url) {
            if bytes.len() as u64 == r.size && sha256(&bytes) == r.sum {
                return Ok(bytes);
            }
            bad = true;
        }
    }
    Err(if bad { tr("What arrived is not what was published") } else { unavailable() }.into())
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut missing = false;
    let result = download(r, |url| {
        let mut told = 0;
        link.send(Msg::Fetched(0.));
        web::fetch(url, r.size.min(LARGEST) as usize, |n| {
            let p = (n as u64 * 100 / r.size.max(1)).min(99);
            if p >= told + 2 {
                told = p;
                link.send(Msg::Fetched(p as f32 / 100.));
            }
        })
        .map_err(|e| {
            missing |= url == r.url && web::missing(&e);
            e.message()
        })
    });
    if result.is_err() && missing && !r.api.is_empty() {
        if let Some(path) = r.api.strip_prefix("https://api.github.com/") {
            if let Some(b) = gh(&["-H", "Accept: application/octet-stream", path]) {
                if b.len() as u64 == r.size && sha256(&b) == r.sum {
                    return Ok(b);
                }
            }
        }
    }
    result
}

fn replace(exe: &Path, bytes: &[u8], r: &Release) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    // A folder that belongs to administrators, for example.
    write().map_err(|e| format!("{} {e}", tr("Smooth U cannot change its own file:")))?;
    if says(&new).as_deref() != Some(&format!("{} {}", smooth_core::APP, r.version)) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("The new version does not start on this computer").into());
    }
    make_room(&old, Duration::from_secs(30));
    // Windows lets a program that is running be renamed, but not overwritten.
    let swapped = std::fs::rename(exe, &old).and_then(|_| std::fs::rename(&new, exe).inspect_err(|_| drop(std::fs::rename(&old, exe))));
    swapped.map_err(|e| format!("{} {e}", tr("Smooth U cannot change its own file:")))?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &r.version.to_string()]);
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = std::fs::rename(exe, &new);
        let _ = std::fs::rename(&old, exe);
        e.to_string()
    })
}
/// Right after an update the program before it still watches over this one, and Windows keeps the file of whatever is running.
fn make_room(old: &Path, time: Duration) {
    let since = Instant::now();
    while std::fs::remove_file(old).is_err() && old.exists() && since.elapsed() < time {
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// What a program answers to `--version`, if it does so within a moment.
fn says(exe: &Path) -> Option<String> {
    let mut p = Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    // smooth.old.exe → smooth.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    if std::fs::rename(&exe, new(&exe)).and_then(|_| std::fs::rename(&me, &exe)).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirror_signature_and_failover() {
        let sample = include_str!("../../../scripts/mirror/v0.6.3.json");
        let mut r = signed_release(sample).expect("valid signed release");
        assert_eq!(r.version, release::Version(0, 6, 3));
        assert!(signed_release(&sample.replace("v0.6.3", "v9.9.9")).is_none());
        let direct = serde_json::json!({
            "tag_name":"v0.6.3","html_url":r.page,"body":"Release",
            "assets":[{"name":"Smooth-U.exe","size":r.size,"digest":format!("sha256:{}",r.sum),
                "url":"https://api.github.com/repos/Walifun/Smooth-U/releases/assets/1","browser_download_url":r.url}]
        })
        .to_string();
        let github = latest(|url| {
            assert!(url.starts_with("https://api.github.com/"));
            Some(direct.clone())
        })
        .unwrap();
        assert!(!github.mirrored);
        assert_eq!(github.sum, r.sum);
        assert!(latest(|_| Some("bad response".into())).is_none());
        let mut requests = vec![];
        let found = latest(|url| {
            requests.push(url.to_string());
            Some(if url.starts_with(MIRROR) { sample } else { "<html>error</html>" }.into())
        });
        assert_eq!(requests.len(), 2);
        assert_eq!(found.is_some(), r.version >= release::Version::own());
        assert!(latest(|_| None).is_none());
        let valid = b"known bytes".to_vec();
        r.size = valid.len() as u64;
        r.sum = sha256(&valid);
        for mirrored in [false, true] {
            r.mirrored = mirrored;
            let mut attempts = 0;
            let body = download(&r, |url| {
                attempts += 1;
                assert_eq!(url.starts_with(MIRROR), if attempts == 1 { mirrored } else { !mirrored });
                assert!(url.ends_with("/v0.6.3/Smooth-U.exe"));
                Ok(if attempts == 1 { vec![0; valid.len()] } else { valid.clone() })
            })
            .unwrap();
            assert_eq!(body, valid);
            let response = download(&r, |url| if url.starts_with(MIRROR) == mirrored { Err("timeout".into()) } else { Ok(valid.clone()) });
            assert_eq!(response, Ok(valid.clone()));
            assert_eq!(attempts, 2);
            assert!(download(&r, |_| Ok(vec![1; valid.len()])).is_err());
            assert!(download(&r, |_| Err("timeout".into())).is_err());
        }
    }
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\smooth.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\smooth.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    /// Two updates in a row: the second one waits for the watch of the first to end.
    #[test]
    fn waits_for_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let old = std::env::temp_dir().join(format!("smooth-room-{}.exe", std::process::id()));
        std::fs::write(&old, "the one before").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&old).unwrap();
        make_room(&old, Duration::from_millis(100));
        assert!(old.exists());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        make_room(&old, Duration::from_secs(20));
        assert!(!old.exists());
        t.join().unwrap();
    }
    /// Something that is not the program must leave the running one alone.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("smooth-update-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("smooth.exe");
        std::fs::write(&exe, "the old one").unwrap();
        let r = Release { mirrored: false, version: release::Version(9, 9, 9), notes: vec![], url: String::new(), api: String::new(), size: 0, sum: String::new(), page: String::new() };
        assert!(replace(&exe, b"not a program", &r).is_err());
        assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
