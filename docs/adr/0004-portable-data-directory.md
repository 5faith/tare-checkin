# 便携运行，数据保存在可执行文件目录

按用户选择，发布免安装的便携 exe；SQLite 数据库、日志与 WebView2 数据都放在可执行文件所在目录，而不是 `%APPDATA%`，整个目录可拷贝迁移。代价是程序必须放在可写目录（例如不能放 `Program Files`）；Tauri 的 `appDirectoriesOverride` 不覆盖窗口级 `dataDirectory`，登录 WebView 的数据目录需要单独按 exe 路径解析；移动目录后凭据仍可用，WebView 登录缓存会随目录一起迁移。
