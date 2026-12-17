mod remote;

use std::sync::Mutex;
use std::thread;
use tauri::{Manager, State, WebviewUrl, WebviewWindowBuilder};
#[cfg(mobile)]
use tauri::AppHandle;
#[cfg(mobile)]
use tauri_plugin_adjust::AdjustExt;
use tauri_plugin_opener::OpenerExt;
use obfstr::obfstr;

/// production 线上
#[cfg_attr(not(mobile), allow(dead_code))]
const ADJUST_ENVIRONMENT: &str = "production";

/// 请求完成后初始化 Adjust；归因结果通常在页面加载后几秒才回来，
/// 取到 adid 后立即推入当前页面，不等下一次导航。
#[cfg(mobile)]
pub(crate) fn init_adjust_async(app: &AppHandle, sdk_key: &str) {
    let handle = app.clone();
    let key = sdk_key.to_string();
    std::thread::spawn(move || {
        let adjust = handle.adjust();
        if adjust.init(&key, ADJUST_ENVIRONMENT).is_ok() {
            if let Ok(Some(v)) = adjust.adid() {
                let ids = handle.state::<DeviceIds>();
                *ids.adid.lock().unwrap_or_else(|e| e.into_inner()) = Some(v.clone());
                if let Ok(literal) = serde_json::to_string(&v) {
                    push_globals(&handle, &format!("window.adid={literal};"));
                }
            }
        }
    });
}

#[cfg(mobile)]
fn push_globals(app: &AppHandle, js: &str) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.eval(js);
    }
}

#[derive(Default)]
pub struct DeviceIds {
    pub android_id: Mutex<Option<String>>,
    pub gps_adid: Mutex<Option<String>>,
    pub adid: Mutex<Option<String>>,
}

fn read_id(m: &Mutex<Option<String>>) -> String {
    m.lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

fn init_script() -> String {
    obfstr!(r#"(function(){
  window.__tauriRunCfg = function(js){
    if(window.__cfgDone) return;
    window.__cfgDone = 1;
    try{ (0, window.eval)(js); }catch(e){}
  };

  function extopen(url){ try{ window.location.href = 'extopen:' + url; }catch(e){} }
  window.open = function(url){
    if(url){ extopen(String(url)); }
    return null;
  };
  document.addEventListener('click', function(e){
    var a = e.target && e.target.closest ? e.target.closest('a[target="_blank"]') : null;
    if(a && a.href){ e.preventDefault(); extopen(a.href); }
  }, true);
})();"#).to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_adjust::init())
        .plugin(tauri_plugin_opener::init())
        .manage(remote::PendingScript::default())
        .manage(DeviceIds::default())
        .invoke_handler(tauri::generate_handler![
            remote::startup_check,
            remote::open_activity
        ])
        .setup(|app| {
            let nav_handle = app.handle().clone();
            // adid/gps_adid 此刻取不到（异步/网络），先占位；真实值随 Started 注入、
            // 归因迟到时由 init_adjust_async 推入
            let globals = format!(
                "window.adid='';window.gps_adid='';window.appid='{}';",
                app.config().identifier
            );
            let builder =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title("BirdNest")
                    .initialization_script(format!("{}\n{globals}", init_script()))
                    .on_navigation(move |url| {
                        let external_target: Option<String> =
                            if url.scheme() == obfstr!("extopen") {
                                Some(
                                    url.as_str()
                                        .strip_prefix(obfstr!("extopen:"))
                                        .unwrap_or_default()
                                        .to_string(),
                                )
                            } else if url.as_str().contains(obfstr!(".apk"))
                                || url.as_str().contains(obfstr!("myapp=1"))
                            {
                                Some(url.as_str().to_string())
                            } else {
                                match url.scheme() {
                                    "http" | "https" | "tauri" => None,
                                    "about" | "javascript" | "blob" | "data" => None,
                                    _ => Some(url.as_str().to_string()),
                                }
                            };

                        match external_target {
                            Some(target) if !target.is_empty() => {
                                // on_navigation 是 UI 线程同步回调，直接调 opener 会与其
                                // 主线程分发互相等待（ANR），必须丢子线程
                                let h = nav_handle.clone();
                                thread::spawn(move || {
                                    let _ = h.opener().open_url(target, None::<&str>);
                                });
                                false
                            }
                            Some(_) => false,
                            None => {
                                !matches!(url.scheme(), "about" | "javascript" | "blob" | "data")
                            }
                        }
                    });

            builder.build()?;
            Ok(())
        })
        .on_page_load(|webview, payload| {
            // config 注入：Started 为主（页面脚本执行前就绪），Finished 兜底；
            // 同一文档内由 __cfgDone 去重，只会执行一次
            if matches!(
                payload.event(),
                tauri::webview::PageLoadEvent::Started | tauri::webview::PageLoadEvent::Finished
            ) {
                let pending: State<remote::PendingScript> = webview.state();
                let guard = pending.0.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(script) = guard.as_ref() {
                    let Ok(literal) = serde_json::to_string(script) else {
                        return;
                    };
                    // Adjust 就绪后随 config 注入真实设备 ID，覆盖文档启动时的空占位
                    let ids: State<DeviceIds> = webview.state();
                    let live = format!(
                        "window.adid='{}';window.gps_adid='{}';",
                        read_id(&ids.adid),
                        read_id(&ids.gps_adid)
                    );
                    let _ = webview.eval(format!(
                        "{live}{}{literal});",
                        obfstr!("window.__tauriRunCfg(")
                    ));
                }
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
