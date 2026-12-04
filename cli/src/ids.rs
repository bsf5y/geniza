//! UUIDv7 identifiers (RFC 9562): 48-bit Unix milliseconds, version 7, variant 10, random bits; kept strictly
//! increasing within this process so that items made in the same millisecond still sort in creation order.

use std::io::Read;
use std::sync::Mutex;

static LAST: Mutex<u128> = Mutex::new(0);

fn random_bytes() -> [u8; 10] {
    let mut b = [0u8; 10];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        if f.read_exact(&mut b).is_ok() {
            return b;
        }
    }
    // fall back to the clock and the address of a local, hashed (never expected on Unix)
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let x = (t ^ (&b as *const _ as u128)).to_le_bytes();
    b.copy_from_slice(&x[..10]);
    b
}

pub fn new_id() -> String {
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis();
    let rand = random_bytes().iter().fold(0u128, |acc, &x| acc << 8 | x as u128); // 80 bits
    let mut n: u128 = (ms & ((1 << 48) - 1)) << 80
        | 7 << 76
        | ((rand >> 62) & 0xFFF) << 64
        | 0b10 << 62
        | (rand & ((1 << 62) - 1));
    let mut last = LAST.lock().unwrap();
    if n <= *last {
        n = *last + 1; // same millisecond (or a clock step back): count up from the last ID
    }
    *last = n;
    let h = format!("{n:032x}");
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid7_is_well_formed_and_strictly_increasing() {
        // O3: the generator is well-formed and strictly increasing within a process.
        let re = regex::Regex::new(r"^[0-9a-f]{8}-[0-9a-f]{4}-7[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$").unwrap();
        let ids: Vec<String> = (0..2000).map(|_| new_id()).collect();
        for x in &ids {
            assert!(re.is_match(x), "{x}");
        }
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted, ids);
        let ms = u64::from_str_radix(&ids[0].replace('-', "")[..12], 16).unwrap() as i64;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64;
        assert!((ms - now).abs() < 60_000);
    }
}
