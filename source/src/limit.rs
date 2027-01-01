// The whole charging rule: tell the firmware "stop at 80%" and check it stuck.
// The battery controller does the stopping and holding on its own.
pub const LIMIT: u32 = 80;
pub const POLICY: u32 = 0x64; // 0 = normal charging, 4 = stop at a custom level
pub const STOP: u32 = 0x65; // the level, in percent

/// Step that failed (1 laptop, 2 open, 3 read, 4 write, 5 not kept) and a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fail(pub u8, pub u32);

pub trait Firmware {
    fn get(&self, id: u32) -> Result<u32, u32>;
    /// One byte exactly. Windows stores a longer value byte by byte into the
    /// same register, so four bytes of 80 would end up as 0.
    fn set(&self, id: u32, v: u8) -> Result<(), u32>;
    fn wait(&self) {}
}
pub fn apply(f: &impl Firmware, on: bool) -> Result<(), Fail> {
    let (policy, stop) = if on { (4, LIMIT) } else { (0, 100) };
    let read = || -> Result<(u32, u32), Fail> {
        let r = |id| f.get(id).map(|v| v & 0xff).map_err(|e| Fail(3, e));
        Ok((r(POLICY)?, r(STOP)?))
    };
    let now = read()?;
    if now == (policy, stop) {
        return Ok(());
    }
    // Never write if the current values don't look like charge settings.
    if now.0 > 15 || now.1 > 100 {
        return Err(Fail(3, now.0 << 8 | now.1));
    }
    // The level must be confirmed before the policy that enforces it goes on.
    for (id, v) in [(STOP, stop), (POLICY, policy)] {
        f.set(id, v as u8).map_err(|e| Fail(4, e))?;
        let mut tries = 0;
        loop {
            let back = read()?;
            if (if id == STOP { back.1 } else { back.0 }) == v {
                break;
            }
            tries += 1;
            if tries == 6 {
                return Err(Fail(5, back.0 << 8 | back.1));
            }
            f.wait();
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::cell::{Cell, RefCell};
    struct Mock {
        v: Cell<(u32, u32)>,
        log: RefCell<Vec<(u32, u32)>>,
        read_err: u32,
        write_err: u32,
        ignore: bool,
        slow: Cell<u32>,
    }
    fn mock(p: u32, s: u32) -> Mock {
        Mock { v: Cell::new((p, s)), log: RefCell::new(vec![]), read_err: 0, write_err: 0, ignore: false, slow: Cell::new(0) }
    }
    impl Firmware for Mock {
        fn get(&self, id: u32) -> Result<u32, u32> {
            if self.read_err != 0 { return Err(self.read_err) }
            if self.slow.get() > 0 && !self.log.borrow().is_empty() { return Ok(0) }
            Ok(match id { POLICY => self.v.get().0, STOP => self.v.get().1, _ => panic!("unknown id") })
        }
        fn set(&self, id: u32, v: u8) -> Result<(), u32> {
            let v = v as u32;
            if self.write_err != 0 { return Err(self.write_err) }
            self.log.borrow_mut().push((id, v));
            if !self.ignore {
                let (p, s) = self.v.get();
                self.v.set(match id { POLICY => (v, s), STOP => (p, v), _ => panic!("unknown id") });
            }
            Ok(())
        }
        fn wait(&self) { self.slow.set(self.slow.get().saturating_sub(1)) }
    }
    #[test]
    fn turns_on_level_first_then_policy() {
        for start in [(0, 100), (0, 0), (4, 60), (0, 97), (1, 80)] {
            let m = mock(start.0, start.1);
            assert_eq!(apply(&m, true), Ok(()));
            assert_eq!(m.v.get(), (4, 80));
            assert_eq!(*m.log.borrow(), [(STOP, 80), (POLICY, 4)]);
        }
    }
    #[test]
    fn turns_off_to_normal_charging() {
        let m = mock(4, 80);
        assert_eq!(apply(&m, false), Ok(()));
        assert_eq!(m.v.get(), (0, 100));
    }
    #[test]
    fn already_set_writes_nothing() {
        let m = mock(4, 80);
        assert_eq!(apply(&m, true), Ok(()));
        assert!(m.log.borrow().is_empty());
    }
    #[test]
    fn strange_values_are_never_overwritten() {
        for (p, s) in [(255, 255), (4, 101), (16, 80)] {
            let m = mock(p, s);
            assert_eq!(apply(&m, true), Err(Fail(3, p << 8 | s)));
            assert!(m.log.borrow().is_empty());
        }
    }
    #[test]
    fn failures_are_reported() {
        let mut m = mock(0, 100);
        m.read_err = 5;
        assert_eq!(apply(&m, true), Err(Fail(3, 5)));
        assert!(m.log.borrow().is_empty());
        let mut m = mock(0, 100);
        m.write_err = 5;
        assert_eq!(apply(&m, true), Err(Fail(4, 5)));
        let mut m = mock(0, 100);
        m.ignore = true;
        assert_eq!(apply(&m, true), Err(Fail(5, 100)));
        // The policy is never switched on over a level that didn't stick.
        assert_eq!(*m.log.borrow(), [(STOP, 80)]);
    }
    #[test]
    fn slow_firmware_is_given_time() {
        let m = mock(0, 100);
        m.slow.set(3);
        assert_eq!(apply(&m, true), Ok(()));
    }
}
