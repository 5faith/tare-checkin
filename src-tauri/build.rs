use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;

/// 编译期会把图标和前端产物内嵌进二进制，但 cargo 不追踪这些文件。
/// 汇总内容指纹并写入编译环境，任何变化都会改变 build script 输出，从而强制重新编译。
fn hash_dir(dir: &Path, hasher: &mut DefaultHasher) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            hash_dir(&path, hasher);
        } else if let Ok(bytes) = std::fs::read(&path) {
            path.to_string_lossy().hash(hasher);
            bytes.hash(hasher);
        }
    }
}

fn main() {
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=../dist");

    let mut hasher = DefaultHasher::new();
    hash_dir(Path::new("icons"), &mut hasher);
    hash_dir(Path::new("../dist"), &mut hasher);
    println!("cargo:rustc-env=TARE_BUILD_FINGERPRINT={:016x}", hasher.finish());

    tauri_build::build()
}
