# tauri-plugin-adjust

Tauri v2 Android Adjust SDK 桥接插件。**仅实现 Android**，其它平台为空实现（编译不报错、调用返回错误）。

包装 Adjust Android SDK 5.0.0（mavenCentral `com.adjust.sdk:adjust-android:5.0.0`，可按需升级版本号）。

## 其他项目接入（3 步）

**1. 引入插件**：把本目录整个复制到你的项目（建议放在与 `src-tauri` 同级），或先推到私有 git 仓库后按 git 依赖引入：

```toml
# src-tauri/Cargo.toml
[dependencies]
tauri-plugin-adjust = { path = "../tauri-plugin-adjust" }
# 或 git 依赖：
# tauri-plugin-adjust = { git = "https://your-git/tauri-plugin-adjust.git" }
```

**2. 注册插件**：

```rust
// src-tauri/src/lib.rs
tauri::Builder::default()
    .plugin(tauri_plugin_adjust::init())
    ...
```

**3. 调用**（Rust 侧任意线程/命令中；`gps_adid` 内部阻塞，别放 UI 线程）：

```rust
use tauri_plugin_adjust::AdjustExt;

// 初始化（appToken 来自 Adjust 后台；environment 用 "sandbox" 或 "production"）
app.adjust().init("your-app-token", "production")?;

// 设备标识
let adid: Option<String> = app.adjust().adid()?;      // Adjust 设备 ID（需归因完成）
let gps: String = app.adjust().gps_adid()?;           // Google 广告 ID（走 Play Services）
let aid: String = app.adjust().android_id()?;         // Settings.Secure.ANDROID_ID

// 事件上报
app.adjust().track_event("eventToken")?;
```

首次 `tauri android dev/build` 时，tauri CLI 会自动把 `android/` 目录同步进 `gen/android` 工程并编译 Kotlin，
无需手工配置 gradle。权限只需 `INTERNET`（tauri 模板已带）。

## API 一览

| 方法 | 返回 | 说明 |
|---|---|---|
| `init(app_token, environment)` | `Result<()>` | 初始化 SDK，重复调用安全（Kotlin 侧只初始化一次） |
| `android_id()` | `Result<String>` | ANDROID_ID，即时返回 |
| `gps_adid()` | `Result<String>` | Google 广告 ID，阻塞走 Play Services（Kotlin 侧已在子线程） |
| `adid()` | `Result<Option<String>>` | Adjust 设备 ID，需 init 且归因完成 |
| `track_event(event_token)` | `Result<()>` | 上报 Adjust 事件 |
