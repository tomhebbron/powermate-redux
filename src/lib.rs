//! PowerMate USB decoding, gesture recognition and lighting.
//! The C ABI uses only fixed-width integers and by-value structs. No borrowed
//! buffers, heap ownership or OS handles cross the language boundary.

const HOLD_MS: u64 = 600;
const NONE: i32 = -1;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub start_ms: u64,
    pub pressed: i32,
    pub turned: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Event {
    pub state: State,
    pub delta: i32,
    pub flags: i32,
    pub kind: i32,
    pub action: i32,
}

#[no_mangle]
pub extern "C" fn pm_abi() -> u32 {
    1
}

/// Windows mouse flags can describe more than one transition in a packet.
/// A rotation while held consumes the eventual click/hold action.
#[no_mangle]
pub extern "C" fn pm_input(
    mut state: State,
    flags: i32,
    raw: i32,
    reverse: i32,
    now_ms: u64,
) -> Event {
    let delta = if reverse != 0 {
        raw.saturating_neg()
    } else {
        raw
    };
    let mut kind = 0;
    let mut action = NONE;
    if flags & 0x155 != 0 && state.pressed == 0 {
        state = State {
            start_ms: now_ms,
            pressed: 1,
            turned: 0,
        };
        kind = 1;
    }
    if delta != 0 {
        let held = state.pressed != 0;
        if held {
            state.turned = 1;
        }
        kind = if held { 3 } else { 2 };
        action = if held { 4 } else { 0 } + i32::from(delta < 0);
    }
    if flags & 0x2aa != 0 {
        kind = 4;
        if state.pressed != 0 && state.turned == 0 {
            let long = now_ms.saturating_sub(state.start_ms) >= HOLD_MS;
            kind = if long { 6 } else { 5 };
            action = if long { 3 } else { 2 };
        }
        state = State::default();
    }
    Event {
        state,
        delta,
        flags,
        kind,
        action,
    }
}

/// The Windows reader validates packet length before passing the first two bytes.
#[no_mangle]
pub extern "C" fn pm_usb(
    state: State,
    button: u8,
    rotation: u8,
    reverse: i32,
    now_ms: u64,
) -> Event {
    let flags = match (state.pressed != 0, button & 1 != 0) {
        (false, true) => 1,
        (true, false) => 2,
        _ => 0,
    };
    pm_input(state, flags, i32::from(rotation as i8), reverse, now_ms)
}

#[no_mangle]
pub extern "C" fn pm_rate(speed: i32) -> i32 {
    match speed {
        -255..=-1 => -speed << 8,
        0 => 1,
        1..=255 => (speed << 8) | 2,
        _ => -1,
    }
}

/// Eight setup bytes in wire order, or zero for an invalid request.
#[no_mangle]
pub extern "C" fn pm_setup(feature: i32, index: i32, table: i32) -> u64 {
    let max = match feature {
        1 => 255,
        2 | 3 => 1,
        4 => 65535,
        _ => return 0,
    };
    if !(0..=max).contains(&index) || !(0..=2).contains(&table) || (feature != 4 && table != 0) {
        return 0;
    }
    u64::from_le_bytes([
        0x41,
        1,
        feature as u8,
        table as u8,
        index as u8,
        (index >> 8) as u8,
        0,
        0,
    ])
}

#[no_mangle]
pub extern "C" fn pm_brightness(percent: i32) -> i32 {
    (percent.clamp(0, 100) * 255 + 50) / 100
}

#[no_mangle]
pub extern "C" fn pm_pattern(id: i32, ms: u64) -> i32 {
    match id {
        0 => {
            (127.5 * (1.0 - (std::f64::consts::TAU * ((ms % 4000) as f64) / 4000.0).cos())).round()
                as i32
        }
        1 => match ms % 2300 {
            0..=179 => 255,
            430..=609 => 160,
            _ => 8,
        },
        2 => [0, 32, 64, 128, 192, 255][((ms / 800) % 6) as usize],
        3 => {
            if ms % 2000 < 1000 {
                255
            } else {
                0
            }
        }
        _ => -1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_rotation_and_reversal() {
        for b in 0..=255 {
            let delta = i32::from(b as i8);
            assert_eq!(pm_usb(State::default(), 0, b, 0, 0).delta, delta);
            assert_eq!(pm_usb(State::default(), 0, b, 1, 0).delta, -delta);
        }
    }
    #[test]
    fn hold_boundary_and_repeat() {
        let s = pm_usb(State::default(), 1, 0, 0, 10).state;
        let s = pm_usb(s, 1, 0, 0, 400).state;
        assert_eq!(pm_usb(s, 0, 0, 0, 609).action, 2);
        assert_eq!(pm_usb(s, 0, 0, 0, 610).action, 3);
        assert_eq!(pm_input(State::default(), 2, 0, 0, 750).action, NONE);
    }
    #[test]
    fn held_turn_consumes_release() {
        let e = pm_usb(State::default(), 1, 255, 0, 100);
        assert_eq!(e.action, 5);
        assert_eq!(pm_usb(e.state, 0, 0, 0, 900).action, NONE);
        assert_eq!(pm_input(e.state, 2, 1, 0, 900).action, 4);
    }
    #[test]
    fn lighting_wire_format() {
        assert_eq!(
            pm_setup(1, 128, 0).to_le_bytes(),
            [65, 1, 1, 0, 128, 0, 0, 0]
        );
        assert_eq!(
            pm_setup(4, pm_rate(4), 2).to_le_bytes(),
            [65, 1, 4, 2, 2, 4, 0, 0]
        );
        assert_eq!(
            pm_setup(1, 255, 0).to_le_bytes(),
            [65, 1, 1, 0, 255, 0, 0, 0]
        );
        assert_eq!(pm_setup(1, 256, 0), 0);
        assert_eq!(pm_setup(2, 2, 0), 0);
        assert_eq!(pm_setup(1, 255, 1), 0);
        assert_eq!(pm_rate(i32::MIN), -1);
    }
    #[test]
    fn light_ranges() {
        for id in 0..4 {
            for t in 0..5000 {
                assert!((0..=255).contains(&pm_pattern(id, t)));
            }
        }
        assert_eq!(pm_brightness(50), 128);
    }
}
