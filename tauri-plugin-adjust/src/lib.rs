//! Android Adjust SDK 桥接插件（仅 Android 实现，其它平台为空实现）。
//! Rust 侧通过 run_mobile_plugin 调用 Kotlin 侧 AdjustPlugin 的 @Command 方法。

#[cfg(mobile)]
use serde::de::DeserializeOwned;
use tauri::{
    plugin::{Builder, TauriPlugin},
    Manager, Runtime,
};
#[cfg(mobile)]
use tauri::plugin::PluginHandle;

#[cfg(target_os = "android")]
const PLUGIN_IDENTIFIER: &str = "com.tauri.adjust";

#[cfg(mobile)]
#[derive(serde::Deserialize)]
struct IdValue {
    #[serde(rename = "value", default)]
    value: String,
}

/// 设备区域信息（Java 层 Locale/TimeZone/TelephonyManager 提供）
#[derive(Debug, Default, serde::Deserialize)]
pub struct DeviceInfo {
    #[serde(rename = "timezone", default)]
    pub timezone: String,
    #[serde(rename = "language", default)]
    pub language: String,
    #[serde(rename = "region", default)]
    pub region: String,
    #[serde(rename = "simCountryIso", default)]
    pub sim_country_iso: String,
    #[serde(rename = "country", default)]
    pub country: String,
}

pub struct Adjust<R: Runtime> {
    #[cfg(not(mobile))]
    _marker: std::marker::PhantomData<fn() -> R>,
    #[cfg(mobile)]
    mobile_plugin_handle: PluginHandle<R>,
}

impl<R: Runtime> Adjust<R> {
    #[cfg(mobile)]
    fn run<T: DeserializeOwned>(
        &self,
        method: &str,
        payload: impl serde::Serialize,
    ) -> Result<T, String> {
        self.mobile_plugin_handle
            .run_mobile_plugin(method, payload)
            .map_err(|e| e.to_string())
    }

    /// 初始化 Adjust SDK（appToken + sandbox/production）；Kotlin 侧保证只初始化一次
    #[cfg(mobile)]
    pub fn init(&self, app_token: &str, environment: &str) -> Result<(), String> {
        self.run::<serde_json::Value>(
            "init",
            serde_json::json!({ "appToken": app_token, "environment": environment }),
        )
        .map(|_| ())
    }
    #[cfg(not(mobile))]
    pub fn init(&self, _app_token: &str, _environment: &str) -> Result<(), String> {
        Ok(())
    }

    /// Android ID（Settings.Secure.ANDROID_ID）
    #[cfg(mobile)]
    pub fn android_id(&self) -> Result<String, String> {
        self.run::<IdValue>("androidId", ()).map(|v| v.value)
    }
    #[cfg(not(mobile))]
    pub fn android_id(&self) -> Result<String, String> {
        Err("only supported on Android".into())
    }

    /// Google 广告 ID（gps_adid，走 Play Services，Kotlin 侧在子线程获取）
    #[cfg(mobile)]
    pub fn gps_adid(&self) -> Result<String, String> {
        self.run::<IdValue>("gpsAdid", ()).map(|v| v.value)
    }
    #[cfg(not(mobile))]
    pub fn gps_adid(&self) -> Result<String, String> {
        Err("only supported on Android".into())
    }

    /// 安装来源 referrer（Google Play Install Referrer API；非 Play 渠道返回空串）
    #[cfg(mobile)]
    pub fn install_referrer(&self) -> Result<String, String> {
        self.run::<IdValue>("installReferrer", ()).map(|v| v.value)
    }
    #[cfg(not(mobile))]
    pub fn install_referrer(&self) -> Result<String, String> {
        Err("only supported on Android".into())
    }

    /// 时区/语言/地区 + SIM/网络国家码（系统缓存值，同步返回，无阻塞风险）
    #[cfg(mobile)]
    pub fn device_info(&self) -> Result<DeviceInfo, String> {
        self.run::<DeviceInfo>("deviceInfo", ())
    }
    #[cfg(not(mobile))]
    pub fn device_info(&self) -> Result<DeviceInfo, String> {
        Err("only supported on Android".into())
    }

    /// Adjust 设备 ID（需已 init 且归因回调完成；未就绪时返回 None）
    #[cfg(mobile)]
    pub fn adid(&self) -> Result<Option<String>, String> {
        self.run::<IdValue>("adid", ())
            .map(|v| (!v.value.is_empty()).then_some(v.value))
    }
    #[cfg(not(mobile))]
    pub fn adid(&self) -> Result<Option<String>, String> {
        Err("only supported on Android".into())
    }

    /// 上报 Adjust 事件（事件 token）
    #[cfg(mobile)]
    pub fn track_event(&self, event_token: &str) -> Result<(), String> {
        self.run::<serde_json::Value>(
            "trackEvent",
            serde_json::json!({ "eventToken": event_token }),
        )
        .map(|_| ())
    }
    #[cfg(not(mobile))]
    pub fn track_event(&self, _event_token: &str) -> Result<(), String> {
        Err("only supported on Android".into())
    }

    /// 拉起指定全类名的 Activity（AAR/应用内的均可，extras 为字符串键值对）。
    /// 运行时按类名解析，编译期无需依赖目标类。
    #[cfg(mobile)]
    pub fn open_activity(
        &self,
        class_name: &str,
        extras: Option<&std::collections::HashMap<String, String>>,
    ) -> Result<(), String> {
        self.run::<serde_json::Value>(
            "openActivity",
            serde_json::json!({ "className": class_name, "extras": extras }),
        )
        .map(|_| ())
    }
    #[cfg(not(mobile))]
    pub fn open_activity(
        &self,
        _class_name: &str,
        _extras: Option<&std::collections::HashMap<String, String>>,
    ) -> Result<(), String> {
        Err("only supported on Android".into())
    }

    /// 设置 WebView UA：{原UA}/{Build.BRAND}/{suffix} UUID/{adid}（拼接在 Kotlin 侧完成）
    #[cfg(mobile)]
    pub fn set_webview_ua(&self, suffix: &str, adid: &str) -> Result<(), String> {
        self.run::<serde_json::Value>(
            "setWebViewUA",
            serde_json::json!({ "suffix": suffix, "adid": adid }),
        )
        .map(|_| ())
    }
    #[cfg(not(mobile))]
    pub fn set_webview_ua(&self, _suffix: &str, _adid: &str) -> Result<(), String> {
        Ok(())
    }
}

pub trait AdjustExt<R: Runtime> {
    fn adjust(&self) -> &Adjust<R>;
}

impl<R: Runtime, T: Manager<R>> AdjustExt<R> for T {
    fn adjust(&self) -> &Adjust<R> {
        self.state::<Adjust<R>>().inner()
    }
}

/// 注册插件：Android 侧加载 Kotlin AdjustPlugin 类
pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("adjust")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            let handle = api.register_android_plugin(PLUGIN_IDENTIFIER, "AdjustPlugin")?;
            #[cfg(not(target_os = "android"))]
            let _ = api;
            app.manage(Adjust {
                #[cfg(not(mobile))]
                _marker: std::marker::PhantomData::<fn() -> R>,
                #[cfg(mobile)]
                mobile_plugin_handle: handle,
            });
            Ok(())
        })
        .build()
}
