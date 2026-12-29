//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    GlassFrame(Vec<GlassPiece>),
    Language(os::language::Event),
    Key(os::keys::Key),
    PlaybackFailed,
    Track(Option<os::media::Track>),
    Artwork(os::media::artwork::Response),
    Players(Vec<os::media::Player>),
    Levels((u32, [f32; os::audio::BANDS])),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    Charges(Vec<smooth_core::charge::Charge>),
    Schemes((Option<os::power::Mode>, Vec<os::power::Plan>)),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    BinError(String),
    Apps(Vec<os::apps::App>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(u64, Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
    ChosenZapretDir(String),
    VpnRefreshed(Result<(String, Vec<smooth_core::vpn::VpnServer>), String>),
    XrayInstalled(Result<(), String>),
    ZapretInstalled(Result<PathBuf, String>),
    TgInstalled(Result<(), String>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<(String, Option<isize>)>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<(String, Option<isize>)>();
        let rx = Arc::new(Mutex::new(rx));
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok((key, window)) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key, window);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String, window: Option<isize>) {
        let _ = self.0.send((key, window));
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

#[derive(Clone, Copy)]
pub struct StatsAsk {
    pub disks: bool,
    pub disk_activity: bool,
    pub top: Option<bool>,
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<StatsAsk> {
    let (tx, rx) = channel::<StatsAsk>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut ask) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                ask = next;
            }
            let now = s.sample(ask.disks, ask.disk_activity);
            let list = match ask.top {
                Some(m) => Some(s.top(6, m)),
                None => {
                    s.clear_top();
                    None
                }
            };
            link.send(Msg::Stats(now, list));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Keep the Start shortcut and let the manifest supply the game folder.
            if let Some(a) = v.iter_mut().find(|a| smooth_core::tasks::same_steam_game(&a.id, &a.name, &g.id, &g.name)) {
                if a.id == g.id && a.place.is_empty() {
                    a.place = g.place;
                }
            } else {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            link.send(Msg::Apps(v));
        }
    });
}
/// Leave confirmation, progress and cancellation to Windows.
pub fn empty_bin(link: &Link) {
    let link = link.clone();
    thread("empty-bin", move || {
        use windows::Win32::Foundation::ERROR_CANCELLED;
        use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
        if let Err(e) = unsafe { SHEmptyRecycleBinW(None, windows::core::PCWSTR::null(), 0) } {
            if e.code() != ERROR_CANCELLED.to_hresult() && e.code() != windows::Win32::Foundation::E_ABORT {
                link.send(Msg::BinError(e.message()));
            }
        }
    });
}

/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || QUERY.load(SeqCst) == turn;
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if current() {
            link.send(Msg::Files(query.clone(), hits.clone()));
        }
        if hits.len() < MAX && current() {
            let more = os::files::elsewhere(&query, MAX - hits.len());
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    // It knows `zh`, but not `zh-tw`.
    let lang = smooth_core::i18n::language_code().split('-').next().unwrap_or("en");
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// A change to local sign-in state can mean a different account.
    pub codex_since: Option<i64>,
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// The Claude app writes its limits down here.
    pub claude: bool,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let app = claude_app_file();
        let claude = app.is_some();
        let mut all = vec![];
        if cfg.claude {
            all.extend(std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)));
            all.extend(app.and_then(claude_app));
        }
        let home = cfg.codex.then(codex_home).flatten();
        let codex_since = home.as_ref().and_then(|p| age(&p.join("auth.json")));
        if let Some(home) = &home {
            all.extend(codex(home.join("sessions"), codex_since));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { codex_since, t3: files.map(|_| t3.len()), claude, own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        // A slow custom source may have kept this worker alive across an account switch.
        if home.as_ref().and_then(|p| age(&p.join("auth.json"))) == codex_since {
            link.send(Msg::Limits(all, found));
        }
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
type Dated = (std::time::SystemTime, PathBuf);
/// In the folder of the Claude app: there is one for each edition of it.
fn claude_app_file() -> Option<Dated> {
    const NAME: &str = "plan-usage-history.json";
    let dir = |v: &str| std::env::var_os(v).map(PathBuf::from);
    let editions = std::fs::read_dir(dir("LOCALAPPDATA")?.join("Claude-Data")).into_iter().flatten().flatten().map(|e| e.path());
    let files = editions.chain(dir("APPDATA").map(|d| d.join("Claude"))).map(|d| d.join(NAME));
    files.filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f))).max_by_key(|f| f.0)
}
fn claude_app(f: Dated) -> Option<Plan> {
    // It is written a few times an hour and looked at more often.
    static KEPT: Mutex<Option<(Dated, String)>> = Mutex::new(None);
    let mut kept = KEPT.lock().unwrap();
    if kept.as_ref().is_none_or(|k| k.0 != f) {
        let text = std::fs::read_to_string(&f.1).ok()?;
        *kept = Some((f, text));
    }
    usage::claude_app(&kept.as_ref()?.1, os::util::now())
}
fn codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME").filter(|p| !p.is_empty()).map(PathBuf::from).or_else(|| Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".codex")))
}
fn codex(root: PathBuf, since: Option<i64>) -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(5);
    usage::newest_codex(&files, since, |f| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        Some(b)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, generation: u64, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>, clear: bool) {
    let (part, blur) = if clear { (1, 0) } else { (8, 9) };
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / part).max(1) as u32, (h / part).max(1) as u32);
                if blur > 0 {
                    p.blur(blur);
                }
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(generation, small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}

use smooth_core::live::{self, Area, Pace, Rush};
pub fn glass_epoch() -> u64 {
    GLASS_EPOCH.load(SeqCst)
}
/// What was seen behind the glass of one screen: all of it, or the part that is different now.
pub struct GlassPiece {
    pub screen: isize,
    pub at: Area,
    pub epoch: u64,
    pub p: Pixels,
}
pub type GlassAreas = [Option<Area>; 2];
#[derive(Clone, Default)]
struct GlassTarget {
    run: bool,

    screens: Vec<(isize, i32, i32, i32, i32)>,
    exclude: Vec<isize>,
}
static GLASS_PENDING: AtomicBool = AtomicBool::new(false);
static GLASS_RUNNING: AtomicBool = AtomicBool::new(false);
static GLASS_TARGET: Mutex<Option<GlassTarget>> = Mutex::new(None);
static GLASS_AREAS: Mutex<Vec<(isize, GlassAreas)>> = Mutex::new(Vec::new());
/// When the pointer was last on the bar.
static GLASS_SOON: Mutex<Option<Instant>> = Mutex::new(None);
const PANEL_LINGER: Duration = Duration::from_secs(30);
static GLASS_STIR: AtomicU64 = AtomicU64::new(0);
static GLASS_THREAD: Mutex<Option<std::thread::Thread>> = Mutex::new(None);
/// Goes up when the pictures that pieces are put into have been thrown away.
static GLASS_EPOCH: AtomicU64 = AtomicU64::new(1);

fn glass_look() {
    if let Some(t) = GLASS_THREAD.lock().unwrap().as_ref() {
        t.unpark();
    }
}
/// Called by the UI thread right after handling `Msg::GlassFrame` to release backpressure.
pub fn glass_frame_done() {
    GLASS_PENDING.store(false, SeqCst);
    glass_look();
}
/// A window appeared, went or came to the front, so there may soon be something to see.
pub fn glass_stir() {
    GLASS_STIR.fetch_add(1, SeqCst);
    glass_look();
}
/// Refill visible regions when a new wallpaper texture replaces the last one.
pub fn glass_from_scratch() {
    GLASS_EPOCH.fetch_add(1, SeqCst);
    glass_look();
}
/// The pointer is on the bar, so something may open soon.
pub fn glass_soon() {
    let before = GLASS_SOON.lock().unwrap().replace(Instant::now());
    if before.is_none_or(|t| t.elapsed() > PANEL_LINGER) {
        glass_look();
    }
}
/// Tell the loop where glass is. When that is news it looks there at once. True if something opened that needs
/// a picture of what is behind it.
pub fn set_glass_areas(areas: Vec<(isize, GlassAreas)>) -> bool {
    let mut now = GLASS_AREAS.lock().unwrap();
    if *now == areas {
        return false;
    }
    *now = areas;
    drop(now);
    glass_look();
    true
}
/// One place that is being watched.
struct Eye {
    area: Area,
    caps: Magnifiers,
    last: Vec<u8>,
    spare: Vec<u8>,
    pace: Pace,
    rush: Rush,
    due: Instant,
    /// Since when a smaller area would do. Glass on the move changes its mind too often to follow at once.
    roomy: Option<Instant>,
}

/// Starts, updates, or stops the capture loop for Liquid Glass.
pub fn set_glass_target(link: &Link, active: bool, screens: Vec<(isize, i32, i32, i32, i32)>, exclude: Vec<isize>) {
    let run = active && !screens.is_empty();
    *GLASS_TARGET.lock().unwrap() = run.then_some(GlassTarget { run, screens, exclude });
    if !run {
        interrupt_capture();
        *GLASS_AREAS.lock().unwrap() = Vec::new();
        *GLASS_SOON.lock().unwrap() = None;
    }
    glass_look();
    if !run || GLASS_RUNNING.swap(true, SeqCst) {
        return;
    }
    let link = link.clone();
    thread("glass-loop", move || {
        *GLASS_THREAD.lock().unwrap() = Some(std::thread::current());
        loop {
            if glass_loop(&link).is_err() && GLASS_TARGET.lock().unwrap().is_some() {
                // Avoid a tight respawn loop if the helper cannot start.
                std::thread::park_timeout(Duration::from_secs(1));
            }
            let target = GLASS_TARGET.lock().unwrap();
            if target.as_ref().is_some_and(|t| t.run) {
                continue;
            }
            *GLASS_THREAD.lock().unwrap() = None;
            GLASS_RUNNING.store(false, SeqCst);
            break;
        }
    });
}

/// End the loop and wait for it. It owns windows and a capture of the screen, and the program must not end under its feet.
pub fn stop_glass() {
    *GLASS_TARGET.lock().unwrap() = None;
    interrupt_capture();
    glass_look();
    let since = Instant::now();
    while GLASS_RUNNING.load(SeqCst) && since.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A magnifier has a new picture only at every third frame of the monitor, so three of them take turns while
/// something moves behind the bar. Not two: they would show the older picture after the newer one.
/// Each takes some 33 MB, so the others are only there when they are needed.
#[derive(Default)]
struct Magnifiers {
    all: Vec<os::wallpaper::MagCapture>,
    turn: usize,
    /// Looks since the last one was made. Making one takes 40 ms, so not all at once.
    looks: u32,
    needed: Option<Instant>,
}
impl Magnifiers {
    const LINGER: Duration = Duration::from_secs(20);
    /// They start small and get their size when it is their turn: Windows keeps memory for the largest they ever had.
    fn new(exclude: &[isize]) -> Self {
        Self { all: os::wallpaper::MagCapture::new(64, 64, exclude).into_iter().collect(), ..Default::default() }
    }
    fn next(&mut self, fast: bool, exclude: &[isize]) -> Option<&mut os::wallpaper::MagCapture> {
        self.looks = self.looks.saturating_add(1);
        if fast {
            self.needed = Some(Instant::now());
            if self.all.len() < 3 && self.looks > 6 {
                self.all.extend(os::wallpaper::MagCapture::new(64, 64, exclude));
                self.looks = 0;
            }
        } else if self.all.len() > 1 && self.needed.is_none_or(|t| t.elapsed() > Self::LINGER) {
            self.all.truncate(1);
        }
        self.turn = if self.all.len() == 3 { (self.turn + 1) % 3 } else { 0 };
        self.all.get_mut(self.turn)
    }
}

// Magnification retains allocations after MagUninitialize, proportional to the
// capture area. Keep it out of the shell and end its process with the mode.
// One request in flight. Only changed rectangles cross the anonymous pipes.
static CAPTURE_CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
#[cfg(test)]
pub fn capture_released() -> bool {
    !GLASS_RUNNING.load(SeqCst) && CAPTURE_CHILD.lock().unwrap().is_none()
}

struct CaptureSession;
fn interrupt_capture() {
    if let Some(child) = CAPTURE_CHILD.lock().unwrap().as_mut() {
        let _ = child.kill();
    }
}
impl Drop for CaptureSession {
    fn drop(&mut self) {
        let child = CAPTURE_CHILD.lock().unwrap().take();
        if let Some(mut child) = child {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

type Request = (Vec<(isize, i32, i32, i32, i32)>, Vec<isize>, Vec<(isize, GlassAreas)>, u64, u64, bool);
type Reply = (u64, Vec<(isize, Area)>);
fn byte_count((x, y, w, h): Area) -> std::io::Result<usize> {
    if x < 0 || y < 0 || !(1..=32768).contains(&w) || !(1..=32768).contains(&h) || w * h > 64 * 1024 * 1024 {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(w as usize * h as usize * 4)
}
fn read_header<R: std::io::Read>(r: &mut R) -> std::io::Result<Vec<u8>> {
    let mut len = [0; 2];
    r.read_exact(&mut len)?;
    let mut bytes = vec![0; u16::from_le_bytes(len) as usize];
    r.read_exact(&mut bytes)?;
    Ok(bytes)
}
fn write_header<W: std::io::Write>(w: &mut W, data: Vec<u8>) -> std::io::Result<()> {
    let len = u16::try_from(data.len()).map_err(|_| std::io::ErrorKind::InvalidData)?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&data)
}
#[test]
#[ignore = "child process for glass integration tests"]
fn worker_fixture() {
    if std::env::var_os("SMOOTH_CAPTURE_FIXTURE").is_none() {
        return;
    }
    println!("READY");
    let _ = glass_worker();
}
pub fn glass_worker() -> std::io::Result<()> {
    use std::io::Write;
    let mut input = std::io::stdin().lock();
    let mut output = std::io::stdout().lock();
    const MOVING: Duration = Duration::from_micros(16_600);
    let began = Instant::now();
    let mut eyes: std::collections::HashMap<(isize, usize), Eye> = Default::default();
    let mut epoch = 0;
    let mut stirred = 0;
    // When a panel was last open.
    let mut used: Option<Instant> = None;
    loop {
        let (screens, exclude, areas, e, news, soon): Request = serde_json::from_slice(&read_header(&mut input)?)?;
        if screens.len() > 64 || areas.len() > 64 || exclude.len() > 256 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        for &(_, x, y, w, h) in &screens {
            if x.unsigned_abs() > 1_000_000 || y.unsigned_abs() > 1_000_000 || !(1..=65536).contains(&w) || !(1..=65536).contains(&h) {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
        }
        for (_, pair) in &areas {
            for &area in pair.iter().flatten() {
                byte_count(area)?;
            }
        }
        os::wallpaper::MagCapture::listen();
        if e != epoch {
            epoch = e;

            eyes.values_mut().for_each(|e| {
                e.last.clear();
                e.due = Instant::now();
            });
        }
        eyes.retain(|k, _| screens.iter().any(|s| s.0 == k.0));

        let start = Instant::now();
        if std::mem::replace(&mut stirred, news) != news {
            for e in eyes.values_mut() {
                e.pace.wake();
                e.due = e.due.min(start);
            }
        }
        let mut next = start + Duration::from_millis(250);
        let mut out = vec![];
        for (id, x, y, w, h) in screens {
            let places = areas.iter().find(|a| a.0 == id).map_or([None; 2], |a| a.1);
            for (slot, place) in places.into_iter().enumerate() {
                let Some(area) = place.filter(|a| a.0.saturating_add(a.2) <= w && a.1.saturating_add(a.3) <= h) else {
                    if let Some(e) = eyes.get_mut(&(id, slot)) {
                        if !e.last.is_empty() {
                            used = Some(start);
                        }
                        (e.last, e.spare, e.due) = (vec![], vec![], start);
                        e.caps.all.truncate(1);
                    }
                    if slot == 1 {
                        // The first look of a magnifier takes long, and a panel should not have to wait for it.
                        let soon = soon || used.is_some_and(|t| start.saturating_duration_since(t) < PANEL_LINGER);
                        let ready = eyes.contains_key(&(id, 1));
                        if soon && !ready {
                            let caps = Magnifiers::new(&exclude);
                            for c in &caps.all {
                                c.capture_into(x, y, &mut vec![]);
                            }
                            eyes.insert((id, 1), Eye { area: (0, 0, w, h), caps, last: vec![], spare: vec![], pace: Pace::new(MOVING, MOVING), rush: Rush::default(), due: start, roomy: None });
                        } else if !soon && ready {
                            eyes.remove(&(id, 1));
                        }
                    }
                    continue;
                };
                // Long enough to cost next to nothing, short enough that nobody sees the glass start late.
                // The bar is always there, and is told when windows move. A panel lies over things that change by themselves.
                let pace = Pace::new(MOVING, Duration::from_millis(if slot == 0 { 100 } else { 40 }));
                let eye = eyes.entry((id, slot)).or_insert_with(|| Eye { area, caps: Default::default(), last: vec![], spare: vec![], pace, rush: Rush::default(), due: start, roomy: None });
                let smaller = eye.area != area && live::holds(eye.area, area);
                let since = *eye.roomy.get_or_insert(start);
                if !smaller {
                    eye.roomy = None;
                }
                if eye.area != area && (!smaller || eye.last.is_empty() || start - since > Duration::from_millis(400)) {
                    (eye.area, eye.pace, eye.due, eye.roomy) = (area, pace, start, None);
                    eye.last.clear();
                }
                let area = eye.area;
                if eye.due <= start {
                    let (ax, ay, aw, ah) = area;
                    if eye.caps.all.is_empty() {
                        eye.caps = Magnifiers::new(&exclude);
                    }
                    let (mut news, mut again) = (None, false);
                    if let Some(c) = eye.caps.next(slot == 0 && eye.rush.fast(began.elapsed()), &exclude) {
                        c.resize(aw, ah);
                        c.set_excluded(&exclude);
                        if c.capture_into(x.saturating_add(ax), y.saturating_add(ay), &mut eye.spare) {
                            news = if eye.last.len() == eye.spare.len() { live::changed(&eye.last, &eye.spare, aw as usize) } else { Some((0, 0, aw, ah)) };
                            std::mem::swap(&mut eye.last, &mut eye.spare);
                        } else {
                            again = c.in_doubt();
                        }
                    }
                    if let Some(n) = news {
                        let p = Pixels { w: n.2 as u32, h: n.3 as u32, bgra: live::cut(&eye.last, aw as usize, n) };
                        out.push(GlassPiece { screen: id, epoch, at: (ax + n.0, ay + n.1, n.2, n.3), p });
                    }
                    if news.is_some() {
                        eye.rush.changed(began.elapsed());
                    }
                    eye.due = if again { start } else { start + eye.pace.next(news.is_some()) };
                }
                next = next.min(eye.due);
            }
        }
        let reply: Reply = (next.saturating_duration_since(start).as_micros() as u64, out.iter().map(|p| (p.screen, p.at)).collect());
        write_header(&mut output, serde_json::to_vec(&reply)?)?;
        for piece in out {
            output.write_all(&piece.p.bgra)?;
        }
        output.flush()?;
    }
}

fn glass_loop(link: &Link) -> std::io::Result<()> {
    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(uperiod: u32) -> u32;
        fn timeEndPeriod(uperiod: u32) -> u32;
    }

    use std::io::{BufReader, Read, Write};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let mut command = Command::new(std::env::current_exe()?);
    #[cfg(not(test))]
    command.arg("--glass-worker");
    #[cfg(test)]
    command.env("SMOOTH_CAPTURE_FIXTURE", "1").args(["--ignored", "--exact", "jobs::worker_fixture", "--nocapture"]);
    let mut child = command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut input = BufReader::new(child.stdout.take().unwrap());
    let mut output = child.stdin.take().unwrap();
    *CAPTURE_CHILD.lock().unwrap() = Some(child);
    let _session = CaptureSession;
    #[cfg(test)]
    {
        use std::io::BufRead;
        let mut line = String::new();
        while input.read_line(&mut line)? != 0 && !line.ends_with("READY\n") {
            line.clear();
        }
    }
    let mut exact = false;
    let result = (|| -> std::io::Result<()> {
        loop {
            let t = GLASS_TARGET.lock().unwrap().clone().unwrap_or_default();
            if !t.run {
                break;
            }
            // Something that just opened waits for its picture, and nobody takes the one before until it has it.
            if GLASS_PENDING.load(SeqCst) {
                std::thread::park_timeout(Duration::from_millis(4));
                continue;
            }
            let start = Instant::now();
            let epoch = glass_epoch();
            let areas = GLASS_AREAS.lock().unwrap().clone();
            let soon = GLASS_SOON.lock().unwrap().is_some_and(|t| t.elapsed() < PANEL_LINGER);
            write_header(&mut output, serde_json::to_vec(&(t.screens, t.exclude, areas, epoch, GLASS_STIR.load(SeqCst), soon))?)?;
            output.flush()?;
            let (delay, pieces): Reply = serde_json::from_slice(&read_header(&mut input)?)?;
            let next = start + Duration::from_micros(delay.min(250_000));
            let mut out = Vec::new();
            for (screen, at) in pieces {
                let mut p = Pixels { w: at.2 as u32, h: at.3 as u32, bgra: vec![0; byte_count(at)?] };
                input.read_exact(&mut p.bgra)?;
                out.push(GlassPiece { screen, epoch, at, p });
            }
            if !out.is_empty() {
                GLASS_PENDING.store(true, SeqCst);
                link.send(Msg::GlassFrame(out));
            }
            let wait = next.saturating_duration_since(Instant::now());
            let fast = wait < Duration::from_millis(20);
            if fast != exact {
                unsafe {
                    if fast {
                        timeBeginPeriod(1);
                    } else {
                        timeEndPeriod(1);
                    }
                }
                exact = fast;
            }
            if !wait.is_zero() {
                std::thread::park_timeout(wait);
            } else if start.elapsed() > Duration::from_millis(3) {
                // A look takes until the next frame by itself.
            } else if unsafe { windows::Win32::Graphics::Dwm::DwmFlush() }.is_err() {
                std::thread::sleep(Duration::from_millis(7));
            }
        }
        Ok(())
    })();
    if exact {
        unsafe {
            timeEndPeriod(1);
        }
    }
    result
}

#[test]
#[ignore = "requires the Windows desktop, no pixels saved"]
fn liquid_capture_regions() {
    let (link, rx) = Link::new(0);
    set_glass_areas(vec![(1, [Some((8, 8, 64, 64)), None])]);
    set_glass_target(&link, true, vec![(1, 0, 0, 320, 180)], vec![]);
    let received = rx.recv_timeout(Duration::from_secs(4));
    glass_frame_done();
    stop_glass();
    assert!(!GLASS_RUNNING.load(SeqCst));
    let Ok(Msg::GlassFrame(frames)) = received else { panic!("no frame") };
    assert_eq!(frames[0].at, (8, 8, 64, 64));
    assert_eq!(frames[0].p.bgra.len(), 64 * 64 * 4);
}

/// Let the user choose the Zapret folder.
pub fn choose_zapret_dir(link: &Link) {
    let link = link.clone();
    thread("zapret dir", move || {
        if let Some(p) = crate::pick::folder() {
            link.send(Msg::ChosenZapretDir(p));
        }
    });
}

/// Fetch and parse a Happ JSON VPN subscription in the background.
pub fn refresh_vpn(link: &Link, url: String) {
    let link = link.clone();
    thread("vpn refresh", move || {
        link.send(Msg::VpnRefreshed(os::vpn::fetch_subscription(&url)));
    });
}

/// Download and extract Xray-core v26.11.9 into the app's vpn folder.
pub fn install_xray(link: &Link) {
    let link = link.clone();
    thread("xray install", move || {
        link.send(Msg::XrayInstalled(os::vpn::install_xray(&data_dir().join("vpn"))));
    });
}

/// Download and extract the latest Zapret release into the app's zapret folder.
pub fn install_zapret(link: &Link) {
    let link = link.clone();
    thread("zapret install", move || {
        link.send(Msg::ZapretInstalled(os::zapret::install_latest(&data_dir().join("zapret"))));
    });
}

/// Download and extract tg-ws-proxy-rs into the app's tg-ws-proxy folder.
pub fn install_tg(link: &Link) {
    let link = link.clone();
    thread("tg install", move || {
        link.send(Msg::TgInstalled(os::tg::install_latest(&data_dir().join("tg-ws-proxy"))));
    });
}