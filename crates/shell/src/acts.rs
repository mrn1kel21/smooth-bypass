//! Doing what was asked for.
use crate::app::{App, Tick};
use crate::jobs;
use crate::overlay::{grows_from, panel_owner, Slot};
use crate::state::*;
use crate::surface::{Poke, STEP};
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::stash::StashKind;
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::{quickadd, Rect};
use smooth_platform::{apps, audio, clipboard, media, net, notify, power, taskbar, tray, util, wallpaper, wins};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::RECT;

/// Where an action was started.
#[derive(Clone, Copy)]
pub struct At {
    pub monitor: isize,
    pub slot: Slot,
    pub from: Rect,
    pub x: f32,
    pub y: f32,
}

impl App {
    pub fn act(&mut self, a: Act, at: At) {
        // A menu is gone once something was chosen from it.
        let target = self.input_target;
        if at.slot == Slot::Menu {
            self.close_menu();
        }
        match a {
            Act::ChooseKeyboard(key) => {
                if let Some(window) = target {
                    let _ = self.to.language.send(smooth_platform::language::Cmd::Choose(window, key));
                }
            }
            Act::ToggleInputMode => {
                let _ = self.to.language.send(smooth_platform::language::Cmd::Toggle(wins::foreground()));
            }
            Act::Fold(n) => {
                if n == 0 {
                    self.st.folder = None;
                }
                self.set(|c| c.bar.collapsed[n] ^= true);
            }
            Act::Folder(id) => {
                self.st.folder = if self.st.folder.as_ref() == Some(&id) { None } else { Some(id) };
                self.dirty |= topic::VIEW;
            }
            Act::Extract(id) => self.edit_folder(&id, false),
            Act::Ungroup(id) => self.edit_folder(&id, true),
            Act::Program(a) => {
                self.st.program = a;
                self.try_wheel();
                self.dirty |= topic::VIEW;
            }
            Act::ShowDesktop => self.toggle_desktop(),
            Act::SelectIsland(i) => self.select_island(i),
            Act::MoveIsland(step) => self.move_selected(step),
            Act::None | Act::Slide(_) => {}
            Act::Open(What::Menu(m)) => {
                // A menu of the bar has nothing to do with the panel that is open next to it.
                if matches!(at.slot, Slot::Bar(i) if self.panel().is_some_and(|p| grows_from(&self.st, p) != Some(i))) {
                    self.close(m == Menu::Keyboard);
                }
                let (mx, my) = match &m {
                    Menu::Vpn if matches!(at.slot, Slot::Bar(_)) => {
                        let y = if self.st.cfg.bar.edge == smooth_core::config::Edge::Top { at.from.bottom() } else { at.from.y };
                        self.vpn_anchor = Some((at.monitor, at.from.cx(), y));
                        (at.from.cx(), y)
                    }
                    Menu::Vpn => match self.vpn_anchor {
                        Some((mon, x, y)) if mon == at.monitor => (x, y),
                        _ => (at.x, at.y),
                    },
                    Menu::Zapret if matches!(at.slot, Slot::Bar(_)) => {
                        let y = if self.st.cfg.bar.edge == smooth_core::config::Edge::Top { at.from.bottom() } else { at.from.y };
                        self.zapret_anchor = Some((at.monitor, at.from.cx(), y));
                        (at.from.cx(), y)
                    }
                    Menu::Zapret => match self.zapret_anchor {
                        Some((mon, x, y)) if mon == at.monitor => (x, y),
                        _ => (at.x, at.y),
                    },
                    Menu::TgProxy if matches!(at.slot, Slot::Bar(_)) => {
                        let y = if self.st.cfg.bar.edge == smooth_core::config::Edge::Top { at.from.bottom() } else { at.from.y };
                        self.tg_anchor = Some((at.monitor, at.from.cx(), y));
                        (at.from.cx(), y)
                    }
                    Menu::TgProxy => match self.tg_anchor {
                        Some((mon, x, y)) if mon == at.monitor => (x, y),
                        _ => (at.x, at.y),
                    },
                    _ => (at.x, at.y),
                };
                self.open_menu(What::Menu(m), at.monitor, mx, my)
            }
            // It must not take the keyboard from whatever the screenshot is for.
            Act::Open(What::Shot) => self.open_soft(What::Shot, at.monitor, at.from),
            Act::Open(w) => {
                if w == What::Update && self.st.toast.as_ref().is_some_and(|t| t.to == To::Update) {
                    self.st.finish_toast(0);
                    self.dirty |= topic::NOTES;
                }
                let from = matches!(w, What::Windows(_)).then_some(at.from);
                self.open(w, Some(at.monitor), from)
            }
            Act::Toggle(w) => {
                if self.is_open(&w, at.monitor) && !self.soft {
                    self.close(true)
                } else {
                    let from = (self.st.cfg.bar.floating_panels && panel_owner(&w).is_some() || matches!(w, What::Start | What::Widget(smooth_core::config::Island::Apps))).then_some(at.from);
                    self.open(w, Some(at.monitor), from)
                }
            }
            Act::Close => self.close(true),

            Act::App(id) => self.app(&id, at.monitor),
            Act::Windows(id) => self.open(What::Windows(id), Some(at.monitor), Some(at.from)),
            Act::Launch(id) => self.launch(id, false),
            Act::EmptyRecycleBin => {
                self.close(false);
                jobs::empty_bin(&self.link);
            }
            Act::Admin(id) => self.launch(id, true),
            Act::NewWindow(id) => self.launch(id, false),
            Act::Pin(id) => {
                let mut v = self.st.pins().to_vec();
                if !v.contains(&id) {
                    v.push(id);
                }
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::Unpin(id) => {
                let mut v = self.st.pins().to_vec();
                v.retain(|p| *p != id);
                self.set(|c| c.bar.pins = Some(v));
            }
            Act::StartPin(id, on) => {
                let mut v = crate::views::start::pinned(&self.st);
                v.retain(|p| *p != id);
                if on {
                    v.push(id);
                }
                self.set(|c| c.bar.start_pins = Some(v));
            }
            Act::Uninstall(id) => {
                self.expect();
                self.close(false);
                if let Some(a) = self.st.app(&id).cloned() {
                    if matches!(a.remove, Remove::Package(_)) {
                        self.say(&tr("Uninstalling {}").replace("{}", &a.name), "");
                    }
                    jobs::uninstall(&self.link, a);
                }
            }
            Act::HideApp(id) => self.set(|c| c.bar.hidden_apps.push(id)),
            Act::ChooseIcon(id) => {
                self.close(false);
                jobs::choose_icon(&self.link, id);
            }
            Act::ResetIcon(id) => self.set(|c| {
                c.bar.icons.remove(&id);
            }),
            Act::CloseApp(id) => {
                for h in self.windows_of(&id, at.monitor) {
                    wins::close(h);
                }
            }
            Act::EndTask(id) => {
                let mut pids: Vec<u32> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.pid).collect();
                pids.sort_unstable();
                pids.dedup();
                let failed = pids.into_iter().filter(|p| !wins::end_task(*p)).count();
                if failed > 0 {
                    self.say(tr("Windows did not allow it"), &self.st.app_name(&id));
                }
            }
            Act::EndProcess(pid) => {
                if !wins::end_task(pid) {
                    self.say(tr("Windows did not allow it"), "");
                }
            }
            Act::Window(h) => {
                self.close(false);
                wins::activate(h);
            }
            Act::CloseWindow(h) => {
                wins::close(h);
                self.st.wins.retain(|x| x.hwnd != h);
                self.st.switch.retain(|x| *x != h);
                self.switch_all.retain(|x| *x != h);
                self.st.selected = self.st.selected.min(self.st.switch.len().saturating_sub(1));
                self.dirty |= topic::ALL;
                self.after(Tick::Windows, 200);
            }

            Act::Media(c) => {
                if c == media::Cmd::Toggle {
                    // Do not wait for the player to answer.
                    if let Some(t) = &mut self.st.track {
                        (t.position, t.at, t.playing) = (t.now(), Instant::now(), !t.playing);
                        self.dirty |= topic::MEDIA;
                    }
                }
                let _ = self.to.media.send(c);
            }
            Act::Timer(s) => self.timer(s, false),
            Act::Focus => self.timer(self.st.cfg.home.focus_minutes * 60, true),
            Act::TimerPause => {
                if let Some(t) = &mut self.st.timer {
                    match t.paused.take() {
                        Some(left) => t.ends = Instant::now() + left,
                        None => t.paused = Some(t.left()),
                    }
                }
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }
            Act::TimerStop => {
                self.st.timer = None;
                self.cancel(Tick::Second);
                self.dirty |= topic::TIMER;
            }

            Act::Tab(t) => {
                self.set_field(None);
                self.st.tab = t;
                self.dirty |= topic::VIEW;
            }
            Act::Paste(id) => self.paste(id),
            Act::StashCopy(id) => self.copy_item(id),
            Act::Sort(s) => self.sort_clips(s),
            Act::Edit(p) => self.draw_on(p),
            Act::StashPin(id) => {
                if let Some(i) = self.st.stash.items.iter_mut().find(|i| i.id == id) {
                    i.pinned ^= true;
                }
                self.forget_pictures(vec![]);
            }
            Act::StashDelete(id) => {
                let gone = self.st.stash.remove(id);
                self.forget_pictures(gone);
            }
            Act::StashClear => {
                let gone = self.st.stash.clear();
                self.forget_pictures(gone);
            }
            Act::TodoDone(i) => {
                if let Some(t) = self.st.todos.get_mut(i) {
                    t.done ^= true;
                }
                self.todos_changed();
            }
            Act::TodoDelete(i) => {
                if i < self.st.todos.len() {
                    self.st.todos.remove(i);
                }
                self.todos_changed();
            }
            Act::Agent(id) => {
                if self.st.toast.as_ref().is_some_and(|t| t.to == To::Thread(id.clone())) {
                    self.st.finish_toast(0);
                    self.dirty |= topic::NOTES;
                }
                if let Some(link) = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::link(&r, &id)) {
                    self.act(Act::Url(link), at);
                }
            }
            Act::NoteOpen(id) => {
                let note = self.st.notes.iter().find(|n| n.id == id).or(self.st.toast.as_ref().map(|t| &t.note).filter(|n| n.id == id)).cloned();
                if let Some(clicked) = note.as_ref().filter(|n| n.is_chrome_click()) {
                    self.st.finish_toast(id);
                    self.dirty |= topic::NOTES;
                    self.close(false);
                    self.to.notes(notify::Cmd::ActivateChrome(Box::new(clicked.clone())));
                    return;
                }
                let source = self.st.toast.as_ref().filter(|t| t.note.id == id).and_then(|t| t.source);
                self.dismiss(id);
                match note {
                    Some(notify::Note { link: Some(notify::Target::Url(l)), .. }) => self.act(Act::Url(l), at),
                    Some(n) => self.show_sender(&n, source, at),
                    _ => {}
                }
            }
            Act::NoteDismiss(id) => self.dismiss(id),
            Act::NotesClear => {
                self.to.notes(notify::Cmd::Clear);
                self.st.notes.clear();
                self.st.toast = None;
                self.st.pending_toasts.clear();
                self.dirty |= topic::NOTES;
            }
            Act::CopyCode => {
                if let Some(c) = self.st.code.clone() {
                    if self.copy(&c.digits) {
                        self.st.code = Some(Code { copied: true, until: Instant::now() + Duration::from_millis(1800), ..c });
                        self.dirty |= topic::PILL;
                    }
                }
            }

            Act::Day(d) => {
                self.st.day = d;
                self.dirty |= topic::VIEW;
            }
            Act::Month => {
                self.st.month ^= true;
                self.dirty |= topic::VIEW;
            }
            Act::EventDelete(i) => {
                if i < self.st.own.len() {
                    self.st.own.remove(i);
                }
                self.events_changed();
            }
            Act::Field(f) => self.set_field(Some(f)),
            Act::Submit(f) => self.submit(f),
            Act::Result(i) => {
                if let Some(h) = self.st.results.get(i).cloned() {
                    self.act(h.act, at);
                }
            }

            Act::Session(s) => {
                self.close(false);
                self.save();
                match s {
                    Session::Lock => util::session::lock(),
                    Session::Sleep => util::session::sleep(),
                    Session::SignOut => util::session::sign_out(),
                    Session::Restart => util::session::restart(),
                    Session::ShutDown => util::session::shut_down(),
                }
            }

            Act::Wifi(on) => {
                self.st.net.wifi = Some(on);
                let _ = self.to.net.send(net::Cmd::WifiPower(on));
                if on {
                    self.after(Tick::Rescan, 0);
                }
                self.dirty |= topic::NET;
            }
            Act::RefreshWifi => self.after(Tick::Rescan, 0),
            Act::Bluetooth(on) => {
                self.st.net.bluetooth = Some(on);
                let _ = self.to.net.send(net::Cmd::BluetoothPower(on));
                self.dirty |= topic::NET;
            }
            Act::BtToggle(addr, connect) => {
                if self.st.bt_pending.is_none() && self.st.net.devices.iter().any(|d| d.addr == addr && addr != 0 && d.connected != connect) {
                    self.st.bt_pending = Some((addr, connect));
                    self.dirty |= topic::NET;
                    self.later(Tick::BluetoothTimeout, 12000);
                    let _ = self.to.net.send(net::Cmd::BtToggle(addr, connect));
                }
            }
            Act::Connect(ssid, ask) => {
                if ask {
                    self.st.drafts.insert(Field::WifiPassword, TextBox::default());
                    self.st.wifi_ask = Some(ssid);
                    self.set_field(Some(Field::WifiPassword));
                    self.dirty |= topic::VIEW;
                } else {
                    self.st.wifi_ask = None;
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, None));
                }
            }
            Act::Disconnect => {
                let _ = self.to.net.send(net::Cmd::Disconnect);
            }
            Act::Output(id) => {
                self.st.sound.device.clone_from(&id);
                let _ = self.to.audio.send(audio::Cmd::Device(id));
                self.dirty |= topic::SOUND;
            }
            Act::Mixer => {
                self.st.mixer ^= true;
                let _ = self.to.audio.send(audio::Cmd::Watch(self.st.mixer));
                self.dirty |= topic::SOUND;
            }
            Act::Mute => {
                self.st.sound.muted ^= true;
                let _ = self.to.audio.send(audio::Cmd::ToggleMute);
                self.dirty |= topic::SOUND;
            }
            Act::MuteApp(exe, on) => {
                for s in self.st.sound.sessions.iter_mut().filter(|s| s.exe == exe) {
                    s.muted = on;
                }
                let _ = self.to.audio.send(audio::Cmd::SessionMute(exe, on));
                self.dirty |= topic::SOUND;
            }
            Act::Mode(m) => {
                self.st.mode = Some(m);
                let _ = self.to.power.send(power::Pick::Mode(m));
                self.dirty |= topic::POWER;
            }
            Act::Plan(id) => {
                self.st.plans.iter_mut().for_each(|p| p.active = p.id == id);
                let _ = self.to.power.send(power::Pick::Plan(id));
                self.dirty |= topic::POWER;
            }

            Act::RefreshTray => {
                if !self.run.hands_off && self.st.cfg.general.replace_taskbar {
                    self.close(false);
                    if let Ok(exe) = std::env::current_exe() {
                        util::thread("refresh-tray", move || {
                            util::run(&exe.to_string_lossy(), "--refresh-tray", true);
                        });
                    }
                }
            }
            Act::Tray(i) => {
                let again = self.tray_click.take().is_some_and(|(k, t)| k == i && t.elapsed() < tray::double_click_time());
                if !again {
                    self.tray_click = Some((i, Instant::now()));
                    self.later(Tick::TrayClick, tray::double_click_time().as_millis() as u64);
                }
                self.tray_icon(i, at, if again { tray::Click::Double } else { tray::Click::Left });
            }
            Act::TrayMenu(i) => self.tray_icon(i, at, tray::Click::Right),

            Act::Wallpaper(p) => util::thread("set wallpaper", move || {
                wallpaper::set(&p);
            }),
            Act::ScreenDay(d) => {
                self.st.screen_day = d.clamp(-59, 0);
                self.dirty |= topic::VIEW | topic::SCREEN;
            }
            Act::Url(u) => {
                self.expect();
                self.close(false);
                let shot = u.starts_with("ms-screenclip:");
                util::thread("open", move || {
                    if shot {
                        // Our own panel should not be in the picture.
                        std::thread::sleep(Duration::from_millis(350));
                    }
                    util::open(&u);
                });
            }
            Act::Reveal(p) => {
                self.expect();
                self.close(false);
                util::thread("open", move || util::reveal(&p));
            }
            Act::Copy(t) => {
                if self.copy(&t) {
                    self.close(true);
                    self.say(tr("Copied"), &t);
                }
            }
            Act::Town(t) => {
                self.st.drafts.insert(Field::Town, TextBox::default());
                self.set_field(None);
                self.set(|c| c.weather.town = Some(t));
            }
            Act::Set(f) => self.set(|c| f(c)),
            Act::Autostart(mode) => {
                if let Err(e) = crate::install::set_autostart(mode) {
                    self.say(tr("That did not work"), &e.message());
                }
                self.st.autostart = crate::install::autostart();
                self.dirty |= topic::VIEW;
            }
            Act::Claude(to) => {
                let done = if to == Claude::Code { crate::install::claude_setup() } else { crate::install::claude_undo() };
                match &done {
                    Ok(()) if to == Claude::Code => self.say("Claude Code", tr("Connected. The limits appear after its next answer.")),
                    Ok(()) => {}
                    Err(e) => self.say(tr("That did not work"), e),
                }
                if done.is_ok() || to == Claude::Off {
                    self.set(|c| c.ai.claude = to != Claude::Off);
                }
                self.after(Tick::Limits, 0);
                self.st.claude_ready = crate::install::claude_ready();
                self.dirty |= topic::VIEW | topic::LIMITS;
            }
            Act::LookForUpdate => self.look_for_update(),
            Act::Update => {
                if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
                    self.st.update.stage = Stage::Fetching(0.0);
                    self.dirty |= topic::UPDATE;
                    crate::update::fetch(&self.link, r);
                }
            }
            Act::ColorPicker => {
                self.close(false);
                crate::pick::colour(&self.link);
            }
            Act::Quit => self.quit(),
            Act::VpnToggle => {
                if self.vpn.is_running() {
                    self.vpn.disconnect();
                    self.sync_vpn_ui();
                    self.say("VPN", tr("Disconnected"));
                } else if !self.vpn.has_xray() {
                    self.say("VPN", tr("Xray is not installed — download it in Bypass settings"));
                } else {
                    let idx = self.vpn.active_index.unwrap_or(0);
                    let sys_proxy = self.st.cfg.vpn.system_proxy;
                    match self.vpn.connect(idx, sys_proxy) {
                        Ok(()) => {
                            let name = self.vpn.servers.get(idx).map(|s| s.name.clone()).unwrap_or_default();
                            self.sync_vpn_ui();
                            self.say("VPN", &name);
                        }
                        Err(e) => {
                            self.sync_vpn_ui();
                            self.say("VPN", &e);
                        }
                    }
                }
            }
            Act::VpnPick(idx) => {
                if let Some(name) = self.vpn.servers.get(idx).map(|s| s.name.clone()) {
                    self.set(|c| c.vpn.last_server = name.clone());
                    self.vpn.active_index = Some(idx);
                    if self.vpn.is_running() {
                        let sys_proxy = self.st.cfg.vpn.system_proxy;
                        match self.vpn.connect(idx, sys_proxy) {
                            Ok(()) => self.say("VPN", &name),
                            Err(e) => self.say("VPN", &e),
                        }
                    }
                    self.sync_vpn_ui();
                }
            }
            Act::VpnRefresh => {
                self.commit_field();
                if self.st.vpn.refreshing {
                    return;
                }
                let url = self.st.cfg.vpn.subscription_url.trim().to_string();
                if url.is_empty() {
                    self.say("VPN", tr("Enter a subscription URL in Bypass settings"));
                } else {
                    self.st.vpn.refreshing = true;
                    self.dirty |= topic::VIEW;
                    self.say("VPN", tr("Refreshing…"));
                    jobs::refresh_vpn(&self.link, url);
                }
            }
            Act::ZapretToggle => {
                if self.zapret.is_running() {
                    self.zapret.stop();
                    self.sync_zapret_ui();
                    self.say("Zapret", tr("Disconnected"));
                } else {
                    if self.zapret.configs.is_empty() {
                        let _ = self.zapret.scan();
                    }
                    let idx = self.zapret.active_index.unwrap_or(0);
                    match self.zapret.start(idx) {
                        Ok(()) => {
                            let label = self.zapret.configs.get(idx).map(|c| c.label.clone()).unwrap_or_default();
                            self.sync_zapret_ui();
                            self.say("Zapret", &label);
                        }
                        Err(e) => self.say("Zapret", &e),
                    }
                }
            }
            Act::ZapretPick(idx) => {
                if let Some(cfg) = self.zapret.configs.get(idx).cloned() {
                    self.set(|c| c.zapret.last_config = cfg.file_name.clone());
                    self.zapret.active_index = Some(idx);
                    if self.zapret.is_running() {
                        match self.zapret.start(idx) {
                            Ok(()) => self.say("Zapret", &cfg.label),
                            Err(e) => self.say("Zapret", &e),
                        }
                    }
                    self.sync_zapret_ui();
                }
            }
            Act::ChooseZapretDir => {
                self.commit_field();
                jobs::choose_zapret_dir(&self.link);
            }
            Act::ZapretSettings => {
                self.commit_field();
                if let Err(e) = self.zapret.open_service() {
                    self.say("Zapret", &e);
                }
            }
            Act::InstallXray => {
                if !self.st.vpn.installing {
                    self.st.vpn.installing = true;
                    self.dirty |= topic::VIEW;
                    self.say("VPN", tr("Downloading Xray…"));
                    jobs::install_xray(&self.link);
                }
            }
            Act::InstallZapret => {
                if !self.st.zapret.installing {
                    self.zapret.stop();
                    self.sync_zapret_ui();
                    self.st.zapret.installing = true;
                    self.dirty |= topic::VIEW;
                    self.say("Zapret", tr("Downloading Zapret…"));
                    jobs::install_zapret(&self.link);
                }
            }
            Act::TgToggle => {
                if self.tg.is_running() {
                    self.tg.stop();
                    self.sync_tg_ui();
                    self.say("TG WS", tr("Disconnected"));
                } else if !self.tg.has_exe() {
                    self.say("TG WS", tr("TG WS Proxy is not installed — download it in Bypass settings"));
                } else {
                    let port = self.st.cfg.tg.port;
                    let secret = self.st.cfg.tg.secret.clone();
                    let default_domains = self.st.cfg.tg.default_domains;
                    match self.tg.start(port, &secret, default_domains) {
                        Ok(()) => {
                            self.sync_tg_ui();
                            self.say("TG WS", &format!("127.0.0.1:{port}"));
                        }
                        Err(e) => self.say("TG WS", &e),
                    }
                }
            }
            Act::TgOpen => {
                let link = smooth_core::tg::tg_link(self.st.cfg.tg.port, &self.st.cfg.tg.secret);
                self.act(Act::Url(link), at);
            }
            Act::TgCopyLink => {
                let link = smooth_core::tg::tg_link(self.st.cfg.tg.port, &self.st.cfg.tg.secret);
                if self.copy(&link) {
                    self.say("TG WS", tr("Proxy link copied"));
                }
            }
            Act::InstallTgProxy => {
                if !self.st.tg.installing {
                    self.tg.stop();
                    self.sync_tg_ui();
                    self.st.tg.installing = true;
                    self.dirty |= topic::VIEW;
                    self.say("TG WS", tr("Downloading TG WS Proxy…"));
                    jobs::install_tg(&self.link);
                }
            }
            Act::RestartExplorer => util::thread("explorer", || {
                let mut pids: Vec<u32> = taskbar::explorer_bars().into_iter().map(wins::pid).collect();
                pids.dedup();
                for p in pids {
                    wins::end(p);
                }
                // Windows usually starts it again by itself.
                std::thread::sleep(Duration::from_secs(3));
                if taskbar::explorer_bars().is_empty() {
                    util::run("explorer.exe", "", false);
                }
            }),
        }
    }

    fn windows_of(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.st.windows_on(id, monitor).iter().map(|w| w.hwnd).collect()
    }
    /// A click on an app: start it, bring it forward, put it away, or go to its next window.
    fn app(&mut self, id: &str, monitor: isize) {
        let w = self.windows_of(id, monitor);
        let front = w.iter().position(|h| *h == self.st.active);
        let away = front.is_some_and(|i| self.st.wins.iter().any(|x| x.hwnd == w[i] && x.minimized));
        let Some(first) = w.first().copied() else {
            return self.launch(id.to_string(), false);
        };
        match front.filter(|_| !away) {
            Some(i) if w.len() == 1 => {
                self.close(false);
                self.poke(id, Poke::Dip);
                wins::minimize(w[i]);
            }
            Some(_) => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                // The one at the very back comes next, so clicking again goes through all of them.
                wins::activate(*w.last().unwrap());
            }
            None => {
                self.close(false);
                self.poke(id, Poke::Hop(STEP));
                wins::activate(first);
            }
        }
    }
    /// A click on something an app said: bring it forward. Unlike a click on its icon, this never puts it away.
    fn show_sender(&mut self, note: &notify::Note, source: Option<MessageSource>, at: At) {
        use crate::app::im::messenger;
        let id = self.st.sender(note);
        let path = self.st.app(&id).map_or(id.as_str(), |a| a.target.as_str());
        let chat = messenger(&util::file_stem(path)).or_else(|| messenger(&note.app)).or_else(|| messenger(&id));
        let matches_app = |exe: &str| !exe.is_empty() && (exe.eq_ignore_ascii_case(path) || chat.is_some_and(|name| messenger(&util::file_stem(exe)) == Some(name)));
        // The cached task list can lag behind a minimize-to-tray. Validate the
        // live window and never select another account when we know the PID.
        let windows = self
            .st
            .wins
            .iter()
            .filter(|w| source.is_none_or(|s| s.pid == w.pid) && (self.st.owner.get(&w.hwnd) == Some(&id) || matches_app(&w.exe)) && wins::pid(util::hwnd(w.hwnd)) == w.pid && wins::visible(w.hwnd))
            .map(|w| w.hwnd)
            .collect::<Vec<_>>();
        let preferred = source.filter(|s| s.uid.is_none()).map_or(self.st.active, |s| s.hwnd);
        if let Some(w) = smooth_core::tasks::to_show(&windows, preferred) {
            self.close(false);
            self.poke(&id, Poke::Hop(STEP));
            wins::activate(w);
            return;
        }
        if chat.is_some() || source.is_some() {
            // Resolve the live tray entry at click time: indices change on every
            // re-registration. The callback runs in the already logged-in client.
            let candidates = self.st.tray.iter().enumerate().filter_map(|(i, t)| {
                let pid = tray::owner_pid(t);
                if pid == 0 || source.is_some_and(|s| s.pid != pid) {
                    return None;
                }
                let exe = util::process_path(pid)?;
                if !matches_app(&exe) {
                    return None;
                }
                Some((i, MessageSource { pid, hwnd: t.hwnd, uid: Some(t.uid) }))
            });
            let target = tray_sender(source, candidates);
            self.close(false);
            if let Some(i) = target {
                let action = if matches!(chat, Some("QQ" | "TIM" | "微信" | "企业微信")) { tray::Click::Open } else { tray::Click::Left };
                self.tray_icon(i, at, action);
            } else {
                self.say(
                    &note.app,
                    match smooth_core::i18n::language_code() {
                        "zh-cn" => "未找到原来的窗口或托盘图标，请从应用中查看消息。",
                        "zh-tw" => "找不到原本的視窗或系統匣圖示，請在應用程式中查看訊息。",
                        _ => "The original window or tray icon is unavailable. Open the message in the app.",
                    },
                );
            }
            return;
        }
        if !id.is_empty() {
            self.launch(id, false);
        }
    }
    fn launch(&mut self, id: String, admin: bool) {
        self.expect();
        self.close(false);
        self.starts(&id);
        util::thread("launch", move || {
            apps::launch(&id, admin);
        });
    }
    fn timer(&mut self, secs: i64, focus: bool) {
        self.st.timer = Some(Timer { total: secs, ends: Instant::now() + Duration::from_secs(secs.max(1) as u64), paused: None, focus });
        self.cancel(Tick::Second);
        self.dirty |= topic::TIMER;
        if self.panel() == Some(&What::Start) {
            self.close(true);
        }
    }
    fn dismiss(&mut self, id: u32) {
        if id != 0 {
            self.to.notes(notify::Cmd::Remove(id));
            self.st.notes.retain(|n| n.id != id);
        }
        self.st.finish_toast(id);
        self.dirty |= topic::NOTES;
    }
    fn tray_icon(&mut self, i: usize, at: At, c: tray::Click) {
        // Keyboard users can have their pointer on an entirely different monitor.
        if let (Some(t), Some(screen)) = (self.st.tray.get(i).cloned(), self.screen(at.monitor)) {
            let point = |x: f32, y: f32| (screen.m.x + (x * screen.scale).round() as i32, screen.m.y + (y * screen.scale).round() as i32);
            let (x, y) = point(at.x, at.y);
            let ((left, top), (right, bottom)) = (point(at.from.x, at.from.y), point(at.from.right(), at.from.bottom()));
            // Some programs open their menu with the left button too.
            if c == tray::Click::Right || (c != tray::Click::Open && self.shown.panel.is_none()) {
                self.begin_tray_menu(screen.input, t.hwnd, tray::owner_pid(&t));
            }
            if !tray::click(&t, c, x, y, RECT { left, top, right, bottom }) && wins::elevated(tray::owner_pid(&t)) {
                self.say(
                    tr("In the background"),
                    match smooth_core::i18n::language_code() {
                        "zh-cn" => "Windows 限制了此图标的操作，请在该应用中操作。",
                        "zh-tw" => "Windows 限制了此圖示的操作，請在該應用程式中操作。",
                        _ => "Windows blocked this tray action. Use the elevated app directly.",
                    },
                );
            }
        }
    }
    pub fn copy(&self, t: &str) -> bool {
        // Automatic checks leave the user's clipboard alone.
        if self.run.hands_off {
            return true;
        }
        clipboard::write(self.link_host(), &clipboard::Clip::Text(t.into()))
    }
    fn todos_changed(&mut self) {
        self.unsaved.todos = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::LISTS;
    }
    fn events_changed(&mut self) {
        self.unsaved.own = true;
        self.after(Tick::Save, 500);
        self.dirty |= topic::AGENDA;
    }

    /// Enter in a field, or the button next to it.
    pub fn submit(&mut self, f: Field) {
        let text = self.st.draft(f).trim().to_string();
        let clear = |a: &mut App| {
            a.st.drafts.insert(f, TextBox::default());
            a.dirty |= topic::EDIT;
        };
        match f {
            Field::Search | Field::Filter | Field::Clips => {}
            Field::Todo | Field::Agenda => {
                let today = self.st.today();
                // On another day's page a day has to be named only to mean a different one.
                let page = if f == Field::Agenda { self.st.day } else { today };
                let Some(e) = quickadd::parse(&text, today, page) else { return };
                let day = e.day;
                match (f, e.minutes) {
                    (Field::Todo, None) => {
                        self.st.todos.push(Todo { text: e.title, done: false, day });
                        self.todos_changed();
                    }
                    (_, m) => {
                        self.st.own.push(OwnEvent { title: e.title, start: day.at(m.unwrap_or(0)) });
                        self.events_changed();
                        if f == Field::Todo {
                            self.st.day = day;
                        }
                    }
                }
                clear(self);
            }
            Field::Timer => {
                if let Some(s) = quickadd::duration(&text) {
                    clear(self);
                    self.set_field(None);
                    self.timer(s, false);
                }
            }
            Field::WifiPassword => {
                if let Some(ssid) = self.st.wifi_ask.take() {
                    let _ = self.to.net.send(net::Cmd::Connect(ssid, Some(self.st.draft(f).to_string())));
                }
                clear(self);
                self.set_field(None);
                self.dirty |= topic::VIEW;
            }
            Field::Town => {
                if let Some(t) = self.st.towns.first().cloned() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| c.weather.town = Some(t));
                }
            }
            Field::Calendar => {
                let url = text.replacen("webcal://", "https://", 1);
                if url.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if url.starts_with("https://") {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.feeds.calendars.contains(&url) {
                            c.feeds.calendars.push(url)
                        }
                    });
                }
            }
            Field::Limits => {
                // Explorer copies paths in quotes.
                let from = text.trim().trim_matches('"').to_string();
                if from.starts_with("http://") {
                    self.say(tr("Only addresses that start with https:// work"), "");
                } else if from.starts_with("https://") || std::path::Path::new(&from).is_file() {
                    clear(self);
                    self.set_field(None);
                    self.set(|c| {
                        if !c.ai.sources.contains(&from) {
                            c.ai.sources.push(from)
                        }
                    });
                } else if !from.is_empty() {
                    self.say(tr("There is no such file"), &from);
                }
            }
            Field::Program => {
                clear(self);
                self.set_field(None);
                self.set(|c| c.scroll.list(&text));
            }
            Field::Name | Field::Font | Field::Github => self.set_field(None),
            Field::VpnUrl => {
                self.commit_field();
                self.set_field(None);
                if !self.st.cfg.vpn.subscription_url.is_empty() {
                    self.say("VPN", tr("Subscription URL saved"));
                }
            }
            Field::ZapretDir => {
                self.apply_zapret_dir(text);
                self.set_field(None);
            }
            Field::TgPort => {
                self.commit_field();
                self.set_field(None);
            }
        }
    }
    /// Fields that hold a setting take effect when they are left.
    pub fn commit_field(&mut self) {
        let Some(f) = self.st.field else { return };
        let t = self.st.draft(f).trim().to_string();
        match f {
            Field::Name => self.set(|c| c.general.name = t),
            Field::Font => self.set(|c| c.look.font = t),
            Field::Github => {
                // A pasted address of the profile is fine too.
                let name = t.trim_end_matches('/').rsplit(['/', '@']).next().unwrap_or("").to_string();
                self.set(|c| c.feeds.github = name)
            }
            Field::VpnUrl => {
                let url = t.trim().to_string();
                if url != self.st.cfg.vpn.subscription_url {
                    self.set(|c| c.vpn.subscription_url = url);
                }
            }
            Field::ZapretDir => self.apply_zapret_dir(t),
            Field::TgPort => {
                if let Some(port) = t.parse::<u16>().ok().filter(|p| *p > 0) {
                    if port != self.st.cfg.tg.port {
                        let was_on = self.tg.is_running();
                        self.set(|c| c.tg.port = port);
                        if was_on {
                            let secret = self.st.cfg.tg.secret.clone();
                            let dd = self.st.cfg.tg.default_domains;
                            if let Err(e) = self.tg.start(port, &secret, dd) {
                                self.say("TG WS", &e);
                            }
                            self.sync_tg_ui();
                        }
                    }
                } else {
                    self.st.drafts.insert(Field::TgPort, TextBox::new(&self.st.cfg.tg.port.to_string()));
                    self.dirty |= topic::EDIT;
                }
            }
            _ => {}
        }
    }

    /// The colour under the pointer, and the click that takes it.
    pub fn picked(&mut self, p: Option<(smooth_core::color::Color, i32, i32, bool)>) {
        self.shown.picker = None;
        self.dirty |= topic::VIEW;
        let Some((c, x, y, taken)) = p else { return };
        let hex = c.hex();
        if taken {
            self.copy(&hex);
            self.keep(StashKind::Text(hex.clone()));
            self.say(tr("Copied"), &hex);
        } else {
            self.cursor_tip(hex, x, y);
        }
    }

    /// To-dos ticked off before today have done their duty.
    pub fn tidy(&mut self) {
        let today = self.st.today();
        self.st.todos.retain(|t| !(t.done && t.day < today));
        let old = self.st.now - 90 * 86400;
        self.st.own.retain(|e| e.start > old);
    }
}

/// Never dispatch to an unrelated account just because it occupies the old slot.
fn tray_sender(source: Option<MessageSource>, icons: impl Iterator<Item = (usize, MessageSource)>) -> Option<usize> {
    let mut fallback = None;
    let mut ambiguous = false;
    for (i, icon) in icons {
        if let Some(s) = source {
            if s.pid != icon.pid {
                continue;
            }
            if s.hwnd == icon.hwnd && s.uid.is_none_or(|uid| Some(uid) == icon.uid) {
                return Some(i);
            }
        }
        if fallback.is_some() {
            ambiguous = true;
        }
        fallback = Some(i);
    }
    if ambiguous {
        None
    } else {
        fallback
    }
}

#[test]
fn notifications_reuse_the_original_tray_process() {
    let origin = MessageSource { pid: 42, hwnd: 123, uid: Some(1) };
    let other = MessageSource { pid: 84, ..origin };
    let new_host = MessageSource { hwnd: 777, ..origin };
    assert_eq!(tray_sender(Some(origin), [(0, other), (4, origin)].into_iter()), Some(4));
    assert_eq!(tray_sender(Some(origin), [(0, other), (6, new_host)].into_iter()), Some(6));
    assert_eq!(tray_sender(Some(origin), [(0, other)].into_iter()), None);
    assert_eq!(tray_sender(None, [(2, origin), (3, other)].into_iter()), None);
    assert_eq!(tray_sender(None, [(2, origin)].into_iter()), Some(2));
    assert_eq!(tray_sender(Some(origin), std::iter::empty()), None);
}
