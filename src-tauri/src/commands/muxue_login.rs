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

#[tauri::command]
pub fn muxue_login_status() -> Result<bool, AppError> {
    MuxueLoginStore::new().is_logged_in()
}

#[tauri::command]
pub fn muxue_login_clear() -> Result<(), AppError> {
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
    let mut builder = WebviewWindowBuilder::new(
        &app,
        WINDOW_LABEL,
        WebviewUrl::External("about:blank".parse().expect("about:blank")),
    )
    .incognito(true)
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
    // 登录窗关闭后，WebView2 仍可能复用隐私会话。先清理沐雪的认证 Cookie，
    // 再加载登录页，避免站点跳过登录请求而客户端一直等不到完成事件。
    let start = || -> tauri::Result<()> {
        let login: url::Url = MuxueLoginStore::login_url().parse().expect("固定登录地址");
        for path in ["/login", "/api/v1/auth/refresh", "/api/v1/auth/me"] {
            let mut address = login.clone();
            address.set_path(path);
            for cookie in window.cookies_for_url(address)? {
                window.delete_cookie(cookie)?;
            }
        }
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
