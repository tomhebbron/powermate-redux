// METHOD_BUFFERED, private device type and functions, read/write access.
pub const INFO: u32 = 0x8337_6000;
pub const INPUT: u32 = 0x8337_6004;
pub const LED: u32 = 0x8337_a008;
pub const MAX_CONFIG: usize = 512;
pub const HEADER: usize = 18;
pub const GUID: u128 = 0x8c01b3b6_567c_4c0e_9678_9ae98e554591;

pub fn valid_setup(bytes: [u8; 8]) -> bool {
    match bytes {
        [0x41, 1, 1, 0, _, 0, 0, 0] | [0x41, 1, 2 | 3, 0, 0..=1, 0, 0, 0] => true,
        [0x41, 1, 4, 0..=2, 1, 0, 0, 0] | [0x41, 1, 4, 0..=2, 0 | 2, 1..=255, 0, 0] => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn allow_only_known_commands() {
        for n in 0..=255 {
            assert!(valid_setup([65, 1, 1, 0, n, 0, 0, 0]));
        }
        for i in [0, 1, 2, 3, 5, 6, 7] {
            let mut bad = [65, 1, 1, 0, 255, 0, 0, 0];
            bad[i] = 255;
            assert!(!valid_setup(bad));
        }
        assert!(!valid_setup([65, 1, 3, 0, 2, 0, 0, 0]));
        assert!(!valid_setup([65, 1, 4, 3, 1, 0, 0, 0]));
        assert!(valid_setup([65, 1, 4, 2, 2, 255, 0, 0]));
    }
}
