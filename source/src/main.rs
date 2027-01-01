//! TinyCharge: stops the AERO X16 1VH from charging past 80%. Windows 11 x64.
#![no_std]
#![no_main]

use core::ffi::c_void;
use core::mem::{size_of, transmute, zeroed};
use core::ptr::{addr_of_mut, null, null_mut};
use core::sync::atomic::{AtomicU8, Ordering};

mod blob;
mod limit;
use blob::{Anim, Canvas, PF};
use limit::*;

type H = *mut c_void;
type F = f32;

// ---------------------------------------------------------------------------------------------
// Win32 bindings (only what we use)
// ---------------------------------------------------------------------------------------------

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Pt {
    x: i32,
    y: i32,
}
#[repr(C)]
#[derive(PartialEq)]
struct Guid(u32, u16, u16, [u8; 8]);
#[repr(C)]
struct WndClass {
    size: u32,
    style: u32,
    proc_: unsafe extern "system" fn(H, u32, usize, isize) -> isize,
    cls_extra: i32,
    wnd_extra: i32,
    inst: H,
    icon: H,
    cursor: H,
    bg: H,
    menu: *const u16,
    name: *const u16,
    icon_sm: H,
}
#[repr(C)]
struct Msg {
    hwnd: H,
    msg: u32,
    w: usize,
    l: isize,
    time: u32,
    pt: Pt,
    private: u32,
}
#[repr(C)]
struct Paint {
    dc: H,
    erase: i32,
    rc: Rect,
    restore: i32,
    inc: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct Nid {
    size: u32,
    hwnd: H,
    id: u32,
    flags: u32,
    cbmsg: u32,
    icon: H,
    tip: [u16; 128],
    state: u32,
    state_mask: u32,
    info: [u16; 256],
    version: u32,
    info_title: [u16; 64],
    info_flags: u32,
}
#[repr(C)]
struct AppBar {
    size: u32,
    hwnd: H,
    cbmsg: u32,
    edge: u32,
    rc: Rect,
    l: isize,
}
#[repr(C)]
struct Tme {
    size: u32,
    flags: u32,
    hwnd: H,
    hover: u32,
}
#[repr(C)]
struct Bih {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    compression: u32,
    image: u32,
    xppm: i32,
    yppm: i32,
    used: u32,
    important: u32,
}
#[repr(C)]
struct GpInput {
    ver: u32,
    cb: H,
    no_bg_thread: i32,
    no_codecs: i32,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> H;
    fn GetModuleFileNameW(m: H, b: *mut u16, n: u32) -> u32;
    fn GetCommandLineW() -> *const u16;
    fn ExitProcess(c: u32) -> !;
    fn QueryPerformanceCounter(c: *mut i64) -> i32;
    fn QueryPerformanceFrequency(f: *mut i64) -> i32;
    fn CloseHandle(h: H) -> i32;
    fn GetCurrentProcess() -> H;
    fn SetProcessWorkingSetSize(p: H, min: usize, max: usize) -> i32;
    fn GetSystemPowerStatus(p: *mut Power) -> i32;
    fn CreateMutexW(sa: H, own: i32, name: *const u16) -> H;
    fn GetLastError() -> u32;
    fn GetSystemDirectoryW(b: *mut u16, n: u32) -> u32;
    fn GetFileAttributesW(p: *const u16) -> u32;
    fn CreateFileW(p: *const u16, a: u32, s: u32, sa: H, d: u32, f: u32, t: H) -> H;
    fn WriteFile(h: H, b: *const u16, n: u32, w: *mut u32, o: H) -> i32;
    fn DeleteFileW(p: *const u16) -> i32;
    fn CreateProcessW(
        app: *const u16,
        cmd: *mut u16,
        pa: H,
        ta: H,
        inherit: i32,
        flags: u32,
        env: H,
        dir: *const u16,
        si: *const [usize; 13],
        pi: *mut [H; 3],
    ) -> i32;
    fn WaitForSingleObject(h: H, ms: u32) -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassExW(c: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex: u32,
        cls: *const u16,
        name: *const u16,
        style: u32,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        parent: H,
        menu: H,
        inst: H,
        param: H,
    ) -> H;
    fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostQuitMessage(c: i32);
    fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    fn FindWindowW(c: *const u16, n: *const u16) -> H;
    fn ShowWindow(h: H, c: i32) -> i32;
    fn SetWindowPos(h: H, after: H, x: i32, y: i32, w: i32, hh: i32, f: u32) -> i32;
    fn SetForegroundWindow(h: H) -> i32;
    fn AllowSetForegroundWindow(pid: u32) -> i32;
    fn SetWindowRgn(h: H, rgn: H, redraw: i32) -> i32;
    fn InvalidateRect(h: H, r: *const Rect, erase: i32) -> i32;
    fn BeginPaint(h: H, ps: *mut Paint) -> H;
    fn EndPaint(h: H, ps: *const Paint) -> i32;
    fn GetDC(h: H) -> H;
    fn ReleaseDC(h: H, dc: H) -> i32;
    fn FillRect(dc: H, r: *const Rect, b: H) -> i32;
    fn DrawTextW(dc: H, s: *const u16, n: i32, r: *mut Rect, f: u32) -> i32;
    fn LoadImageW(i: H, n: *const u16, t: u32, w: i32, h: i32, f: u32) -> H;
    fn LoadCursorW(i: H, n: *const u16) -> H;
    fn SetTimer(h: H, id: usize, ms: u32, f: H) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
    fn TrackMouseEvent(t: *mut Tme) -> i32;
    fn GetCursorPos(p: *mut Pt) -> i32;
    fn GetSystemMetrics(i: i32) -> i32;
    fn SystemParametersInfoW(a: u32, b: u32, p: H, f: u32) -> i32;
    fn RegisterWindowMessageW(s: *const u16) -> u32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(m: H, f: u32, id: usize, s: *const u16) -> i32;
    fn TrackPopupMenu(m: H, f: u32, x: i32, y: i32, r: i32, h: H, rc: *const Rect) -> i32;
    fn DestroyMenu(m: H) -> i32;
    fn MessageBoxW(hwnd: H, body: *const u16, title: *const u16, flags: u32) -> i32;
    fn SetCursor(h: H) -> H;
    fn ChangeWindowMessageFilterEx(h: H, m: u32, action: u32, s: H) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: H) -> H;
    fn CreateDIBSection(
        dc: H,
        bmi: *const Bih,
        usage: u32,
        bits: *mut H,
        section: H,
        offset: u32,
    ) -> H;
    fn SelectObject(dc: H, o: H) -> H;
    fn DeleteObject(o: H) -> i32;
    fn DeleteDC(dc: H) -> i32;
    fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, op: u32) -> i32;
    fn CreateSolidBrush(c: u32) -> H;
    fn CreateFontW(
        h: i32,
        w: i32,
        esc: i32,
        ori: i32,
        weight: i32,
        it: u32,
        un: u32,
        st: u32,
        cs: u32,
        op: u32,
        cp: u32,
        q: u32,
        pf: u32,
        face: *const u16,
    ) -> H;
    fn SetTextColor(dc: H, c: u32) -> u32;
    fn SetBkMode(dc: H, m: i32) -> i32;
    fn CreateRoundRectRgn(a: i32, b: i32, c: i32, d: i32, w: i32, h: i32) -> H;
    fn GetDeviceCaps(dc: H, i: i32) -> i32;
}
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(m: u32, d: *mut Nid) -> i32;
    fn SHAppBarMessage(m: u32, d: *mut AppBar) -> usize;
}
#[link(name = "powrprof")]
extern "system" {
    fn CallNtPowerInformation(level: u32, i: H, il: u32, o: *mut [i32; 8], ol: u32) -> i32;
}
#[link(name = "advapi32")]
extern "system" {
    fn GetUserNameW(b: *mut u16, n: *mut u32) -> i32;
}
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const GpInput, output: H) -> i32;
    fn GdipCreateFromHDC(dc: H, g: *mut H) -> i32;
    fn GdipDeleteGraphics(g: H) -> i32;
    fn GdipSetSmoothingMode(g: H, m: i32) -> i32;
    fn GdipCreateSolidFill(c: u32, b: *mut H) -> i32;
    fn GdipSetSolidFillColor(b: H, c: u32) -> i32;
    fn GdipCreateLineBrush(
        a: *const PF,
        b: *const PF,
        c1: u32,
        c2: u32,
        wrap: i32,
        o: *mut H,
    ) -> i32;
    fn GdipDeleteBrush(b: H) -> i32;
    fn GdipCreatePen1(c: u32, w: F, unit: i32, p: *mut H) -> i32;
    fn GdipSetPenStartCap(p: H, cap: i32) -> i32;
    fn GdipSetPenEndCap(p: H, cap: i32) -> i32;
    fn GdipSetPenColor(p: H, c: u32) -> i32;
    fn GdipSetPenWidth(p: H, w: F) -> i32;
    fn GdipDeletePen(p: H) -> i32;
    fn GdipFillEllipse(g: H, b: H, x: F, y: F, w: F, h: F) -> i32;
    fn GdipFillPolygon(g: H, b: H, p: *const PF, n: i32, mode: i32) -> i32;
    fn GdipDrawLine(g: H, p: H, x1: F, y1: F, x2: F, y2: F) -> i32;
    fn GdipDrawArc(g: H, p: H, x: F, y: F, w: F, h: F, start: F, sweep: F) -> i32;
    fn GdipCreatePath(mode: i32, p: *mut H) -> i32;
    fn GdipAddPathArc(p: H, x: F, y: F, w: F, h: F, start: F, sweep: F) -> i32;
    fn GdipClosePathFigure(p: H) -> i32;
    fn GdipFillPath(g: H, b: H, p: H) -> i32;
    fn GdipDrawPath(g: H, pen: H, p: H) -> i32;
    fn GdipDeletePath(p: H) -> i32;
    fn GdipResetPath(p: H) -> i32;
}

/// Null-terminated UTF-16 literal (ASCII only), stored once in the binary.
macro_rules! w {
    ($s:literal) => {{
        const S: &str = concat!($s, "\0");
        static W: [u16; S.len()] = {
            let b = S.as_bytes();
            let mut o = [0u16; S.len()];
            let mut i = 0;
            while i < b.len() {
                o[i] = b[i] as u16;
                i += 1;
            }
            o
        };
        W.as_ptr()
    }};
}

mod hardware; // down here because it uses w!

const WM_ACTIVATE: u32 = 0x0006;
const WM_PAINT: u32 = 0x000F;
const WM_CLOSE: u32 = 0x0010;
const WM_ERASEBKGND: u32 = 0x0014;
const WM_KEYDOWN: u32 = 0x0100;
const WM_TIMER: u32 = 0x0113;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_LBUTTONDOWN: u32 = 0x0201;
const WM_LBUTTONUP: u32 = 0x0202;
const WM_RBUTTONUP: u32 = 0x0205;
const WM_MOUSELEAVE: u32 = 0x02A3;
const WM_REFRESH: u32 = 0x8001;
const WM_TRAY: u32 = 0x8002; // tray icon mouse events
const WM_SHOWME: u32 = 0x8003; // sent by a second copy of the app

const T_FRAME: usize = 2;
const T_BLINK: usize = 3;
const T_UNBLINK: usize = 4;
const T_HAPPY: usize = 5;

const BLOB: Rect = Rect {
    l: 6,
    t: 2,
    r: 66,
    b: 62,
};

// Colors. GDI+ takes 0xAARRGGBB, GDI text takes 0x00BBGGRR.
const BG: u32 = 0x002F_292A;
const TEXT: u32 = 0x00F3_EDEE;
const DIM: u32 = 0x00AA_9A9D;
const C_BORDER: u32 = 0xFF3E_3C46;
const C_TRACK: u32 = 0xFF48_4652;
const C_HOVER: u32 = 0xFF3A_3842;
const ALL: u32 = u32::MAX;
const MASCOT: u32 = 1;

fn wlen(s: &[u16]) -> usize {
    s.iter().position(|&c| c == 0).unwrap_or(s.len())
}
/// Length of a null-terminated string we did not allocate.
unsafe fn zlen(mut p: *const u16) -> usize {
    let mut n = 0;
    while *p != 0 {
        p = p.add(1);
        n += 1;
    }
    n
}

/// Appends ASCII `s` to the null-terminated string in `d`, returns the new length.
fn cat(d: &mut [u16], s: &[u8]) -> usize {
    let mut n = wlen(d);
    for &c in s {
        if n + 1 >= d.len() {
            break;
        }
        d[n] = c as u16;
        n += 1;
    }
    d[n] = 0;
    n
}
fn cat_num(d: &mut [u16], mut v: u32) {
    let mut t = [0u8; 10];
    let mut i = t.len();
    loop {
        i -= 1;
        t[i] = b'0' + (v % 10) as u8;
        v /= 10;
        if v == 0 {
            break;
        }
    }
    cat(d, &t[i..]);
}

unsafe fn now() -> i64 {
    let mut c = 0;
    QueryPerformanceCounter(&mut c);
    c
}

// These three handles live exactly as long as the panel. A graphics
// context still ends before GDI text touches the same device context.
struct PaintTools {
    b: H,
    p: H,
    path: H,
}
struct Gx<'a> {
    g: H,
    tools: &'a PaintTools,
}
impl<'a> Gx<'a> {
    unsafe fn new(dc: H, tools: &'a PaintTools) -> Self {
        let mut g = null_mut();
        GdipCreateFromHDC(dc, &mut g);
        GdipSetSmoothingMode(g, 4);
        Self { g, tools }
    }
    unsafe fn brush(&self, c: u32) -> H {
        GdipSetSolidFillColor(self.tools.b, c);
        self.tools.b
    }
    unsafe fn pen(&self, c: u32, w: F) -> H {
        GdipSetPenColor(self.tools.p, c);
        GdipSetPenWidth(self.tools.p, w);
        self.tools.p
    }
    unsafe fn ellipse(&self, c: u32, x: F, y: F, rx: F, ry: F) {
        GdipFillEllipse(self.g, self.brush(c), x - rx, y - ry, 2.0 * rx, 2.0 * ry);
    }
    unsafe fn line(&self, c: u32, w: F, x1: F, y1: F, x2: F, y2: F) {
        GdipDrawLine(self.g, self.pen(c, w), x1, y1, x2, y2);
    }
    unsafe fn arc(&self, c: u32, w: F, x: F, y: F, rx: F, ry: F, start: F, sweep: F) {
        GdipDrawArc(
            self.g,
            self.pen(c, w),
            x - rx,
            y - ry,
            2.0 * rx,
            2.0 * ry,
            start,
            sweep,
        );
    }
    unsafe fn round_rect(&self, c: u32, l: F, t: F, r: F, b: F, rad: F, stroke: bool) {
        let path = self.tools.path;
        GdipResetPath(path);
        let d = rad * 2.0;
        GdipAddPathArc(path, l, t, d, d, 180.0, 90.0);
        GdipAddPathArc(path, r - d, t, d, d, 270.0, 90.0);
        GdipAddPathArc(path, r - d, b - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, l, b - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
        if stroke {
            GdipDrawPath(self.g, self.pen(c, 1.0), path);
        } else {
            GdipFillPath(self.g, self.brush(c), path);
        }
    }
}

impl Drop for Gx<'_> {
    fn drop(&mut self) {
        unsafe {
            GdipDeleteGraphics(self.g);
        }
    }
}

unsafe fn text(dc: H, s: *const u16, r: Rect, font: H, color: u32, flags: u32) {
    let mut r = r;
    SelectObject(dc, font);
    SetTextColor(dc, color);
    // DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX | DT_END_ELLIPSIS
    DrawTextW(dc, s, -1, &mut r, flags | 0x20 | 0x4 | 0x800 | 0x8000);
}

const WIDTH: i32 = 320;
const HEIGHT: i32 = 154;
const WM_POWER: u32 = 0x0218; // WM_POWERBROADCAST
const T_POWER: usize = 6;
const T_TRAY: usize = 10;
const GREEN: u32 = 0xff71e59a;
const MINT: u32 = 0x009ae571;
const WARN: u32 = 0x0084caff;
const CLASS: *const u16 = w!("TinyCharge");
const TASK: *const u16 = w!("\\Tasks\\TinyCharge");
#[repr(C)]
#[derive(Copy, Clone, PartialEq, Eq)]
struct Power {
    ac: u8,
    flags: u8,
    pct: u8,
    saver: u8,
    left: u32,
    full: u32,
    rate: i32, // ours, not part of the Windows struct: mW into the battery
}

fn power() -> Power {
    unsafe {
        let mut p: Power = zeroed();
        if GetSystemPowerStatus(&mut p) == 0
            || p.ac > 1
            || p.pct > 100
            || (p.flags != 255 && p.flags & 128 != 0)
        {
            p.ac = 255;
            p.pct = 255
        }
        // SystemBatteryState. Index 4 is the charge rate, negative when draining.
        let mut b = [0i32; 8];
        p.rate = if CallNtPowerInformation(5, null_mut(), 0, &mut b, 32) == 0 {
            b[4]
        } else {
            i32::MIN
        };
        p
    }
}
impl Power {
    /// Windows' charging flag can stay on while this laptop holds, so go by
    /// the power really flowing in. The flag is only for when that's unknown.
    fn charging(self) -> bool {
        if self.rate == i32::MIN {
            self.flags != 255 && self.flags & 8 != 0
        } else {
            self.rate > 1000
        }
    }
}
impl Canvas for Gx<'_> {
    fn line(&self, c: u32, w: F, x: F, y: F, xx: F, yy: F) {
        unsafe { Gx::line(self, c, w, x, y, xx, yy) }
    }
    fn ellipse(&self, c: u32, x: F, y: F, rx: F, ry: F) {
        unsafe { Gx::ellipse(self, c, x, y, rx, ry) }
    }
    fn arc(&self, c: u32, w: F, x: F, y: F, rx: F, ry: F, start: F, sweep: F) {
        unsafe { Gx::arc(self, c, w, x, y, rx, ry, start, sweep) }
    }
    fn poly(&self, c: u32, points: &[PF]) {
        unsafe {
            GdipFillPolygon(
                self.g,
                self.brush(c),
                points.as_ptr(),
                points.len() as i32,
                0,
            );
        }
    }
    fn body(&self, points: &[PF], top: PF, bot: PF) {
        unsafe {
            let mut grad = null_mut();
            if GdipCreateLineBrush(&top, &bot, blob::TOP, blob::BOTTOM, 1, &mut grad) == 0 {
                GdipFillPolygon(self.g, grad, points.as_ptr(), points.len() as i32, 0);
                GdipDeleteBrush(grad);
            } else {
                self.poly(GREEN, points)
            }
        }
    }
}
struct App {
    hwnd: H,
    dpi: i32,
    w: i32,
    h: i32,
    visible: bool,
    hidden_at: i64,
    font: H,
    font_big: H,
    font_title: H,
    font_small: H,
    bg: H,
    icon: H,
    tools: PaintTools,
    taskbar_msg: u32,
    dc: H,
    bmp: H,
    bw: i32,
    bh: i32,
    dirty: u32,
    gdip: bool,
    freq: i64,
    last: i64,
    fast: bool,
    anim: Anim,
    eye: (i32, i32),
    blink: bool,
    happy: bool,
    rng: u32,
    tracking: bool,
    hover: u8,
    power: Power,
    on: bool,
    low: u8, // lowest level since plugging in, to notice a real climb
    fail: Option<Fail>,
}
static mut G: App = unsafe { zeroed() };
// Only the window thread dispatches messages. Zero means idle, one means
// busy, two means a power change arrived while busy.
static DISPATCH: AtomicU8 = AtomicU8::new(0);
fn app() -> &'static mut App {
    unsafe { &mut *addr_of_mut!(G) }
}
impl App {
    fn s(&self, v: i32) -> i32 {
        v * self.dpi / 96
    }
    fn u(&self) -> F {
        self.dpi as F / 96.0
    }
    fn blob_rect(&self) -> Rect {
        Rect {
            l: self.s(BLOB.l),
            t: self.s(BLOB.t),
            r: self.s(BLOB.r),
            b: self.s(BLOB.b),
        }
    }
    fn rand(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }
    fn read_power(&mut self) {
        self.power = power();
        if !self.on || self.power.ac != 1 || self.power.pct < self.low {
            self.low = self.power.pct;
        }
    }
    /// The limit is on, but the battery is clearly still filling up above it.
    fn overrun(&self) -> bool {
        let p = self.power;
        p.pct <= 100 && p.pct > LIMIT as u8 + 1 && (p.charging() || p.pct > self.low + 1)
    }
    fn holding(&self) -> bool {
        self.on && self.fail.is_none() && self.power.ac == 1 && !self.power.charging() && !self.overrun()
    }
    /// The blob naps while the battery is on hold.
    fn sleeping(&self) -> bool {
        self.holding() && !self.tracking
    }
    unsafe fn dirty(&mut self, mask: u32) {
        self.dirty |= mask;
        if self.visible {
            let r = self.blob_rect();
            InvalidateRect(self.hwnd, if mask == MASCOT { &r } else { null() }, 0);
        }
    }
    unsafe fn kick(&mut self, ds: F, dw: F) {
        self.anim.kick(ds, dw);
        if !self.fast && self.visible {
            self.fast = true;
            self.last = now();
            SetTimer(self.hwnd, T_FRAME, 15, null_mut());
        }
    }
    unsafe fn frame(&mut self) {
        let t = now();
        // The stars fly past the edge of the blob's own area, up to the frame that wipes the last one.
        let area = if self.anim.sparkling() { ALL } else { MASCOT };
        self.anim
            .step(((t - self.last) as F / self.freq as F).clamp(0., 0.05));
        self.last = t;
        self.dirty(area);
        if !self.anim.active() {
            self.fast = false;
            KillTimer(self.hwnd, T_FRAME);
        }
    }
    unsafe fn schedule_blink(&mut self) {
        if self.sleeping() || !self.visible {
            return;
        }
        let ms = 2500 + self.rand() % 4500;
        SetTimer(self.hwnd, T_BLINK, ms, null_mut());
    }

    unsafe fn poke(&mut self) {
        let side = if self.rand() & 1 == 0 { 2.2 } else { -2.2 };
        self.kick(3.2, side);
        let dice = self.rand();
        self.anim.burst(dice);
        self.happy = true;
        self.dirty(MASCOT);
        SetTimer(self.hwnd, T_HAPPY, 900, null_mut());
    }

    /// Eyes follow the mouse a little.
    unsafe fn look(&mut self, x: i32, y: i32) {
        let e = if x < 0 {
            (0, 0)
        } else {
            (
                (x - self.s(36)) * 12 / self.s(140),
                (y - self.s(46)) * 8 / self.s(90),
            )
        };
        let e = (e.0.clamp(-12, 12), e.1.clamp(-8, 8));
        if e != self.eye {
            self.eye = e;
            if !self.sleeping() {
                self.dirty(MASCOT);
            }
        }
    }

    fn hit(&self, x: i32, y: i32) -> u8 {
        match (x * 96 / self.dpi, y * 96 / self.dpi) {
            (6..=66, 2..=62) => 1,
            (16..=304, 100..=138) => 2,
            _ => 0,
        }
    }
    unsafe fn hover_at(&mut self, x: i32, y: i32) {
        let n = self.hit(x, y);
        if n != 0 {
            SetCursor(LoadCursorW(null_mut(), 32649 as *const u16));
        }
        if self.hover != n {
            if n == 1 {
                self.kick(0.85, 0.7)
            }
            self.hover = n;
            self.dirty(ALL);
        }
    }
    /// Reads the battery and, when the limit is on, makes sure the firmware
    /// still has it. Runs at start, on wake and on Windows' power changes.
    unsafe fn sync(&mut self) {
        self.read_power();
        if self.on {
            self.fail = hardware::set_limit(true).err();
        }
        self.dirty(ALL);
        self.tray(1);
    }
    unsafe fn press(&mut self) {
        // After a failure the button retries what was asked for.
        let want = if self.fail.is_some() { self.on } else { !self.on };
        self.on = want;
        self.fail = hardware::set_limit(want).err();
        if want || self.fail.is_none() {
            hardware::save(want);
        }
        if self.fail.is_none() {
            self.poke();
        }
        self.read_power();
        self.dirty(ALL);
        self.tray(1);
    }
    fn status(&self, d: &mut [u16]) {
        if let Some(Fail(step, code)) = self.fail {
            if step == 1 {
                cat(d, b"Only for the AERO X16 1VH");
            } else {
                cat(d, b"Failed: step ");
                cat_num(d, step as u32);
                cat(d, b", code ");
                cat_num(d, code);
            }
            return;
        }
        let p = self.power;
        let s: &[u8] = match (self.on, p.ac) {
            (_, 255) => b"No battery data",
            (true, 0) => b"On battery, limit is on",
            (true, _) if self.overrun() => {
                cat(d, b"Past 80%, charging");
                if p.rate > 1000 {
                    cat(d, b" at ");
                    cat_num(d, p.rate as u32 / 1000);
                    cat(d, b" W");
                }
                return;
            }
            (true, _) if p.charging() => b"Charging, stops at 80%",
            (true, _) => b"Plugged in, holding",
            (false, 0) => b"On battery, limit is off",
            (false, _) if p.charging() => b"Charging to 100%",
            _ => b"Plugged in, limit is off",
        };
        cat(d, s);
    }
    unsafe fn render(&mut self) {
        if self.bw != self.w || self.bh != self.h {
            if !self.dc.is_null() {
                DeleteDC(self.dc);
                DeleteObject(self.bmp);
            }
            let bih = Bih {
                size: size_of::<Bih>() as u32,
                w: self.w,
                h: -self.h,
                planes: 1,
                bits: 32,
                compression: 0,
                image: 0,
                xppm: 0,
                yppm: 0,
                used: 0,
                important: 0,
            };
            let mut bits = null_mut();
            self.dc = CreateCompatibleDC(null_mut());
            self.bmp = CreateDIBSection(self.dc, &bih, 0, &mut bits, null_mut(), 0);
            SelectObject(self.dc, self.bmp);
            SetBkMode(self.dc, 1); // transparent text
            self.bw = self.w;
            self.bh = self.h;
            self.dirty = ALL;
        }
        let m = self.dirty;
        if m == 0 {
            return;
        }
        self.dirty = 0;
        let dc = self.dc;
        let u = self.u();
        let full = m == ALL;
        let r = if full {
            Rect { l: 0, t: 0, r: self.w, b: self.h }
        } else {
            self.blob_rect()
        };
        FillRect(dc, &r, self.bg);
        let lit = !self.on || self.fail.is_some();
        {
            let gx = Gx::new(dc, &self.tools);
            self.anim.paint(
                &gx,
                36. * u,
                58. * u,
                0.49 * u,
                self.eye,
                self.happy,
                self.blink || self.sleeping(),
            );
            if !full {
                return;
            }
            gx.round_rect(C_BORDER, 0., 0., (self.w - 1) as F, (self.h - 1) as F, 10. * u, true);
            // Battery bar, with a notch where charging stops.
            gx.line(C_TRACK, 5. * u, 19. * u, 78. * u, 301. * u, 78. * u);
            if self.power.pct <= 100 {
                let x = (19. + 2.82 * self.power.pct as F) * u;
                gx.line(GREEN, 5. * u, 19. * u, 78. * u, x, 78. * u);
            }
            if self.on {
                let x = (19. + 2.82 * LIMIT as F) * u;
                gx.line(0xfff1fff4, 2.5 * u, x, 72. * u, x, 84. * u);
            }
            let c = match (lit, self.hover == 2) {
                (true, true) => 0xffa2f6bd,
                (true, false) => GREEN,
                (false, true) => C_TRACK,
                _ => C_HOVER,
            };
            gx.round_rect(c, 16. * u, 100. * u, 304. * u, 138. * u, 8. * u, false);
        }
        let label = |s: *const u16, (l, t, r, b): (i32, i32, i32, i32), font, color, align| {
            let r = Rect { l: self.s(l), t: self.s(t), r: self.s(r), b: self.s(b) };
            text(dc, s, r, font, color, align)
        };
        let mut pct = [0; 8];
        if self.power.pct <= 100 {
            cat_num(&mut pct, self.power.pct as u32);
            cat(&mut pct, b"%");
        } else {
            cat(&mut pct, b"--");
        }
        let mut state = [0; 64];
        self.status(&mut state);
        let c = if self.fail.is_some() { WARN } else { DIM };
        label(w!("TinyCharge"), (72, 12, 226, 32), self.font_title, TEXT, 0);
        label(state.as_ptr(), (72, 32, 238, 51), self.font_small, c, 0);
        label(pct.as_ptr(), (235, 12, 304, 51), self.font_big, MINT, 2);
        let caption = if self.fail.is_some() {
            w!("Try again")
        } else if self.on {
            w!("Turn off and charge to 100%")
        } else {
            w!("Stop charging at 80%")
        };
        let c = if lit { 0x0021_3918 } else { TEXT };
        label(caption, (16, 100, 304, 138), self.font, c, 1);
    }
    unsafe fn layout(&mut self) {
        let (w, h) = (self.s(WIDTH), self.s(HEIGHT));
        let resized = w != self.w || h != self.h;
        self.w = w;
        self.h = h;
        let mut wa = Rect {
            l: 0,
            t: 0,
            r: 0,
            b: 0,
        };
        SystemParametersInfoW(0x30, 0, &mut wa as *mut Rect as H, 0); // SPI_GETWORKAREA
        let mut ab: AppBar = zeroed();
        ab.size = size_of::<AppBar>() as u32;
        ab.edge = 3; // bottom, if the taskbar can't be found
        SHAppBarMessage(5, &mut ab); // ABM_GETTASKBARPOS
        let m = self.s(10);
        let x = if ab.edge == 0 { wa.l + m } else { wa.r - w - m };
        let y = if ab.edge == 1 { wa.t + m } else { wa.b - h - m };
        // HWND_TOPMOST, SWP_NOACTIVATE
        SetWindowPos(self.hwnd, -1isize as H, x, y, w, h, 0x10);
        if resized {
            let rad = self.s(20);
            SetWindowRgn(
                self.hwnd,
                CreateRoundRectRgn(0, 0, w + 1, h + 1, rad, rad),
                1,
            );
        }
    }

    unsafe fn show(&mut self) {
        if self.visible {
            SetForegroundWindow(self.hwnd);
            return;
        }
        if !self.gdip {
            let mut token = 0usize;
            let input = GpInput { ver: 1, cb: null_mut(), no_bg_thread: 0, no_codecs: 0 };
            GdiplusStartup(&mut token, &input, null_mut());
            let screen = GetDC(null_mut());
            self.dpi = GetDeviceCaps(screen, 90).max(96);
            ReleaseDC(null_mut(), screen);
            self.bg = CreateSolidBrush(BG);
            let font = |px, weight| {
                CreateFontW(-self.s(px), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI"))
            };
            let fonts = (font(13, 400), font(15, 600), font(12, 400), font(23, 600));
            (self.font, self.font_title, self.font_small, self.font_big) = fonts;
            self.gdip = true;
        }
        let t = &mut self.tools;
        GdipCreateSolidFill(0, &mut t.b);
        GdipCreatePen1(0, 1.0, 0, &mut t.p);
        GdipSetPenStartCap(t.p, 2);
        GdipSetPenEndCap(t.p, 2);
        GdipCreatePath(0, &mut t.path);
        self.visible = true;
        self.sync();
        self.layout();
        self.anim = Anim::open();
        self.dirty = ALL;
        self.render(); // fully drawn before it appears: no flash
        ShowWindow(self.hwnd, 5); // SW_SHOW
        InvalidateRect(self.hwnd, null(), 0);
        SetForegroundWindow(self.hwnd);
        self.fast = false;
        let side = if self.rand() & 1 == 0 { 1.2 } else { -1.2 };
        self.kick(0.0, side);
        self.schedule_blink();
        SetTimer(self.hwnd, T_POWER, 2000, null_mut());
    }

    unsafe fn hide(&mut self) {
        if !self.visible {
            return;
        }
        self.visible = false;
        self.hidden_at = now();
        self.hover = 0;
        self.tracking = false;
        self.eye = (0, 0);
        self.blink = false;
        self.happy = false;
        self.anim = Anim::default();
        for t in [T_FRAME, T_BLINK, T_UNBLINK, T_HAPPY, T_POWER] {
            KillTimer(self.hwnd, t);
        }
        ShowWindow(self.hwnd, 0);
        GdipDeleteBrush(self.tools.b);
        GdipDeletePen(self.tools.p);
        GdipDeletePath(self.tools.path);
        self.tools = zeroed();
        if !self.dc.is_null() {
            DeleteDC(self.dc);
            DeleteObject(self.bmp);
            self.dc = null_mut();
            self.bw = 0;
        }
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }

    unsafe fn tray(&mut self, op: u32) {
        let mut n: Nid = zeroed();
        n.size = size_of::<Nid>() as u32;
        n.hwnd = self.hwnd;
        n.id = 1;
        n.flags = if op == 1 { 4 } else { 7 };
        n.cbmsg = WM_TRAY;
        n.icon = self.icon;
        if self.power.pct <= 100 {
            cat_num(&mut n.tip, self.power.pct as u32);
            cat(&mut n.tip, b"%  ");
        }
        self.status(&mut n.tip);
        // Explorer may not be ready at sign-in, so try again shortly.
        if Shell_NotifyIconW(op, &mut n) == 0 && op == 0 && Shell_NotifyIconW(1, &mut n) == 0 {
            SetTimer(self.hwnd, T_TRAY, 3000, null_mut());
        }
    }
    unsafe fn menu(&mut self) {
        self.hide();
        let auto = autostart(None);
        let m = CreatePopupMenu();
        AppendMenuW(m, if auto { 8 } else { 0 }, 1, w!("Start with Windows"));
        AppendMenuW(m, 0, 2, w!("Exit"));
        let mut pt: Pt = zeroed();
        GetCursorPos(&mut pt);
        SetForegroundWindow(self.hwnd);
        let cmd = TrackPopupMenu(m, 0x1a2, pt.x, pt.y, 0, self.hwnd, null());
        DestroyMenu(m);
        PostMessageW(self.hwnd, 0, 0, 0);
        match cmd {
            1 if autostart(Some(!auto)) == auto => {
                MessageBoxW(
                    null_mut(),
                    w!("Windows did not accept the startup setting."),
                    w!("TinyCharge"),
                    0x30,
                );
            }
            2 => PostQuitMessage(0),
            _ => {}
        }
    }
}

/// Start with Windows. The app needs administrator rights, which the usual Run
/// key can't give, so this is a sign-in task. Returns whether it is set.
unsafe fn autostart(set: Option<bool>) -> bool {
    let mut path = [0u16; 320];
    GetSystemDirectoryW(path.as_mut_ptr(), 260);
    let dir = wlen(&path);
    if let Some(on) = set {
        let mut cmd = [0u16; 400];
        let mut xml = [0u16; 320];
        if on {
            let n = GetModuleFileNameW(null_mut(), xml.as_mut_ptr(), 260) as usize;
            let mut doc = [0u16; 1600];
            doc[0] = 0xfeff;
            let mut user = [0u16; 257];
            GetUserNameW(user.as_mut_ptr(), &mut 257);
            cat(&mut doc, b"<?xml version=\"1.0\" encoding=\"UTF-16\"?><Task version=\"1.2\" xmlns=\"http://schemas.microsoft.com/windows/2004/02/mit/task\"><Triggers><LogonTrigger><UserId>");
            cat_xml(&mut doc, &user);
            cat(&mut doc, b"</UserId></LogonTrigger></Triggers><Principals><Principal id=\"A\"><UserId>");
            cat_xml(&mut doc, &user);
            // The defaults would skip or kill the task on battery power.
            cat(&mut doc, b"</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals><Settings><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit></Settings><Actions Context=\"A\"><Exec><Command>");
            cat_xml(&mut doc, &xml[..n]);
            let len = cat(&mut doc, b"</Command><Arguments>/tray</Arguments></Exec></Actions></Task>");
            cat(&mut xml, b".xml");
            let f = CreateFileW(xml.as_ptr(), 0x4000_0000, 0, null_mut(), 2, 0x80, null_mut());
            let mut done = 0;
            if f as isize == -1 {
                return false;
            }
            WriteFile(f, doc.as_ptr(), len as u32 * 2, &mut done, null_mut());
            CloseHandle(f);
            cat(&mut cmd, b"schtasks /create /tn TinyCharge /f /xml \"");
            cat16(&mut cmd, &xml);
            cat(&mut cmd, b"\"");
        } else {
            cat(&mut cmd, b"schtasks /delete /tn TinyCharge /f");
        }
        cat(&mut path, b"\\schtasks.exe");
        let mut si = [0usize; 13];
        si[0] = 104;
        let mut pi = [null_mut(); 3];
        // CREATE_NO_WINDOW
        if CreateProcessW(path.as_ptr(), cmd.as_mut_ptr(), null_mut(), null_mut(), 0, 0x0800_0000, null_mut(), null(), &si, &mut pi) != 0 {
            WaitForSingleObject(pi[0], 15000);
            CloseHandle(pi[0]);
            CloseHandle(pi[1]);
        }
        if on {
            DeleteFileW(xml.as_ptr());
        }
        path[dir] = 0;
    }
    cat16(&mut path, core::slice::from_raw_parts(TASK, zlen(TASK)));
    GetFileAttributesW(path.as_ptr()) != u32::MAX
}
fn cat16(d: &mut [u16], s: &[u16]) {
    let n = wlen(d);
    for (i, &c) in s[..wlen(s)].iter().enumerate() {
        if n + i + 1 < d.len() {
            d[n + i] = c;
            d[n + i + 1] = 0;
        }
    }
}
/// Like `cat16`, for text inside XML. File and user names can't hold < or >.
fn cat_xml(d: &mut [u16], s: &[u16]) {
    for &c in &s[..wlen(s)] {
        if c == b'&' as u16 {
            cat(d, b"&amp;");
        } else {
            cat16(d, &[c]);
        }
    }
}

fn xy(l: isize) -> (i32, i32) {
    (
        (l & 0xFFFF) as i16 as i32,
        ((l >> 16) & 0xFFFF) as i16 as i32,
    )
}

unsafe extern "system" fn wndproc(h: H, m: u32, w: usize, l: isize) -> isize {
    // Window calls may send nested messages while App is in use.
    if DISPATCH.load(Ordering::Relaxed) != 0 {
        if m == WM_POWER {
            DISPATCH.store(2, Ordering::Relaxed);
            return 1;
        }
        return DefWindowProcW(h, m, w, l);
    }
    DISPATCH.store(1, Ordering::Relaxed);
    let value = process(h, m, w, l);
    if DISPATCH.load(Ordering::Relaxed) > 1 {
        PostMessageW(h, WM_REFRESH, 0, 0);
    }
    DISPATCH.store(0, Ordering::Relaxed);
    value
}
unsafe fn process(h: H, m: u32, w: usize, l: isize) -> isize {
    let a = app();
    match m {
        WM_PAINT => {
            let mut ps: Paint = zeroed();
            let dc = BeginPaint(h, &mut ps);
            if a.visible {
                a.render();
                let r = ps.rc;
                BitBlt(dc, r.l, r.t, r.r - r.l, r.b - r.t, a.dc, r.l, r.t, 0x00CC_0020);
            }
            EndPaint(h, &ps);
        }
        WM_ERASEBKGND => return 1,
        // Lost focus: tuck away like a flyout.
        WM_ACTIVATE => {
            if w & 0xFFFF == 0 {
                a.hide()
            }
        }
        WM_CLOSE => a.hide(),
        WM_KEYDOWN => {
            if w == 0x1B {
                a.hide()
            }
        }
        WM_TIMER if w == T_TRAY => {
            KillTimer(h, w);
            a.tray(0);
        }
        WM_TIMER if !a.visible => {
            KillTimer(h, w);
        }
        WM_TIMER => match w {
            // Only while the panel is open: keep the numbers live.
            T_POWER => {
                let old = a.power;
                a.read_power();
                if a.power != old {
                    a.dirty(ALL);
                }
            }
            T_FRAME => a.frame(),
            T_BLINK => {
                KillTimer(h, T_BLINK);
                if !a.sleeping() && !a.happy {
                    a.blink = true;
                    a.dirty(MASCOT);
                    if a.rand() % 3 == 0 {
                        let side = if a.rand() & 1 == 0 { 0.9 } else { -0.9 };
                        a.kick(0.5, side); // little idle wiggle
                    }
                    SetTimer(h, T_UNBLINK, 120, null_mut());
                } else {
                    a.schedule_blink();
                }
            }
            T_UNBLINK => {
                KillTimer(h, T_UNBLINK);
                a.blink = false;
                a.dirty(MASCOT);
                a.schedule_blink();
            }
            T_HAPPY => {
                KillTimer(h, T_HAPPY);
                a.happy = false;
                a.dirty(MASCOT);
            }
            _ => {}
        },
        WM_MOUSEMOVE if a.visible => {
            let (x, y) = xy(l);
            if !a.tracking {
                let mut t = Tme { size: size_of::<Tme>() as u32, flags: 2, hwnd: h, hover: 0 };
                TrackMouseEvent(&mut t); // TME_LEAVE
                a.tracking = true;
                a.schedule_blink();
                a.dirty(MASCOT);
            }
            a.hover_at(x, y);
            a.look(x, y);
        }
        WM_MOUSELEAVE if a.visible => {
            a.tracking = false;
            a.hover_at(-1, -1);
            a.look(-1, -1);
            a.dirty(MASCOT);
        }
        WM_LBUTTONDOWN if a.visible => {
            let (x, y) = xy(l);
            match a.hit(x, y) {
                1 => a.poke(),
                2 => a.press(),
                _ => {}
            }
        }
        // Plugged, unplugged, level changed, or woke from sleep.
        WM_POWER => {
            if matches!(w, 7 | 10 | 18) {
                a.sync();
            }
            return 1;
        }
        WM_REFRESH => a.sync(),
        WM_SHOWME => a.show(),
        WM_TRAY => match l as u32 {
            WM_LBUTTONUP => {
                // A click on the icon while open first closes the panel (focus loss), so ignore
                // the click that follows right after.
                if a.visible {
                    a.hide();
                } else if (now() - a.hidden_at) * 3 > a.freq {
                    a.show();
                }
            }
            WM_RBUTTONUP => a.menu(),
            _ => {}
        },
        _ if m == a.taskbar_msg && m != 0 => a.tray(0), // Explorer restarted: re-add the icon
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}

unsafe fn run() -> u32 {
    let other = FindWindowW(CLASS, null());
    if !other.is_null() {
        // Already running: just open that one.
        AllowSetForegroundWindow(u32::MAX);
        PostMessageW(other, WM_SHOWME, 0, 0);
        return 0;
    }
    let mutex = CreateMutexW(null_mut(), 0, CLASS);
    if mutex.is_null() || GetLastError() == 183 {
        return 1;
    }
    DISPATCH.store(1, Ordering::Relaxed);
    let a = app();
    let module = GetModuleHandleW(null());
    QueryPerformanceFrequency(&mut a.freq);
    a.rng = (now() as u32) | 1;
    let px = GetSystemMetrics(49);
    a.icon = LoadImageW(module, 1 as *const u16, 1, px, px, 0);
    let wc = WndClass {
        size: size_of::<WndClass>() as u32,
        style: 0,
        proc_: wndproc,
        cls_extra: 0,
        wnd_extra: 0,
        inst: module,
        icon: a.icon,
        cursor: LoadCursorW(null_mut(), 32512 as *const u16),
        bg: null_mut(),
        menu: null(),
        name: CLASS,
        icon_sm: a.icon,
    };
    RegisterClassExW(&wc);
    // WS_EX_TOOLWINDOW | WS_EX_TOPMOST, WS_POPUP
    a.hwnd = CreateWindowExW(
        0x80 | 0x8,
        CLASS,
        w!("TinyCharge"),
        0x8000_0000,
        0,
        0,
        0,
        0,
        null_mut(),
        null_mut(),
        module,
        null_mut(),
    );
    if a.hwnd.is_null() {
        return 1;
    }
    a.hidden_at = now();
    a.on = hardware::load();
    a.low = u8::MAX;
    a.taskbar_msg = RegisterWindowMessageW(w!("TaskbarCreated"));
    // Explorer runs without administrator rights; let its message through.
    ChangeWindowMessageFilterEx(a.hwnd, a.taskbar_msg, 1, null_mut());
    a.read_power();
    a.tray(0); // NIM_ADD

    let cmd = GetCommandLineW();
    let cmd = core::slice::from_raw_parts(cmd, zlen(cmd));
    let tray = cmd.ends_with(&[b'/' as u16, b't' as u16, b'r' as u16, b'a' as u16, b'y' as u16]);
    PostMessageW(a.hwnd, if tray { WM_REFRESH } else { WM_SHOWME }, 0, 0);
    DISPATCH.store(0, Ordering::Relaxed);
    let mut msg: Msg = zeroed();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        DispatchMessageW(&msg);
    }
    app().tray(2); // NIM_DELETE
    0
}

#[no_mangle]
pub extern "C" fn start() -> ! {
    unsafe { ExitProcess(run()) }
}

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { ExitProcess(1) }
}
