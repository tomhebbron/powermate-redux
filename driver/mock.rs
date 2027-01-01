//! Test substitutes for the WDF adapter. No USB access or kernel calls.
use super::*;
pub(super) fn pm_context(d: Handle) -> *mut Context {
    d.cast()
}
pub(super) fn pm_connect(_: *mut Context, _: Handle) -> Status {
    0
}
pub(super) fn pm_select(_: *mut Context) -> Status {
    0
}
pub(super) unsafe fn pm_buffer(r: Handle, _: u8, _: usize, p: *mut Handle) -> Status {
    *p = r;
    0
}
pub(super) unsafe fn pm_read(_: *mut Context, p: Handle, n: *mut u32) -> Status {
    if *p.cast::<u8>() == 0 {
        return TIMEOUT;
    }
    *p.cast::<[u8; 3]>() = [0, 255, 0];
    *n = 3;
    0
}
pub(super) unsafe fn pm_light(c: *mut Context, s: *const u8) -> Status {
    core::ptr::copy_nonoverlapping(s, (*c).config.as_mut_ptr(), 8);
    0
}
fn device() -> Context {
    let mut ctx: Context = unsafe { core::mem::zeroed() };
    ctx.descriptor[8..12].copy_from_slice(&[125, 7, 16, 4]);
    ctx.descriptor[17] = 1;
    ctx.length = 9;
    ctx.config[4] = 1;
    ctx.packet = 3;
    ctx
}
#[test]
fn reject_wrong_hardware() {
    let mut c = device();
    let prepare = |ctx: &mut Context| unsafe {
        let p = core::ptr::from_mut(ctx).cast();
        PmPrepare(p, p, p)
    };
    assert_eq!(prepare(&mut c), 0);
    c.packet = 65;
    assert_eq!(prepare(&mut c), UNSUPPORTED);
    c.packet = 3;
    c.descriptor[8] = 0;
    assert_eq!(prepare(&mut c), UNSUPPORTED);
}
#[test]
fn report_and_descriptor_lengths() {
    let mut c = device();
    let mut b = [0u8; 530];
    let p = b.as_mut_ptr().cast();
    unsafe {
        assert_eq!(transfer(&mut c, p, INPUT, 2, 0), (INVALID, 0));
        assert_eq!(transfer(&mut c, p, INPUT, 64, 0), (0, 0));
        assert_eq!(transfer(&mut c, p, INFO, 26, 0), (INVALID, 0));
        assert_eq!(transfer(&mut c, p, INFO, 530, 0), (0, 27));
        assert_eq!(b[8..12], [125, 7, 16, 4]);
        b[0] = 1;
        assert_eq!(transfer(&mut c, p, INPUT, 64, 0), (0, 3));
        assert_eq!(b[..3], [0, 255, 0]);
    }
}
#[test]
fn preserve_index_and_reject_unrecognised_requests() {
    let mut c = device();
    let mut b = [65u8, 1, 1, 0, 255, 0, 0, 0];
    unsafe {
        let p = b.as_mut_ptr().cast();
        assert_eq!(transfer(&mut c, p, LED, 0, 7), (INVALID, 0));
        assert_eq!(transfer(&mut c, p, LED + 4, 0, 8), (INVALID, 0));
        assert_eq!(transfer(&mut c, p, LED, 0, 8), (0, 0));
        assert_eq!(c.config[..8], b);
        b[0] = 0x40;
        let p = b.as_mut_ptr().cast();
        assert_eq!(transfer(&mut c, p, LED, 0, 8), (INVALID, 0));
        assert_eq!(c.config[0], 65);
    }
}
