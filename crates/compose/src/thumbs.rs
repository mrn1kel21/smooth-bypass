//! Live pictures of other windows. They hang in our own tree, so they move, fade and are cut together with what holds them.
use crate::gfx::Gfx;
use smooth_shapes::{rect, Rect};
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::System::LibraryLoader::*;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub(crate) type Shared = unsafe extern "system" fn(HWND, HWND, u32, *const DWM_THUMBNAIL_PROPERTIES, *mut c_void, *mut *mut c_void, *mut isize) -> HRESULT;

/// Not in the documentation, but what the system's own window switcher is made of.
pub(crate) fn shared() -> Option<Shared> {
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(w!("dwmapi.dll")).ok()?, PCSTR(147 as _))?;
        Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Shared>(f))
    }
}

pub(crate) fn whole(w: i32, h: i32) -> DWM_THUMBNAIL_PROPERTIES {
    const ENABLE_3D: u32 = 0x400_0000;
    let all = RECT { left: 0, top: 0, right: w, bottom: h };
    DWM_THUMBNAIL_PROPERTIES {
        dwFlags: DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_RECTSOURCE | DWM_TNP_OPACITY | ENABLE_3D,
        rcDestination: all,
        rcSource: all,
        opacity: 255,
        fVisible: true.into(),
        ..Default::default()
    }
}

pub struct Live {
    pub visual: Visual,
    id: isize,
}

impl Live {
    pub(crate) fn new(gfx: &Gfx, win: HWND, source: isize, w: i32, h: i32) -> Result<Live> {
        let (Some(make), Some(device)) = (shared(), gfx.device()) else { return Err(E_NOINTERFACE.into()) };
        let (mut v, mut id) = (std::ptr::null_mut(), 0isize);
        unsafe {
            make(win, HWND(source as _), 2, &whole(w, h), device.as_raw(), &mut v, &mut id).ok()?;
            let visual = if v.is_null() { Err(E_NOINTERFACE.into()) } else { IUnknown::from_raw(v).cast::<Visual>() };
            if visual.is_err() {
                let _ = DwmUnregisterThumbnail(id);
            }
            Ok(Live { visual: visual?, id })
        }
    }
}
impl Drop for Live {
    fn drop(&mut self) {
        unsafe {
            let _ = DwmUnregisterThumbnail(self.id);
        }
    }
}

fn size_of(win: HWND, source: isize) -> Result<SIZE> {
    unsafe {
        let id = DwmRegisterThumbnail(win, HWND(source as _))?;
        let size = DwmQueryThumbnailSourceSize(id);
        let _ = DwmUnregisterThumbnail(id);
        size.and_then(|s| if s.cx > 0 && s.cy > 0 { Ok(s) } else { Err(E_FAIL.into()) })
    }
}

pub struct Preview {
    pub visual: ContainerVisual,
    source: isize,
    at: Rect,
    fills: Rect,
    _live: Live,
}

impl Preview {
    pub fn new(gfx: &Gfx, win: isize, source: isize, at: Rect, radius: f32) -> Result<Preview> {
        let win = HWND(win as _);
        let size = size_of(win, source)?;
        let (w, h) = (size.cx as f32, size.cy as f32);
        let k = (at.w / w).min(at.h / h).min(1.0);
        let q = at.center((w * k).round(), (h * k).round());
        let fills = rect(q.x.round(), q.y.round(), q.w, q.h);

        let live = Live::new(gfx, win, source, size.cx, size.cy)?;
        live.visual.SetScale(Vector3 { X: k, Y: k, Z: 1.0 })?;
        let c = &gfx.compositor;
        let visual = c.CreateContainerVisual()?;
        visual.SetSize(Vector2 { X: q.w, Y: q.h })?;
        let round = Vector2 { X: radius, Y: radius };
        visual.SetClip(&c.CreateRectangleClipWithSidesAndRadius(0.0, 0.0, q.w, q.h, round, round, round, round)?)?;
        visual.Children()?.InsertAtTop(&live.visual)?;
        let p = Preview { visual, source, at, fills, _live: live };
        p.put()?;
        Ok(p)
    }
    pub fn suits(&self, source: isize, at: Rect) -> bool {
        self.source == source && (self.at.w - at.w).abs() < 1.5 && (self.at.h - at.h).abs() < 1.5
    }
    pub fn go(&mut self, at: Rect) -> Result<()> {
        if self.at == at {
            return Ok(());
        }
        self.fills = self.fills.offset(at.x - self.at.x, at.y - self.at.y);
        self.at = at;
        self.put()
    }
    fn put(&self) -> Result<()> {
        self.visual.SetOffset(Vector3 { X: self.fills.x, Y: self.fills.y, Z: 0.0 })
    }
}
