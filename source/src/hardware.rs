// Talks to the battery firmware through Windows' own ACPI driver (wmiacpi.sys).
//
// Gigabyte's GB_WMIACPI_* classes only exist while Gigabyte software is
// installed, so this does not use them. It makes the same firmware calls by
// GUID, the way Windows' WMI provider does underneath those classes.
use super::*;

#[link(name = "advapi32")]
extern "system" {
    fn RegGetValueW(k: H, s: *const u16, n: *const u16, f: u32, t: H, d: H, c: *mut u32) -> u32;
    fn RegSetKeyValueW(k: H, s: *const u16, n: *const u16, t: u32, d: *const u32, c: u32) -> u32;
    fn RegOpenKeyExW(k: H, s: *const u16, o: u32, sam: u32, r: *mut H) -> i32;
    fn RegEnumKeyW(k: H, i: u32, n: *mut u16, c: u32) -> u32;
    fn RegCloseKey(k: H) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn GetProcAddress(m: H, n: *const u8) -> *const c_void;
    fn Sleep(ms: u32);
}
type Open = unsafe extern "system" fn(*const Guid, u32, *mut H) -> u32;
type Exec = unsafe extern "system" fn(H, *const u16, u32, u32, *const u8, *mut u32, *mut u32) -> u32;
type Close = unsafe extern "system" fn(H) -> u32;

const HKLM: H = 0x8000_0002u32 as i32 as isize as H;
const HKCU: H = 0x8000_0001u32 as i32 as isize as H;
const NODE: [u8; 8] = [0, 0xa0, 0xc9, 6, 0x29, 0x10, 0, 0];
const GET: Guid = Guid(0xabbc0f6f, 0x8ea1, 0x11d1, NODE);
const SET: Guid = Guid(0xabbc0f75, 0x8ea1, 0x11d1, NODE);
const NO_INSTANCE: u32 = 4201;

struct Device {
    exec: Exec,
    close: Close,
    get: H,
    set: H,
    name: [u16; 64],
}
impl Drop for Device {
    fn drop(&mut self) {
        unsafe {
            for h in [self.get, self.set] {
                if !h.is_null() {
                    (self.close)(h);
                }
            }
        }
    }
}
impl Device {
    unsafe fn open() -> Result<Self, Fail> {
        let mut model = [0u16; 128];
        let mut len = size_of::<[u16; 128]>() as u32;
        RegGetValueW(
            HKLM,
            w!("HARDWARE\\DESCRIPTION\\System\\BIOS"),
            w!("SystemProductName"),
            2,
            null_mut(),
            model.as_mut_ptr().cast(),
            &mut len,
        );
        // Accept only this laptop. The register meanings differ on others.
        if !model.windows(12).any(|s| s.iter().copied().eq(b"AERO X16 1VH".iter().map(|&c| c as u16))) {
            return Err(Fail(1, 0));
        }
        let dll = GetModuleHandleW(w!("advapi32.dll"));
        let f = |n: &'static [u8]| {
            let p = GetProcAddress(dll, n.as_ptr());
            if p.is_null() { Err(Fail(2, 127)) } else { Ok(p) }
        };
        let open: Open = transmute(f(b"WmiOpenBlock\0")?);
        let mut d = Device {
            exec: transmute(f(b"WmiExecuteMethodW\0")?),
            close: transmute(f(b"WmiCloseBlock\0")?),
            get: null_mut(),
            set: null_mut(),
            name: [0; 64],
        };
        for (id, h) in [(&GET, &mut d.get), (&SET, &mut d.set)] {
            let rc = open(id, 0x10, h); // WMIGUID_EXECUTE
            if rc != 0 {
                return Err(Fail(2, rc));
            }
        }
        cat(&mut d.name, b"ACPI\\PNP0C14\\DCK_0");
        Ok(d)
    }
    unsafe fn call(&self, h: H, id: u32, input: Option<u8>) -> Result<u32, u32> {
        let mut out = [0u32; 16];
        let mut len = size_of::<[u32; 16]>() as u32;
        let (p, n) = match &input {
            Some(v) => (v as *const u8, 1),
            None => (null(), 0),
        };
        let rc = (self.exec)(h, self.name.as_ptr(), id, n, p, &mut len, out.as_mut_ptr());
        if rc == 0 { Ok(out[0]) } else { Err(rc) }
    }
    /// The firmware device is called DCK here. If Windows named it something
    /// else, try each ACPI-WMI device. Only the right one answers to our GUID.
    unsafe fn locate(&mut self) {
        let mut k = null_mut();
        if self.call(self.get, STOP, None) != Err(NO_INSTANCE)
            || RegOpenKeyExW(HKLM, w!("SYSTEM\\CurrentControlSet\\Enum\\ACPI\\PNP0C14"), 0, 0x20019, &mut k) != 0
        {
            return;
        }
        let mut i = 0;
        loop {
            self.name = [0; 64];
            let n = cat(&mut self.name, b"ACPI\\PNP0C14\\");
            if RegEnumKeyW(k, i, self.name[n..].as_mut_ptr(), 40) != 0 {
                break;
            }
            cat(&mut self.name, b"_0");
            if self.call(self.get, STOP, None) != Err(NO_INSTANCE) {
                break;
            }
            i += 1;
        }
        RegCloseKey(k);
    }
}
impl Firmware for Device {
    fn get(&self, id: u32) -> Result<u32, u32> {
        unsafe { self.call(self.get, id, None) }
    }
    fn set(&self, id: u32, v: u8) -> Result<(), u32> {
        unsafe { self.call(self.set, id, Some(v)).map(|_| ()) }
    }
    fn wait(&self) {
        unsafe { Sleep(50) }
    }
}

pub fn set_limit(on: bool) -> Result<(), Fail> {
    unsafe {
        let mut d = Device::open()?;
        d.locate();
        apply(&d, on)
    }
}
/// Whether the user has the limit switched on.
pub fn load() -> bool {
    unsafe {
        let (mut v, mut n) = (0u32, 4u32);
        RegGetValueW(HKCU, w!("Software\\TinyCharge"), w!("Limit"), 16, null_mut(), (&mut v as *mut u32).cast(), &mut n) == 0
            && v == 1
    }
}
pub fn save(on: bool) {
    unsafe {
        RegSetKeyValueW(HKCU, w!("Software\\TinyCharge"), w!("Limit"), 4, &(on as u32), 4);
    }
}
