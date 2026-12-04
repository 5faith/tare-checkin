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

/// 签到接口只接受 15 位设备号：16 位会返回 9074「当前参与用户太多」（实为风控拒绝）。
/// 由账号自身设备号与 uid 派生，保证同一账号每天固定、不与其他账号共用，且首位非 0。
/// 派生方式与社区实测一致：sha256("trae-cn-device\0{device}\0{uid}") 前 15 字节取模 9e14 再加 1e14。
pub fn for_checkin(device_id: &str, uid: &str) -> String {
    if device_id.len() == 15 && device_id.bytes().all(|b| b.is_ascii_digit()) {
        return device_id.to_string();
    }
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(format!("trae-cn-device\0{device_id}\0{uid}").as_bytes());
    let n = digest[..15].iter().fold(0u128, |acc, &b| (acc << 8) | b as u128);
    (100_000_000_000_000u128 + (n % 900_000_000_000_000u128)).to_string()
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

    #[test]
    fn derives_stable_15_digit_checkin_device() {
        let a = for_checkin("7844567820556069", "1492450918545897");
        assert_eq!(a.len(), 15);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
        assert!(!a.starts_with('0'));
        // 同一账号每次派生结果一致，不同账号互不相同
        assert_eq!(a, for_checkin("7844567820556069", "1492450918545897"));
        assert_ne!(a, for_checkin("7844567820556069", "3692593051349340"));
        // 已是 15 位时原样返回
        assert_eq!(for_checkin("123456789012345", "1"), "123456789012345");
    }
}
