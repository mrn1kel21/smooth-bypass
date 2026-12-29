//! Start keeps a flat pin list for search and uninstall. A folder groups a
//! contiguous run of those ids into one slot. No shortcut is moved on disk.
use crate::{
    app::App,
    overlay::Slot,
    state::*,
    views::{start::pinned, topic},
};
use smooth_core::config::Bar;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zone {
    Before,
    After,
    Inside,
}
pub struct Drag {
    pub source: String,
    pub over: Option<(String, Zone)>,
    pub point: (f32, f32),
}

pub fn slots(st: &State) -> Vec<Vec<String>> {
    let folders = &st.cfg.bar.start_folders;
    pinned(st)
        .into_iter()
        .filter_map(|id| match folders.iter().find(|group| group.contains(&id)) {
            Some(group) => (group[0] == id).then(|| group.clone()),
            None => Some(vec![id]),
        })
        .collect()
}

pub fn open(st: &State) -> Option<&Vec<String>> {
    let id = st.folder.as_ref()?;
    st.cfg.bar.start_folders.iter().find(|f| f.first() == Some(id))
}

fn save(bar: &mut Bar, groups: Vec<Vec<String>>) {
    bar.start_pins = Some(groups.iter().flatten().cloned().collect());
    bar.start_folders = groups.into_iter().filter(|g| g.len() > 1).collect();
}

fn arrange(groups: &mut Vec<Vec<String>>, source: &str, target: &str, zone: Zone) -> bool {
    let find = |s: &str| groups.iter().position(|g| g[0] == s);
    let (Some(from), Some(to)) = (find(source), find(target)) else { return false };
    if from == to || zone == Zone::Inside && groups[from].len() != 1 {
        return false;
    }
    let v = groups.remove(from);
    let at = to - usize::from(from < to);
    match zone {
        Zone::Inside => groups[at].extend(v),
        _ => groups.insert(at + usize::from(zone == Zone::After), v),
    }
    true
}

impl App {
    pub fn edit_folder(&mut self, id: &str, ungroup: bool) {
        let mut groups = slots(&self.st);
        let Some(at) = groups.iter().position(|g| g.len() > 1 && g.iter().any(|i| i == id)) else { return };
        if ungroup {
            let group = groups.remove(at);
            groups.splice(at..at, group.into_iter().map(|s| vec![s]));
        } else {
            groups[at].retain(|s| s != id);
            groups.insert(at + 1, vec![id.into()]);
        }
        self.st.folder = None;
        self.set(|c| save(&mut c.bar, groups));
    }

    pub fn drag_pin(&mut self, n: usize, source: String, x: f32, y: f32) {
        let screen = &self.screens[n];
        let Some(s) = screen.surface(Slot::Pop).filter(|s| s.what == What::Start) else { return };
        let Some((ox, oy, area)) = s.page.body_origin() else { return };
        let local = (x - s.rect.x, y - s.rect.y);
        let point = (local.0 - ox, local.1 - oy);
        let merge = open(&self.st).is_none() && !self.st.cfg.bar.start_folders.iter().any(|f| f[0] == source);
        let mut over = None;
        if area.contains(local.0, local.1) {
            let mut last = None;
            for place in s.page.order() {
                let Some(spot) = s.page.spot(place) else { continue };
                let Some(id) = &spot.drag else { continue };
                let r = spot.r;
                last = Some((id, r));
                if *id == source || !r.inset(-4.0, -3.0).contains(point.0, point.1) {
                    continue;
                }
                let dx = point.0 - r.cx();
                let zone = if merge && dx.abs() < r.w * 0.26 && (point.1 - r.cy()).abs() < r.h * 0.37 {
                    Zone::Inside
                } else if dx < 0.0 {
                    Zone::Before
                } else {
                    Zone::After
                };
                over = Some((id.clone(), zone));
                break;
            }
            if let Some((id, _)) = last.filter(|(id, r)| over.is_none() && **id != source && point.0 >= r.right() && (point.1 - r.cy()).abs() <= r.h / 2.0) {
                over = Some((id.clone(), Zone::After));
            }
        }
        self.st.pin_drag = Some(Drag { source, over, point });
        self.dirty |= topic::SEARCH;
    }

    pub fn drop_pin(&mut self, commit: bool) {
        self.dirty |= topic::SEARCH;
        let Some(Drag { source, over: Some((target, zone)), .. }) = self.st.pin_drag.take() else { return };
        if !commit || self.panel() != Some(&What::Start) {
            return;
        }
        let mut groups = slots(&self.st);
        if let Some(f) = open(&self.st) {
            let Some(at) = groups.iter().position(|g| g == f) else { return };
            let mut inner: Vec<_> = f.iter().cloned().map(|a| vec![a]).collect();
            if zone == Zone::Inside || !arrange(&mut inner, &source, &target, zone) {
                return;
            }
            groups[at] = inner.into_iter().flatten().collect();
            self.st.folder = Some(groups[at][0].clone());
        } else if !arrange(&mut groups, &source, &target, zone) {
            return;
        }
        self.set(|c| save(&mut c.bar, groups));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_group_and_round_trip() {
        let mut g: Vec<Vec<String>> = ["a", "b", "c", "d"].map(|s| vec![s.into()]).into();
        assert!(arrange(&mut g, "a", "c", Zone::After));
        assert_eq!(g[2], ["a"]);
        assert!(arrange(&mut g, "a", "b", Zone::Inside));
        assert!(arrange(&mut g, "c", "b", Zone::Inside));
        assert_eq!(g[0], ["b", "a", "c"]);
        assert!(!arrange(&mut g, "b", "d", Zone::Inside));
        assert!(arrange(&mut g, "d", "b", Zone::Before));
        let mut b = Bar::default();
        save(&mut b, g);
        assert_eq!(b.start_pins.unwrap(), ["d", "b", "a", "c"]);
        assert_eq!(b.start_folders[0], ["b", "a", "c"]);
    }
}
