//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let h = PAD * 2.0 + 48.0 + 12.0 + list_height(st, true) + 10.0 + 40.0;
    (640.0f32.min(ctx.w - 24.0), h.min(ctx.h - 82.0))
}

fn grid(st: &State) -> Vec<Vec<String>> {
    crate::pins::open(st).map(|f| f.iter().cloned().map(|id| vec![id]).collect()).unwrap_or_else(|| crate::pins::slots(st))
}
const HEAD: f32 = 36.0;
#[test]
fn pins_get_two_extra_rows_only_when_other_sections_are_closed() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    st.cfg.bar.start_pins = Some((0..COLS * 6).map(|i| i.to_string()).collect());
    st.cfg.search.recent = true;
    st.cfg.search.all_apps = true;
    st.cfg.bar.collapsed = [false, true, true];
    assert_eq!(list_height(&st, true), 3.0 * HEAD + 5.0 * TILE);
    assert_eq!(list_height(&st, false), 3.0 * HEAD + 6.0 * TILE);
    st.cfg.bar.collapsed[1] = false;
    assert_eq!(list_height(&st, true), 3.0 * HEAD + 3.0 * TILE + 48.0);
    st.cfg.search.recent = false;
    st.cfg.search.all_apps = false;
    assert_eq!(list_height(&st, true), HEAD + 5.0 * TILE);
    st.cfg.bar.start_pins = Some(vec!["one".into()]);
    assert_eq!(list_height(&st, true), HEAD + TILE);
}

fn list_height(st: &State, preview: bool) -> f32 {
    let closed = st.cfg.bar.collapsed;
    let mut h = HEAD;
    if !closed[0] {
        let rows = grid(st).len().div_ceil(COLS).max(1);
        let only_pins = (!st.cfg.search.recent || closed[1]) && (!st.cfg.search.all_apps || closed[2]);
        h += if preview { rows.min(if only_pins { 5 } else { 3 }) } else { rows } as f32 * TILE;
        if crate::pins::open(st).is_some() {
            h += HEAD;
        }
    }
    if st.cfg.search.recent {
        h += HEAD;
        if !closed[1] {
            h += recent(st).div_ceil(2).max(1) as f32 * 48.0;
        }
    }
    if st.cfg.search.all_apps {
        h += HEAD;
        if !closed[2] {
            h += if preview { 2.4 } else { listed(st).len().div_ceil(COLS).max(1) as f32 } * TILE;
        }
    }
    h
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    ui.out.body = Some((a, list_height(st, false)));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

fn header(ui: &mut Ui, a: &mut Rect, n: usize, title: &str) -> bool {
    let mut r = a.cut_top(HEAD).inset(2.0, 2.0);
    let closed = ui.st.cfg.bar.collapsed[n];
    let action = if closed { tr("Expand") } else { tr("Collapse") };
    let s = ui.spot(r, &format!("{title} · {action}"), 10.0, Act::Fold(n));
    s.tip = Some(action.into());
    let button = r.cut_right(30.0).center(26.0, 26.0);
    ui.p.fill(button, 10.0, ui.c.card);
    ui.p.icon(if closed { g::RIGHT } else { g::DOWN }, button, 11.0, ui.c.text);
    r.cut_left(4.0);
    ui.text(title, r.cut_left(112.0), 13.0, 600, ui.c.text);
    !closed
}

fn icon(ui: &Ui, id: &str, r: Rect) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), r);
}

fn pin(ui: &mut Ui, r: Rect, group: &[String]) {
    use crate::pins::Zone;
    let id = &group[0];
    let q = r.inset(4.0, 3.0);
    let c = ui.c;
    if let Some(d) = &ui.st.pin_drag {
        if d.source == *id {
            ui.p.fill(q, 14.0, c.track);
        }
        if let Some((_, zone)) = d.over.as_ref().filter(|p| p.0 == *id) {
            if *zone == Zone::Inside {
                ui.p.fill(q, 14.0, c.accent.alpha(0.4));
            } else {
                let x = if *zone == Zone::Before { r.x + 1.0 } else { r.right() - 4.0 };
                ui.p.fill(rect(x, r.y + 9.0, 3.0, r.h - 18.0), 1.5, c.accent);
            }
        }
    }
    if group.len() == 1 {
        tile(ui, r, id);
    } else {
        let label = format!("{} · {}", tr("Folder"), group.len());
        let panel = rect(q.cx() - 23.0, q.y + 9.0, 46.0, 46.0);
        ui.p.fill(panel, 12.0, c.track);
        for (n, app) in group.iter().take(4).enumerate() {
            icon(ui, app, rect(panel.x + 5.0 + (n % 2) as f32 * 19.0, panel.y + 5.0 + (n / 2) as f32 * 19.0, 17.0, 17.0));
        }
        ui.center(&label, rect(q.x, q.bottom() - 28.0, q.w, 20.0), 12.0, 500, c.text);
        let names = group.iter().take(5).map(|id| ui.st.app_name(id)).collect::<Vec<_>>().join(" · ");
        let spot = ui.spot(q, &label, 14.0, Act::Folder(id.clone()));
        spot.detail = names.clone();
        spot.tip = Some(names);
        spot.alt = Act::Open(What::Menu(Menu::Folder(id.clone())));
    }
    if let Some(s) = ui.out.spots.last_mut() {
        s.drag = Some(id.clone());
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    let folder = crate::pins::open(st);
    if header(ui, &mut a, 0, tr("Pinned")) {
        if let Some(f) = folder {
            let mut row = a.cut_top(HEAD);
            ui.button(row.cut_left(105.0), Some(g::BACK), tr("Back"), Kind::Normal, Act::Folder(f[0].clone()));
            let right = row.cut_right(140.0);
            ui.button(right, None, tr("Ungroup folder"), Kind::Quiet, Act::Ungroup(f[0].clone()));
            ui.center(&format!("{} · {}", tr("Folder"), f.len()), row, 13.0, 600, c.text);
        }
        let pins = grid(st);
        if pins.is_empty() {
            ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
        }
        for row in pins.chunks(COLS) {
            for (group, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
                pin(ui, r, group);
            }
        }
    }
    if st.cfg.search.recent && header(ui, &mut a, 1, tr("Recent")) {
        if recent(st) == 0 {
            ui.text(tr("No recent files"), a.cut_top(48.0).inset(6.0, 0.0), 12.5, 400, c.faint);
        }
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    if st.cfg.search.all_apps && header(ui, &mut a, 2, tr("All apps")) {
        for row in listed(st).chunks(COLS) {
            for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
                tile(ui, r, &app.id);
            }
        }
    }
    if let Some(d) = &st.pin_drag {
        let (x, y) = d.point;
        ui.p.fill(rect(x - 24.0, y - 30.0, 48.0, 48.0), 13.0, c.raised);
        if st.cfg.bar.start_folders.iter().any(|f| f[0] == d.source) && folder.is_none() {
            ui.p.icon(g::FOLDER, rect(x - 17.0, y - 23.0, 34.0, 34.0), 27.0, c.accent);
        } else {
            icon(ui, &d.source, rect(x - 17.0, y - 23.0, 34.0, 34.0));
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
