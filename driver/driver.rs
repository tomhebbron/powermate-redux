#![no_std]
#![allow(dead_code)]
mod protocol;
use core::ffi::c_void;
use protocol::*;
type Handle = *mut c_void;
type Status = i32;
const INVALID: Status = 0xc000000d_u32 as i32;
const UNSUPPORTED: Status = 0xc00000bb_u32 as i32;
const TIMEOUT: Status = 0xc00000b5_u32 as i32;

#[repr(C)]
struct Context {
    usb: Handle,
    pipe: Handle,
    descriptor: [u8; HEADER],
    config: [u8; MAX_CONFIG],
    length: u16,
    packet: u16,
}

#[cfg(test)]
mod mock;
#[cfg(test)]
use mock::*;
#[cfg(not(test))]
extern "system" {
    fn pm_driver(driver: Handle, path: Handle) -> Status;
    fn pm_create(init: Handle) -> Status;
    fn pm_context(device: Handle) -> *mut Context;
    fn pm_connect(ctx: *mut Context, device: Handle) -> Status;
    fn pm_select(ctx: *mut Context) -> Status;
    fn pm_queue_device(queue: Handle) -> Handle;
    fn pm_buffer(request: Handle, input: u8, len: usize, out: *mut Handle) -> Status;
    fn pm_read(ctx: *mut Context, out: Handle, n: *mut u32) -> Status;
    fn pm_light(ctx: *mut Context, setup: *const u8) -> Status;
    fn pm_complete(request: Handle, status: Status, n: usize);
    fn pm_fatal() -> !;
}

#[cfg(not(test))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    unsafe { pm_fatal() }
}

#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "system" fn DriverEntry(driver: Handle, path: Handle) -> Status {
    pm_driver(driver, path)
}

#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "system" fn PmAdd(_: Handle, init: Handle) -> Status {
    pm_create(init)
}

#[no_mangle]
pub unsafe extern "system" fn PmPrepare(device: Handle, _: Handle, _: Handle) -> Status {
    let ctx = pm_context(device);
    let status = pm_connect(ctx, device);
    if status < 0 {
        return status;
    }
    let d = (*ctx).descriptor;
    if d[8] != 0x7d
        || d[9] != 7
        || d[10] != 0x10
        || d[11] != 4
        || d[17] != 1
        || !(9..=512).contains(&(*ctx).length)
        || (*ctx).config[4] != 1
    {
        return UNSUPPORTED;
    }
    let status = pm_select(ctx);
    if status < 0 {
        return status;
    }
    if !(3..=64).contains(&(*ctx).packet) {
        return UNSUPPORTED;
    }
    0
}

// A sequential, power-managed queue owns the context during each transfer.
// The request remains live until the single completion at the end of PmIo.
unsafe fn transfer(
    ctx: *mut Context,
    request: Handle,
    code: u32,
    out: usize,
    input: usize,
) -> (Status, usize) {
    let size = (*ctx).packet as usize;
    let length = (*ctx).length as usize;
    if !(3..=64).contains(&size) || length > MAX_CONFIG {
        return (INVALID, 0);
    }
    let required = match (code, input, out) {
        (INFO, 0, n) if n >= HEADER + length => HEADER + length,
        (INPUT, 0, n) if n >= size => size,
        (LED, 8, 0) => 8,
        _ => return (INVALID, 0),
    };
    let mut data = core::ptr::null_mut();
    let status = pm_buffer(request, (code == LED) as u8, required, &mut data);
    if status < 0 {
        return (status, 0);
    }
    match code {
        INFO => {
            core::ptr::copy_nonoverlapping((*ctx).descriptor.as_ptr(), data.cast(), HEADER);
            core::ptr::copy_nonoverlapping(
                (*ctx).config.as_ptr(),
                data.cast::<u8>().add(HEADER),
                length,
            );
            (0, required)
        }
        INPUT => {
            let mut n = 0;
            let status = pm_read(ctx, data, &mut n);
            if status == TIMEOUT {
                return (0, 0);
            }
            if status < 0 {
                return (status, 0);
            }
            if !(3..=size).contains(&(n as usize)) {
                return (INVALID, 0);
            }
            (0, n as usize)
        }
        LED => {
            let setup = core::ptr::read_unaligned(data.cast::<[u8; 8]>());
            if !valid_setup(setup) {
                return (INVALID, 0);
            }
            (pm_light(ctx, setup.as_ptr()), 0)
        }
        _ => (INVALID, 0),
    }
}

#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "system" fn PmIo(
    queue: Handle,
    request: Handle,
    out: usize,
    input: usize,
    code: u32,
) {
    let (status, n) = transfer(
        pm_context(pm_queue_device(queue)),
        request,
        code,
        out,
        input,
    );
    pm_complete(request, status, n);
}
