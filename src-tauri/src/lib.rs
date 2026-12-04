pub mod proxy;

use std::{
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use parking_lot::Mutex;
use proxy::{
    BpAction, Event, ProxyState,
    flow::{EditedMessage, FlowDetail, FlowSummary, message_view},
    rules::Rule,
    sysproxy,
};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager, RunEvent};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Settings {
    port: u16,
    ssl_enabled: bool,
    bypass: Vec<String>,
    rules: Vec<Rule>,
    /// "en" | "vi" | "" (= follow the OS)
    lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            port: 8899,
            ssl_enabled: true,
            // Apple services pin certificates; decrypting them only causes noise.
            bypass: vec![
                "*.apple.com".into(),
                "*.icloud.com".into(),
                "*.mzstatic.com".into(),
                "*.push.apple.com".into(),
            ],
            rules: vec![],
            lang: String::new(),
        }
    }
}

struct AppState {
    proxy: Arc<ProxyState>,
    settings: Mutex<Settings>,
    settings_path: PathBuf,
    sys_proxy_owned: Mutex<bool>,
}

impl AppState {
    fn save(&self) {
        let s = self.settings.lock().clone();
        if let Ok(json) = serde_json::to_string_pretty(&s) {
            let _ = std::fs::write(&self.settings_path, json);
        }
    }
}

type Res<T> = Result<T, String>;
fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    port: u16,
    recording: bool,
    ssl_enabled: bool,
    system_proxy: bool,
    ca_trusted: bool,
    ca_path: String,
    local_ip: Option<String>,
    bypass: Vec<String>,
    rules: Vec<Rule>,
    lang: String,
}

#[tauri::command]
async fn get_info(app: tauri::State<'_, AppState>) -> Res<Info> {
    let p = &app.proxy;
    let port = p.port.load(Ordering::Relaxed);
    let s = app.settings.lock().clone();
    let ca_trusted = p.ca.is_trusted();
    Ok(Info {
        port,
        recording: p.recording.load(Ordering::Relaxed),
        ssl_enabled: p.ssl_enabled.load(Ordering::Relaxed),
        system_proxy: sysproxy::status(port),
        ca_trusted,
        ca_path: p.ca.cert_path.display().to_string(),
        local_ip: local_ip_address::local_ip().ok().map(|i| i.to_string()),
        bypass: s.bypass,
        rules: s.rules,
        lang: s.lang,
    })
}

#[tauri::command]
fn list_flows(app: tauri::State<'_, AppState>) -> Vec<FlowSummary> {
    app.proxy.store.summaries()
}

#[tauri::command]
fn get_flow(app: tauri::State<'_, AppState>, id: u64) -> Option<FlowDetail> {
    app.proxy.store.with(id, |f| FlowDetail {
        summary: f.summary.clone(),
        request: message_view(&f.request),
        response: f.response.as_ref().map(message_view),
    })
}

#[tauri::command]
fn clear_flows(app: tauri::State<'_, AppState>) {
    app.proxy.clear();
}

#[tauri::command]
fn set_recording(app: tauri::State<'_, AppState>, on: bool) {
    app.proxy.recording.store(on, Ordering::Relaxed);
    if !on {
        app.proxy.resume_all();
    }
}

#[tauri::command]
fn set_ssl(app: tauri::State<'_, AppState>, on: bool) {
    app.proxy.ssl_enabled.store(on, Ordering::Relaxed);
    app.proxy.forget_failed_hosts();
    app.settings.lock().ssl_enabled = on;
    app.save();
}

#[tauri::command]
async fn set_port(app: tauri::State<'_, AppState>, port: u16) -> Res<()> {
    let was_sys = sysproxy::status(app.proxy.port.load(Ordering::Relaxed));
    app.proxy.start(port).await.map_err(e2s)?;
    app.settings.lock().port = port;
    app.save();
    if was_sys {
        tauri::async_runtime::spawn_blocking(move || sysproxy::set(true, port)).await.map_err(e2s)?.map_err(e2s)?;
    }
    Ok(())
}

#[tauri::command]
async fn set_system_proxy(app: tauri::State<'_, AppState>, on: bool) -> Res<()> {
    let port = app.proxy.port.load(Ordering::Relaxed);
    tauri::async_runtime::spawn_blocking(move || sysproxy::set(on, port)).await.map_err(e2s)?.map_err(e2s)?;
    *app.sys_proxy_owned.lock() = on;
    Ok(())
}

#[tauri::command]
async fn install_ca(app: tauri::State<'_, AppState>) -> Res<bool> {
    let proxy = app.proxy.clone();
    tauri::async_runtime::spawn_blocking(move || {
        proxy.ca.install()?;
        proxy.forget_failed_hosts();
        Ok::<_, anyhow::Error>(proxy.ca.is_trusted())
    })
    .await
    .map_err(e2s)?
    .map_err(e2s)
}

#[tauri::command]
fn set_lang(app: tauri::State<'_, AppState>, lang: String) {
    proxy::i18n::set_vi(lang == "vi");
    app.settings.lock().lang = lang;
    app.save();
}

#[tauri::command]
fn retry_host(app: tauri::State<'_, AppState>, host: String) {
    app.proxy.retry_host(host.split(':').next().unwrap_or(&host));
}

#[tauri::command]
fn save_rules(app: tauri::State<'_, AppState>, rules: Vec<Rule>) {
    *app.proxy.rules.write() = rules.clone();
    app.settings.lock().rules = rules;
    app.save();
}

#[tauri::command]
fn set_bypass(app: tauri::State<'_, AppState>, hosts: Vec<String>) {
    let hosts: Vec<String> = hosts.into_iter().map(|h| h.trim().to_string()).filter(|h| !h.is_empty()).collect();
    *app.proxy.bypass.write() = hosts.clone();
    app.proxy.forget_failed_hosts();
    app.settings.lock().bypass = hosts;
    app.save();
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResumeArgs {
    abort: bool,
    edit: Option<EditedMessage>,
}

#[tauri::command]
fn resume(app: tauri::State<'_, AppState>, id: u64, args: ResumeArgs) -> bool {
    let action = if args.abort { BpAction::Abort } else { BpAction::Continue(args.edit) };
    app.proxy.resume(id, action)
}

#[tauri::command]
async fn repeat(app: tauri::State<'_, AppState>, id: u64, edit: Option<EditedMessage>) -> Res<u64> {
    app.proxy.repeat(id, edit).map_err(e2s)
}

/// Coalesce flow updates and push them to the UI ~12 times per second.
fn spawn_event_pump(app: tauri::AppHandle, mut rx: tokio::sync::mpsc::UnboundedReceiver<Event>) {
    tauri::async_runtime::spawn(async move {
        let mut batch: indexmap_lite::Batch = Default::default();
        let mut tick = tokio::time::interval(Duration::from_millis(80));
        loop {
            tokio::select! {
                ev = rx.recv() => match ev {
                    Some(Event::Upsert(s)) => batch.push(s),
                    Some(Event::Cleared) => { batch.clear(); let _ = app.emit("flows:cleared", ()); }
                    None => break,
                },
                _ = tick.tick() => {
                    if !batch.is_empty() {
                        let _ = app.emit("flows:update", batch.take());
                    }
                }
            }
        }
    });
}

/// Tiny insertion-ordered "latest summary per id" buffer.
mod indexmap_lite {
    use super::FlowSummary;
    use std::collections::HashMap;

    #[derive(Default)]
    pub struct Batch {
        order: Vec<u64>,
        items: HashMap<u64, FlowSummary>,
    }
    impl Batch {
        pub fn push(&mut self, s: FlowSummary) {
            if self.items.insert(s.id, s.clone()).is_none() {
                self.order.push(s.id);
            }
        }
        pub fn is_empty(&self) -> bool {
            self.order.is_empty()
        }
        pub fn clear(&mut self) {
            self.order.clear();
            self.items.clear();
        }
        pub fn take(&mut self) -> Vec<FlowSummary> {
            let out = self.order.drain(..).filter_map(|id| self.items.remove(&id)).collect();
            self.items.clear();
            out
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            let settings_path = dir.join("settings.json");
            let settings: Settings = std::fs::read_to_string(&settings_path)
                .ok()
                .and_then(|s| serde_json::from_str(&s).ok())
                .unwrap_or_default();

            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            let proxy = ProxyState::new(&dir, tx)?;
            proxy.ssl_enabled.store(settings.ssl_enabled, Ordering::Relaxed);
            proxy::i18n::set_vi(settings.lang == "vi");
            *proxy.rules.write() = settings.rules.clone();
            *proxy.bypass.write() = settings.bypass.clone();

            // Start on the saved port; fall back to a few neighbours if it is taken.
            let base = settings.port;
            let p2 = proxy.clone();
            let started = tauri::async_runtime::block_on(async move {
                for port in [base, base + 1, base + 2, base + 10] {
                    if p2.start(port).await.is_ok() {
                        return Some(port);
                    }
                }
                None
            });
            if started.is_none() {
                eprintln!("peek: could not bind proxy port");
            }

            spawn_event_pump(app.handle().clone(), rx);
            app.manage(AppState {
                proxy,
                settings: Mutex::new(settings),
                settings_path,
                sys_proxy_owned: Mutex::new(false),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_info,
            list_flows,
            get_flow,
            clear_flows,
            set_recording,
            set_ssl,
            set_port,
            set_system_proxy,
            install_ca,
            retry_host,
            set_lang,
            save_rules,
            set_bypass,
            resume,
            repeat,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Peek");

    app.run(|handle, event| {
        if let RunEvent::Exit = event {
            // Never leave the machine pointing at a dead proxy.
            let st = handle.state::<AppState>();
            let port = st.proxy.port.load(Ordering::Relaxed);
            if *st.sys_proxy_owned.lock() || sysproxy::status(port) {
                let _ = sysproxy::set(false, port);
            }
        }
    });
}
