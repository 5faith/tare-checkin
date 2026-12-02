use rand::Rng;
use std::collections::HashSet;

pub fn generate() -> String {
    let mut rng = rand::thread_rng();
    rng.gen_range(1_000_000_000_000_000u64..10_000_000_000_000_000u64)
        .to_string()
}

pub fn generate_unique(existing: &HashSet<String>) -> String {
    loop {
        let id = generate();
        if !existing.contains(&id) {
            return id;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn generates_16_digit_unique_ids() {
        let mut seen = HashSet::new();
        for _ in 0..1000 {
            let id = generate();
            assert_eq!(id.len(), 16);
            assert!(id.chars().all(|c| c.is_ascii_digit()));
            assert!(seen.insert(id));
        }
    }
}
