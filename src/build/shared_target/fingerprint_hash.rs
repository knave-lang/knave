use std::fs;
use std::path::Path;

pub struct FingerprintHash;

impl FingerprintHash {
    const HEXADECIMAL: u32 = 16;

    pub fn in_file(file: &Path) -> Option<u64> {
        let little_endian = fs::read_to_string(file).ok()?;
        u64::from_str_radix(&little_endian, Self::HEXADECIMAL)
            .ok()
            .map(u64::swap_bytes)
    }
}
