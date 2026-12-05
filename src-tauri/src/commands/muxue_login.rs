use crate::error::AppError;
use crate::services::muxue_login::{fetch_profile, MuxueLoginStore, MuxueProfile};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[tauri::command]
pub async fn muxue_login_profile() -> Result<Option<MuxueProfile>, String> {
    let Some(token) = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
    else {
        return Ok(None);
    };
    fetch_profile(&token).await
}

const WINDOW_LABEL: &str = "muxue-login";
const INTERNAL: &str = "https://v2.muxueai.pro/purchase";
const BACKUP: &str = "https://www.yuque.com/ababa-haoqq/ykpku4/tgnr1zsnpleavhoz?singleDoc";
const BALANCE_EVENT: &str = "muxue-recharge-refresh";

// Keep the default persistent context used by the main window and older logins.
// A separate context can disappear when its last (login) window closes.
fn muxue_webview<'a>(
    app: &'a AppHandle,
    label: &str,
    url: WebviewUrl,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, url)
}

fn payment_result(url: &url::Url) -> bool {
    url.origin().ascii_serialization() == "https://v2.muxueai.pro"
        && url.path() == "/payment/result"
}

const BACK_ID: &str = "muxue-recharge-back";
const REFRESH_ID: &str = "muxue-recharge-refresh";

#[derive(Debug, PartialEq)]
enum RechargeAction {
    Back,
    Refresh,
    Channel(&'static str),
}

fn recharge_action(id: &str) -> Option<RechargeAction> {
    match id {
        BACK_ID => Some(RechargeAction::Back),
        REFRESH_ID => Some(RechargeAction::Refresh),
        "muxue-recharge-internal" => Some(RechargeAction::Channel(INTERNAL)),
        "muxue-recharge-backup" => Some(RechargeAction::Channel(BACKUP)),
        _ => None,
    }
}

fn recharge_navigation(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.domain().is_some_and(|host| {
            host.contains('.') && !host.trim_end_matches('.').ends_with(".localhost")
        })
}

#[cfg(test)]
mod recharge_tests {
    use super::*;
    #[test]
    fn recharge_menu_dispatches_navigation_and_fixed_channels() {
        use RechargeAction::*;
        assert_eq!(recharge_action("muxue-recharge-back"), Some(Back));
        assert_eq!(recharge_action("muxue-recharge-refresh"), Some(Refresh));
        assert_eq!(
            recharge_action("muxue-recharge-internal"),
            Some(Channel(INTERNAL))
        );
        assert_eq!(
            recharge_action("muxue-recharge-backup"),
            Some(Channel(BACKUP))
        );
        assert_eq!(recharge_action("https://example.com"), None);
    }

    #[test]
    fn recharge_navigation_and_result() {
        let parse = |s: &str| url::Url::parse(s).unwrap();
        for entry in [INTERNAL, BACKUP] {
            assert!(recharge_navigation(&parse(entry)));
        }
        assert!(!payment_result(&parse(INTERNAL)));
        assert!(payment_result(&parse(
            "https://v2.muxueai.pro/payment/result?id=1"
        )));
        for url in [
            "https://example.org/payment/result",
            "https://v2.muxueai.pro:8443/payment/result",
            "https://v2.muxueai.pro/payment/qrcode",
        ] {
            assert!(!payment_result(&parse(url)));
        }
        for url in [
            "tauri://localhost/recharge.html",
            "https://tauri.localhost/",
            "file:///test",
            "http://example.org/",
        ] {
            assert!(!recharge_navigation(&parse(url)));
        }
    }
}

#[tauri::command]
pub async fn muxue_recharge_open(
    app: AppHandle,
    title: String,
    loading_label: String,
    back_label: String,
    refresh_label: String,
    internal_label: String,
    backup_label: String,
) -> Result<(), String> {
    const LABEL: &str = "muxue-recharge";
    static OPEN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _guard = OPEN.lock().await;
    if let Some(window) = app.get_webview_window(LABEL) {
        window.unminimize().map_err(|e| e.to_string())?;
        window.show().map_err(|e| e.to_string())?;
        return window.set_focus().map_err(|e| e.to_string());
    }
    use tauri::menu::{MenuItem, SubmenuBuilder};
    let back = MenuItem::with_id(&app, BACK_ID, back_label, true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let refresh = MenuItem::with_id(&app, REFRESH_ID, refresh_label, true, None::<&str>)
        .map_err(|e| e.to_string())?;
    let channels = SubmenuBuilder::new(&app, &title);
    #[cfg(target_os = "macos")]
    let channels = channels.item(&back).item(&refresh).separator();
    let channels = channels
        .text("muxue-recharge-internal", internal_label)
        .text("muxue-recharge-backup", backup_label)
        .build()
        .map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let app_menu = app.menu().ok_or("Missing application menu")?;
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };
    let popup_app = app.clone();
    let builder = muxue_webview(&app, LABEL, WebviewUrl::External(INTERNAL.parse().unwrap()));
    #[cfg(not(target_os = "macos"))]
    let builder = builder.menu(
        tauri::menu::Menu::with_items(&app, &[&back, &refresh, &channels])
            .map_err(|e| e.to_string())?,
    );
    let loading_title = format!("{title} · {loading_label}");
    let window = builder
        .title(&loading_title)
        .on_page_load(move |window, payload| {
            let caption = match payload.event() {
                tauri::webview::PageLoadEvent::Started => &loading_title,
                tauri::webview::PageLoadEvent::Finished => &title,
            };
            let _ = window.set_title(caption);
        })
        .on_menu_event(|owner, event| {
            let Some(action) = recharge_action(event.id().as_ref()) else {
                return;
            };
            let Some(window) = owner.get_webview_window(LABEL) else {
                return;
            };
            let result = match action {
                RechargeAction::Back => window.eval("window.history.back()"),
                RechargeAction::Refresh => window.eval(include_str!("muxue_recharge_refresh.js")),
                RechargeAction::Channel(address) => window.navigate(address.parse().unwrap()),
            };
            if let Err(error) = result {
                log::warn!("Recharge navigation failed: {error}");
            }
        })
        .on_navigation(recharge_navigation)
        .on_new_window(move |url, _| {
            if recharge_navigation(&url) {
                if let Some(window) = popup_app.get_webview_window(LABEL) {
                    tauri::async_runtime::spawn(async move {
                        let _ = window.navigate(url);
                    });
                }
            }
            tauri::webview::NewWindowResponse::Deny
        })
        .inner_size(880.0, 660.0)
        .center()
        .build()
        .map_err(|_| "无法打开充值窗口")?;
    #[cfg(target_os = "macos")]
    if let Err(error) = app_menu.append(&channels) {
        let _ = window.destroy();
        return Err(error.to_string());
    }
    let closed = Arc::new(AtomicBool::new(false));
    let destroyed = closed.clone();
    let close_app = app.clone();
    window.on_window_event(move |event| {
        if matches!(event, tauri::WindowEvent::Destroyed) {
            destroyed.store(true, Ordering::Release);
            #[cfg(target_os = "macos")]
            let _ = app_menu.remove(&channels);
            let _ = close_app.emit_to("main", BALANCE_EVENT, ());
        }
    });
    // The site's Vue router can enter the result page without a document load.
    tauri::async_runtime::spawn(async move {
        let mut on_result = false;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            if closed.load(Ordering::Acquire) {
                break;
            }
            if let Ok(url) = window.url() {
                let result = payment_result(&url);
                if result && !on_result {
                    let _ = app.emit_to("main", BALANCE_EVENT, ());
                }
                on_result = result;
            }
        }
    });
    Ok(())
}

#[tauri::command]
pub fn muxue_login_status() -> Result<bool, AppError> {
    MuxueLoginStore::new().is_logged_in()
}

#[tauri::command]
pub async fn muxue_login_clear(app: AppHandle) -> Result<(), AppError> {
    if let Some(window) = app.get_webview_window("muxue-recharge") {
        window
            .destroy()
            .map_err(|_| AppError::Message("无法关闭充值窗口".into()))?;
    }
    // Forget the site's refresh session on explicit sign-out. Use the same
    // scoped deletion as older logins, without clearing other origins' data.
    let main = app
        .get_webview_window("main")
        .ok_or_else(|| AppError::Message("无法清除沐雪会话".into()))?;
    let mut address: url::Url = MuxueLoginStore::login_url().parse().expect("固定登录地址");
    address.set_path("/api/v1/auth/refresh");
    let clear_error = |_| AppError::Message("无法清除沐雪会话".into());
    for cookie in main.cookies_for_url(address).map_err(clear_error)? {
        main.delete_cookie(cookie).map_err(clear_error)?;
    }
    crate::services::muxue_login::clear_muxue_drafts();
    MuxueLoginStore::new().clear()
}

#[tauri::command]
pub async fn muxue_model_catalog(
) -> Result<Vec<crate::services::muxue_login::MuxueCatalogGroup>, String> {
    let token = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
        .ok_or("请先登录沐雪")?;
    crate::services::muxue_login::fetch_catalog(&token).await
}

#[tauri::command(rename_all = "camelCase")]
pub async fn muxue_model_create(
    group_id: u64,
    model: String,
    draft_id: String,
) -> Result<(), String> {
    let token = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
        .ok_or("请先登录沐雪")?;
    crate::services::muxue_login::create_draft(&token, group_id, &model, &draft_id).await
}

#[tauri::command(rename_all = "camelCase")]
pub fn muxue_model_candidates(
    draft_id: String,
) -> Result<Vec<crate::services::muxue_login::MuxueAvailableApp>, String> {
    let token = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
        .ok_or("请先登录沐雪")?;
    crate::services::muxue_login::draft_candidates(&token, &draft_id)
}

#[tauri::command(rename_all = "camelCase")]
pub fn muxue_model_prepare(
    draft_id: String,
    app: String,
) -> Result<crate::provider::Provider, String> {
    let token = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
        .ok_or("请先登录沐雪")?;
    crate::services::muxue_login::prepare_draft(&token, &draft_id, &app)
}

#[tauri::command(rename_all = "camelCase")]
pub async fn muxue_model_save(
    app_handle: AppHandle,
    draft_id: String,
    app: String,
    provider: crate::provider::Provider,
) -> Result<String, String> {
    let token = MuxueLoginStore::new()
        .token()
        .map_err(|_| "读取沐雪账号失败")?
        .ok_or("请先登录沐雪")?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app_handle
            .try_state::<crate::store::AppState>()
            .ok_or_else(|| "应用状态不可用".to_string())?;
        crate::services::muxue_login::save_prepared(
            &token,
            &draft_id,
            &app,
            provider,
            state.inner(),
        )
    })
    .await
    .map_err(|error| format!("保存沐雪模型任务失败：{error}"))?
}

#[tauri::command]
pub async fn muxue_login_open(app: AppHandle) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(WINDOW_LABEL) {
        window.show().map_err(|e| e.to_string())?;
        window.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let monitor = app
        .get_webview_window("main")
        .and_then(|main| main.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());
    let attempt = uuid::Uuid::new_v4().to_string();
    let callback = format!("/__cc_switch_login/{attempt}");
    let script = include_str!("muxue_login.js").replace("__LOGIN_CALLBACK__", &callback);
    let handle = app.clone();
    let mut builder = muxue_webview(
        &app,
        WINDOW_LABEL,
        WebviewUrl::External("about:blank".parse().expect("about:blank")),
    )
    .initialization_script(script)
    .on_navigation(move |url| {
        if url.origin().ascii_serialization() != "https://v2.muxueai.pro" || url.path() != callback
        {
            return true;
        }
        // 片段不发送给服务器；拦截回调，不加载这个地址。
        if let Some(token) = url.fragment().and_then(|s| {
            url::form_urlencoded::parse(s.as_bytes())
                .find(|(k, _)| k == "token")
                .map(|(_, v)| v.into_owned())
        }) {
            if !token.is_empty() && token.len() <= 16384 {
                let handle = handle.clone();
                tauri::async_runtime::spawn(async move {
                    if MuxueLoginStore::new().save_token(&token).is_ok() {
                        let _ = handle.emit_to("main", "muxue-login-changed", ());
                        if let Some(window) = handle.get_webview_window(WINDOW_LABEL) {
                            let _ = window.close();
                        }
                    } else {
                        let _ = handle.emit_to("main", "muxue-login-error", ());
                        if let Some(window) = handle.get_webview_window(WINDOW_LABEL) {
                            let _ = window.close();
                        }
                    }
                });
            }
        }
        false
    })
    .title("沐雪登录")
    .inner_size(480.0, 560.0)
    .resizable(true);
    if let Some(monitor) = monitor {
        let area = monitor.work_area();
        let scale = monitor.scale_factor();
        let size = area.size.to_logical::<f64>(scale);
        let origin = area.position.to_logical::<f64>(scale);
        // 为原生标题栏、边框和工作区边缘留出空间。
        let width = (size.width - 48.0).clamp(1.0, 480.0);
        let height = (size.height - 88.0).clamp(1.0, 600.0);
        builder = builder.inner_size(width, height).position(
            origin.x + (size.width - width) / 2.0,
            origin.y + (size.height - height - 40.0) / 2.0,
        );
    }
    let window = builder.visible(false).build().map_err(|e| e.to_string())?;
    let start = || -> tauri::Result<()> {
        let login: url::Url = MuxueLoginStore::login_url().parse().expect("固定登录地址");
        window.navigate(login)?;
        window.show()?;
        window.set_focus()
    };
    if let Err(error) = start() {
        let _ = window.close();
        return Err(format!("启动沐雪登录失败：{error}"));
    }
    Ok(())
}
