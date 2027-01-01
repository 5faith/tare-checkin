use simplelog::{ConfigBuilder, LevelFilter, WriteLogger};

pub fn init() {
    let _ = crate::paths::ensure_dirs();
    let path = crate::paths::log_dir().join("app.log");
    let Ok(file) = std::fs::OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let config = ConfigBuilder::new()
        .set_time_format_rfc3339()
        .build();
    let _ = WriteLogger::init(LevelFilter::Info, config, file);
    log::info!("应用启动，数据目录：{:?}", crate::paths::data_dir());
    log_network_env();
    spawn_dns_probe();
}

/// 展开 reqwest 错误的完整原因链。
/// reqwest 的 Display 只给出 “error sending request for url (...)” 一句，
/// DNS、连接被拒、TLS、超时的真实原因在 source 链里，逐层拼接才能定位问题。
pub fn reqwest_error(e: &reqwest::Error) -> String {
    use std::error::Error as _;
    let mut parts = vec![e.to_string()];
    let mut next = e.source();
    while let Some(inner) = next {
        let text = inner.to_string();
        if parts.last().map(|p| p != &text).unwrap_or(true) {
            parts.push(text);
        }
        next = inner.source();
    }
    format!(
        "{} [timeout={} connect={} request={}]",
        parts.join(" <- "),
        e.is_timeout(),
        e.is_connect(),
        e.is_request()
    )
}

/// 记录影响出网的进程级配置。
/// reqwest 只读取这些代理环境变量，不读取 Windows 系统代理设置，
/// 因此仅开启系统代理时这里为空，请求仍会直连。
pub fn log_network_env() {
    const KEYS: [&str; 8] = [
        "HTTP_PROXY",
        "http_proxy",
        "HTTPS_PROXY",
        "https_proxy",
        "ALL_PROXY",
        "all_proxy",
        "NO_PROXY",
        "no_proxy",
    ];
    let found: Vec<String> = KEYS
        .iter()
        .filter_map(|key| std::env::var(key).ok().map(|value| format!("{key}={value}")))
        .collect();
    if found.is_empty() {
        log::info!("网络环境: 未设置代理环境变量，请求将直连（系统代理设置对其不生效）");
    } else {
        log::info!("网络环境: {}", found.join(" "));
    }
}

/// 启动时解析一次关键域名并记录实际地址。
/// 代理软件 fake-ip 模式下会返回 198.18.x.x 这类保留地址，是排查连通性问题的关键线索。
pub fn spawn_dns_probe() {
    use std::net::ToSocketAddrs;
    std::thread::spawn(|| {
        for host in ["api.trae.cn", "www.trae.cn", "copilot.tencent.com"] {
            match (host, 443u16).to_socket_addrs() {
                Ok(addrs) => {
                    let list: Vec<String> = addrs.take(6).map(|addr| addr.ip().to_string()).collect();
                    log::info!("DNS 解析 {host}: {} 个地址 {list:?}", list.len());
                }
                Err(e) => log::warn!("DNS 解析失败 {host}: {e}"),
            }
        }
    });
}
