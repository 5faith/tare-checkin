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
}
