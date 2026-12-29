//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::looks::Looks;
use smooth_core::toast::{chrome_click, face, lines, link, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<Target>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Url(String),
    Chrome(String),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    ActivationFailed,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Debug)]
pub enum Cmd {
    Look,
    ActivateChrome(Box<Note>),
    Remove(u32),
    Clear,
}

impl Note {
    pub fn is_chrome_click(&self) -> bool {
        self.id != 0 && !matches!(self.link, Some(Target::Url(_))) && self.aumid.split('.').next().is_some_and(|s| s.eq_ignore_ascii_case("Chrome"))
    }
}

// A Windows id can be reused. Only dispatch the exact notification the
// user saw. Missing payloads must remain available in Notification Center.
fn dispatch(note: &Note, last: &[Note], gone: &HashSet<u32>, activate: impl FnOnce(&str, &str) -> Result<()>) -> bool {
    let Some(Target::Chrome(args)) = &note.link else { return false };
    note.is_chrome_click() && !gone.contains(&note.id) && last.contains(note) && activate(&note.aumid, args).is_ok()
}

// Google Chrome stable's registered toast activator, from Chromium's
// chrome/install_static/google_chrome_install_modes.h. No executable path,
// command line, or COM class is selected by the notification.
fn activate_chrome(sender: &str, args: &str) -> Result<()> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
    use windows::Win32::UI::Notifications::INotificationActivationCallback;
    const CHROME: GUID = GUID::from_u128(0xa2c6cb58_c076_425c_acb7_6d19d64428cd);
    unsafe {
        let handler: INotificationActivationCallback = CoCreateInstance(&CHROME, None, CLSCTX_LOCAL_SERVER)?;
        handler.Activate(&HSTRING::from(sender), &HSTRING::from(args), &[])
    }
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let db = Db::open(&database()?)?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            link: link(&xml).map(Target::Url).or_else(|| chrome_click(&xml, &sender).map(Target::Chrome)),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
    })
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. `present` are the ids it lists now; `cleared` means the user just
/// cleared everything.
fn still_gone(gone: &mut HashSet<u32>, present: &[u32], cleared: bool) {
    if cleared {
        gone.extend(present.iter().copied());
    }
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let _ = tx.send(Cmd::Look);
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut ready = false;
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: HashSet<u32> = HashSet::new();
        // Still to be done, if the look right after it fails.
        let (mut cleared, mut forced) = (false, false);
        let mut looks = Looks::default();
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(Cmd::ActivateChrome(note)) => {
                    // Dispatch before removing. A dismissal can close the site's notification.
                    if !dispatch(&note, &last, &gone, activate_chrome) {
                        post(Event::ActivationFailed);
                        continue;
                    }
                    let id = note.id;
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    forced = true;
                    looks.again();
                }
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    forced = true;
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    (cleared, forced) = (true, true);
                    looks.again();
                }
                Ok(Cmd::Look) => {
                    forced = true;
                    looks.again();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            if !looks.due(stamp()) {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                if ready {
                    post(Event::Denied);
                    ready = false;
                }
                looks.again();
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                looks.again();
                continue;
            };
            if !ready {
                ready = true;
                forced = true;
            }
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            still_gone(&mut gone, &ids, cleared);
            cleared = false;
            if !forced && seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 {
                ids
            } else {
                looks.again();
                vec![]
            };
            let announce = forced || seen.is_none();
            forced = false;
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| {
                now.iter().filter(|n| !s.contains(&n.id) || last.iter().any(|old| old.id == n.id && n.at >= old.at && (old.title != n.title || old.body != n.body))).map(|n| n.id).collect()
            });
            seen = Some(ids);
            if announce || now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_click_is_bound_to_the_original_toast() {
        let args = "0|1|Default||0|https://x.com/|p#42";
        let note = Note { id: 7, at: 11, app: "Chrome".into(), aumid: "Chrome".into(), title: "Post".into(), body: String::new(), face: None, link: Some(Target::Chrome(args.into())) };
        let current = std::slice::from_ref(&note);
        let gone = HashSet::new();
        assert!(dispatch(&note, current, &gone, |app, launch| {
            assert_eq!((app, launch), ("Chrome", args));
            Ok(())
        }));
        assert!(!dispatch(&note, current, &gone, |_, _| Err(Error::from_hresult(HRESULT(-1)))));
        assert!(!dispatch(&note, current, &HashSet::from([7]), |_, _| panic!()));
        let replacement = Note { link: Some(Target::Chrome(format!("{args}x"))), ..note.clone() };
        assert!(!dispatch(&replacement, current, &gone, |_, _| panic!()));
        let unavailable = Note { link: None, ..note.clone() };
        assert!(unavailable.is_chrome_click());
        assert!(!dispatch(&unavailable, std::slice::from_ref(&unavailable), &gone, |_, _| panic!()));
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        let mut gone = HashSet::new();
        // The user clears while 1, 2 and 3 are listed: all are remembered.
        still_gone(&mut gone, &[1, 2, 3], true);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1], false);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows finally drops 2: forgotten, the other two stay out.
        still_gone(&mut gone, &[1, 3], false);
        assert_eq!(gone, HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4], false);
        assert!(!gone.contains(&4));
        // Once they all leave, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[], false);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8], false);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8], false);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
    }
}
