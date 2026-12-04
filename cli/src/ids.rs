//! UUIDv7 identifiers (RFC 9562), from the `uuid` crate: its shared v7 context keeps them strictly increasing
//! within this process, so items made in the same millisecond still sort in creation order.

pub(crate) fn new_id() -> String {
    uuid::Uuid::now_v7().to_string()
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
