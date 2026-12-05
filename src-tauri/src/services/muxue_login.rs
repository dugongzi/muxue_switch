use crate::deeplink::{build_muxue_provider, ApiFormat, DeepLinkImportRequest};
use crate::error::AppError;
use crate::services::agy_account::keychain::{AgyLoginStore, SystemKeychain};
use crate::store::AppState;
use crate::AppType;
use sha2::Digest;
use std::collections::{HashMap, HashSet};
use std::str::FromStr;
use std::sync::{Arc, Mutex, OnceLock};
use tokio::sync::OnceCell;
use uuid::Uuid;
use ApiFormat::{Anthropic, OpenAiChat, OpenAiResponses};

const LOGIN_URL: &str = "https://v2.muxueai.pro/login";
const PROFILE_URL: &str = "https://v2.muxueai.pro/api/v1/auth/me";
const GROUPS_URL: &str = "https://v2.muxueai.pro/api/v1/groups/available";
const PLAZA_URL: &str = "https://v2.muxueai.pro/api/v1/model-plaza";
const CREATE_KEY_URL: &str = "https://v2.muxueai.pro/api/v1/keys";

#[derive(serde::Deserialize)]
struct Envelope<T> {
    code: serde_json::Value,
    data: Option<T>,
}

#[derive(serde::Deserialize)]
struct AvailableGroup {
    id: u64,
}

#[derive(serde::Deserialize)]
struct PlazaResponse {
    groups: Vec<PlazaGroup>,
}

#[derive(serde::Deserialize)]
struct PlazaGroup {
    id: u64,
    name: String,
    platform: String,
    models: Vec<PlazaModel>,
}

#[derive(serde::Deserialize)]
struct PlazaModel {
    name: String,
}

#[derive(serde::Deserialize)]
struct CreatedKey {
    key: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxueCatalogGroup {
    pub id: u64,
    pub name: String,
    pub platform: String,
    pub models: Vec<MuxueCatalogModel>,
}

#[derive(serde::Serialize)]
pub struct MuxueCatalogModel {
    pub name: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MuxueAvailableApp {
    pub id: String,
    pub requires_proxy: bool,
}

struct DraftEntry {
    account_fingerprint: [u8; 32],
    group_id: u64,
    model: String,
    ready: OnceCell<MuxueDraft>,
}

struct MuxueDraft {
    formats: &'static [ApiFormat],
    group_name: String,
    api_key: String,
    prepared: Mutex<HashMap<String, crate::provider::Provider>>,
    saved: Mutex<HashMap<String, String>>,
}

static DRAFTS: OnceLock<Mutex<HashMap<Uuid, Arc<DraftEntry>>>> = OnceLock::new();
const EXPIRED_DRAFT: &str = "沐雪模型草稿已失效";

fn drafts() -> std::sync::MutexGuard<'static, HashMap<Uuid, Arc<DraftEntry>>> {
    DRAFTS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

fn account_fingerprint(token: &str) -> [u8; 32] {
    sha2::Sha256::digest(token).into()
}

fn ready_entry(token: &str, draft_id: &str) -> Result<Arc<DraftEntry>, String> {
    let id = Uuid::parse_str(draft_id).map_err(|_| EXPIRED_DRAFT)?;
    drafts()
        .get(&id)
        .filter(|entry| {
            entry.account_fingerprint == account_fingerprint(token) && entry.ready.initialized()
        })
        .cloned()
        .ok_or_else(|| EXPIRED_DRAFT.to_string())
}

fn business_code_ok(code: &serde_json::Value) -> bool {
    code.as_i64() == Some(0) || code.as_str() == Some("0")
}

fn group_formats(platform: &str) -> &'static [ApiFormat] {
    let platform = platform.trim();
    if platform.eq_ignore_ascii_case("anthropic") {
        &[Anthropic]
    } else if platform.eq_ignore_ascii_case("openai") {
        // Responses is confirmed only for the OpenAI platform.
        &[OpenAiChat, OpenAiResponses]
    } else {
        &[OpenAiChat]
    }
}

fn panel_client() -> Result<reqwest::Client, reqwest::Error> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(15))
        .build()
}

async fn panel_data<T: serde::de::DeserializeOwned>(
    request: reqwest::RequestBuilder,
    failure: &str,
) -> Result<T, String> {
    let response = request.send().await.map_err(|_| failure.to_string())?;
    if !response.status().is_success() {
        return Err(failure.to_string());
    }
    let body = response
        .json::<Envelope<T>>()
        .await
        .map_err(|_| failure.to_string())?;
    if !business_code_ok(&body.code) {
        return Err(failure.to_string());
    }
    body.data.ok_or_else(|| failure.to_string())
}

pub fn clear_muxue_drafts() {
    drafts().clear();
}

pub async fn fetch_catalog(token: &str) -> Result<Vec<MuxueCatalogGroup>, String> {
    let failure = "无法读取沐雪模型目录，请重试";
    let client = panel_client().map_err(|_| failure)?;
    let available: Vec<AvailableGroup> =
        panel_data(client.get(GROUPS_URL).bearer_auth(token), failure).await?;
    let available_ids: HashSet<_> = available.into_iter().map(|g| g.id).collect();
    let plaza: PlazaResponse =
        panel_data(client.get(PLAZA_URL).bearer_auth(token), failure).await?;
    Ok(plaza
        .groups
        .into_iter()
        .filter(|group| available_ids.contains(&group.id))
        .map(|group| MuxueCatalogGroup {
            platform: group.platform,
            id: group.id,
            name: group.name,
            models: group
                .models
                .into_iter()
                .map(|model| MuxueCatalogModel { name: model.name })
                .collect(),
        })
        .collect())
}

pub async fn create_draft(
    token: &str,
    group_id: u64,
    model: &str,
    draft_id: &str,
) -> Result<(), String> {
    create_draft_with(
        token,
        group_id,
        model,
        draft_id,
        || fetch_catalog(token),
        |id, model| issue_key(token, group_id, model, id),
    )
    .await
}

async fn issue_key(token: &str, group_id: u64, model: String, id: Uuid) -> Result<String, String> {
    let failure = "无法创建沐雪模型，请重试";
    let request = panel_client()
        .map_err(|_| failure)?
        .post(CREATE_KEY_URL)
        .bearer_auth(token)
        .header("Idempotency-Key", id.to_string())
        .json(&serde_json::json!({"name": format!("MUXUE Switch {model}"), "group_id": group_id}));
    let CreatedKey { key } = panel_data(request, failure).await?;
    Ok(key)
}

async fn create_draft_with<Catalog, Key>(
    token: &str,
    group_id: u64,
    model: &str,
    draft_id: &str,
    fetch: impl FnOnce() -> Catalog,
    issue: impl FnOnce(Uuid, String) -> Key,
) -> Result<(), String>
where
    Catalog: std::future::Future<Output = Result<Vec<MuxueCatalogGroup>, String>>,
    Key: std::future::Future<Output = Result<String, String>>,
{
    let id = Uuid::parse_str(draft_id).map_err(|_| "无效的草稿 UUID")?;
    let model = model.trim();
    if model.is_empty() {
        return Err("无效的沐雪模型创建参数".into());
    }
    let fingerprint = account_fingerprint(token);
    let entry = drafts()
        .entry(id)
        .or_insert_with(|| {
            Arc::new(DraftEntry {
                account_fingerprint: fingerprint,
                group_id,
                model: model.to_string(),
                ready: OnceCell::new(),
            })
        })
        .clone();
    if entry.account_fingerprint != fingerprint
        || entry.group_id != group_id
        || entry.model != model
    {
        return Err("草稿参数与已创建的沐雪模型不匹配".into());
    }
    // Concurrent retries share the same initialization. A failed request can be retried.
    entry
        .ready
        .get_or_try_init(|| async {
            let catalog = fetch().await?;
            let group = catalog
                .iter()
                .find(|g| g.id == group_id)
                .ok_or("所选沐雪分组不可用")?;
            if !group.models.iter().any(|m| m.name == model) {
                return Err("所选沐雪模型不可用".to_string());
            }
            let api_key = issue(id, model.to_string()).await?;
            if api_key.trim().is_empty() || api_key.trim() == token.trim() {
                return Err("沐雪未返回模型密钥".to_string());
            }
            Ok(MuxueDraft {
                formats: group_formats(&group.platform),
                group_name: group.name.clone(),
                api_key,
                prepared: Mutex::default(),
                saved: Mutex::default(),
            })
        })
        .await?;
    if !drafts()
        .get(&id)
        .is_some_and(|active| Arc::ptr_eq(active, &entry))
    {
        return Err(EXPIRED_DRAFT.into());
    }
    Ok(())
}

fn choose_format(formats: &[ApiFormat], app: &AppType) -> Option<ApiFormat> {
    let preferred = if matches!(app, AppType::Codex | AppType::GrokBuild) {
        OpenAiResponses
    } else {
        OpenAiChat
    };
    if formats.contains(&preferred) && preferred.native_value(app).is_some() {
        return Some(preferred);
    }
    formats
        .iter()
        .copied()
        .find(|format| format.native_value(app).is_some())
}

pub fn draft_candidates(token: &str, draft_id: &str) -> Result<Vec<MuxueAvailableApp>, String> {
    let entry = ready_entry(token, draft_id)?;
    let draft = entry.ready.get().ok_or(EXPIRED_DRAFT)?;
    let mut apps = AppType::all()
        .filter_map(|app| {
            let format = choose_format(draft.formats, &app)?;
            let requires_proxy = match app {
                AppType::Claude => format != Anthropic,
                AppType::ClaudeDesktop => {
                    format != Anthropic
                        || !crate::claude_desktop_config::is_claude_safe_model_id(&entry.model)
                }
                AppType::Codex | AppType::GrokBuild => format != OpenAiResponses,
                _ => false,
            };
            Some(MuxueAvailableApp {
                id: app.as_str().to_string(),
                requires_proxy,
            })
        })
        .collect::<Vec<_>>();
    apps.sort_by_key(|app| {
        if app.id == "claude" {
            0
        } else if app.id == "claude-desktop" {
            1
        } else {
            2
        }
    });
    Ok(apps)
}

fn provider_request(
    app: &str,
    endpoint: &str,
    model: &str,
    api_format: &str,
    api_key: &str,
    display_name: &str,
) -> Result<DeepLinkImportRequest, String> {
    let app = AppType::from_str(app).map_err(|_| "不支持的应用")?;
    let format = ApiFormat::parse(api_format).map_err(|_| "不支持的接口协议")?;
    if format.native_value(&app).is_none() {
        return Err("该应用不支持所选接口协议".into());
    }
    let url = url::Url::parse(endpoint).map_err(|_| "模型接口地址无效")?;
    if url.scheme() != "https"
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || endpoint.contains(',')
    {
        return Err("模型接口必须是单个不含凭据的 HTTPS 地址".into());
    }
    if [api_key, display_name, model]
        .iter()
        .any(|s| s.trim().is_empty())
    {
        return Err("模型、密钥与显示名不能为空".into());
    }
    Ok(DeepLinkImportRequest {
        version: "v1".into(),
        resource: "provider".into(),
        enabled: Some(false),
        app: Some(app.as_str().into()),
        endpoint: Some(endpoint.into()),
        model: Some(model.trim().into()),
        name: Some(display_name.trim().into()),
        api_format: Some(api_format.trim().into()),
        api_key: Some(api_key.trim().into()),
        ..Default::default()
    })
}

pub fn prepare_draft(
    token: &str,
    draft_id: &str,
    app_id: &str,
) -> Result<crate::provider::Provider, String> {
    let entry = ready_entry(token, draft_id)?;
    let app = AppType::from_str(app_id).map_err(|_| "不支持的应用")?;
    let app_id = app.as_str();
    let draft = entry.ready.get().ok_or(EXPIRED_DRAFT)?;
    let mut prepared = draft.prepared.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(provider) = prepared.get(app_id) {
        return Ok(provider.clone());
    }
    let format = choose_format(draft.formats, &app).ok_or("该应用不支持沐雪模型协议")?;
    let format_name = match format {
        Anthropic => "anthropic",
        OpenAiChat => "openai_chat",
        OpenAiResponses => "openai_responses",
        ApiFormat::GeminiNative => "gemini_native",
    };
    let endpoint = match (&app, format) {
        (AppType::WorkBuddy, OpenAiChat) => "https://v2.muxueai.pro/v1/chat/completions",
        (AppType::OpenCode, Anthropic) => "https://v2.muxueai.pro/v1",
        (_, OpenAiChat | OpenAiResponses) => "https://v2.muxueai.pro/v1",
        _ => "https://v2.muxueai.pro",
    };
    let request = provider_request(
        app_id,
        endpoint,
        &entry.model,
        format_name,
        &draft.api_key,
        &draft.group_name,
    )?;
    let provider = build_muxue_provider(&app, &request).map_err(|_| "准备沐雪供应商失败")?;
    prepared.insert(app_id.to_string(), provider.clone());
    Ok(provider)
}

pub fn save_prepared(
    token: &str,
    draft_id: &str,
    app_id: &str,
    mut provider: crate::provider::Provider,
    state: &AppState,
) -> Result<String, String> {
    let entry = ready_entry(token, draft_id)?;
    let app = AppType::from_str(app_id).map_err(|_| "不支持的应用")?;
    if provider.id.is_empty() {
        return Err("沐雪供应商标识无效".into());
    }
    let draft = entry.ready.get().ok_or(EXPIRED_DRAFT)?;
    let mut saved = draft.saved.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(id) = saved.get(app.as_str()) {
        if id == &provider.id {
            return Ok(id.clone());
        }
        return Err("该沐雪草稿已保存为其他供应商".into());
    }
    let prepared = draft.prepared.lock().unwrap_or_else(|e| e.into_inner());
    let original = prepared.get(app.as_str()).ok_or("请先准备沐雪供应商")?;
    if original.id != provider.id {
        return Err("沐雪供应商标识与草稿不匹配".into());
    }
    let endpoint = original
        .meta
        .as_ref()
        .and_then(|meta| meta.muxue_endpoint.as_deref())
        .ok_or("沐雪草稿没有请求地址")?;
    provider
        .enforce_muxue_urls(&app, endpoint)
        .map_err(|_| "沐雪供应商地址无效")?;
    drop(prepared);
    let id = provider.id.clone();
    let app_id = app.as_str().to_string();
    // Logout and concurrent saves must not invalidate a draft midway through a write.
    let active_drafts = drafts();
    let draft_uuid = Uuid::parse_str(draft_id).map_err(|_| EXPIRED_DRAFT)?;
    if !active_drafts
        .get(&draft_uuid)
        .is_some_and(|active| Arc::ptr_eq(active, &entry))
    {
        return Err(EXPIRED_DRAFT.into());
    }
    if state
        .db
        .provider_exists(&id, &app)
        .map_err(|_| "检查沐雪供应商失败")?
        || crate::services::provider::provider_exists_in_live_config(&app, &id)
            .map_err(|_| "检查沐雪供应商标识失败")?
    {
        return Err("沐雪供应商标识已存在".into());
    }
    provider.in_failover_queue = false;
    let added = if app.spec().additive {
        crate::services::ProviderService::add(state, app, provider, false)
    } else {
        crate::services::ProviderService::add_without_switching(state, app, provider)
    }
    .map_err(|_| "保存沐雪供应商失败")?;
    if !added {
        return Err("保存沐雪供应商失败".into());
    }
    saved.insert(app_id.to_string(), id.clone());
    Ok(id)
}

#[derive(serde::Deserialize, serde::Serialize)]
#[serde(rename_all(serialize = "camelCase"))]
pub struct MuxueProfile {
    #[serde(alias = "user_name", alias = "nickname", alias = "name")]
    username: Option<String>,
    #[serde(alias = "id", alias = "uid")]
    user_id: Option<serde_json::Value>,
    email: Option<String>,
    #[serde(alias = "avatar")]
    avatar_url: Option<String>,
    balance: Option<f64>,
    concurrency: Option<u64>,
    created_at: Option<String>,
}

#[derive(serde::Deserialize)]
struct ProfileResponse {
    code: serde_json::Value,
    data: Option<MuxueProfile>,
}

pub async fn fetch_profile(token: &str) -> Result<Option<MuxueProfile>, String> {
    let request_failed = || "无法获取沐雪账户资料，请重试".to_string();
    let response = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(12))
        .build()
        .map_err(|_| request_failed())?
        .get(PROFILE_URL)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|_| request_failed())?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(None);
    }
    let body = response
        .error_for_status()
        .map_err(|_| request_failed())?
        .json::<ProfileResponse>()
        .await
        .map_err(|_| request_failed())?;
    match body
        .code
        .as_i64()
        .or_else(|| body.code.as_str()?.parse().ok())
    {
        Some(0) => body.data.map(Some).ok_or_else(request_failed),
        Some(401) => Ok(None),
        _ => Err(request_failed()),
    }
}

pub struct MuxueLoginStore {
    keychain: SystemKeychain,
}

impl MuxueLoginStore {
    pub fn new() -> Self {
        Self {
            keychain: SystemKeychain::muxue(),
        }
    }

    pub fn token(&self) -> Result<Option<String>, AppError> {
        self.keychain.read()
    }

    pub fn save_token(&self, token: &str) -> Result<(), AppError> {
        if token.trim().is_empty() {
            return Err(AppError::InvalidInput("沐雪登录令牌不能为空".into()));
        }
        self.keychain.write(token)
    }

    pub fn clear(&self) -> Result<(), AppError> {
        self.keychain.delete()
    }

    pub fn login_url() -> &'static str {
        LOGIN_URL
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_protocol_matches_aisupass_group_api_type() {
        assert_eq!(group_formats(" Anthropic "), &[Anthropic]);
        assert_eq!(group_formats(" OpenAI "), &[OpenAiChat, OpenAiResponses]);
        for platform in ["gemini", "grok", "composite", "unknown"] {
            assert_eq!(group_formats(platform), &[OpenAiChat]);
        }
    }

    #[test]
    fn candidates_follow_deeplink_format_support() {
        for (platform, desktop_proxy, claude_proxy, responses_proxy) in [
            ("openai", true, true, false),
            ("anthropic", false, false, true),
            ("grok", true, true, true),
        ] {
            let formats = group_formats(platform);
            let id = fixture_draft(formats, "claude-sonnet-5", "fixture-key");
            let apps = draft_candidates("fixture-token", &id).unwrap();
            assert!(draft_candidates("other-token", &id).is_err());
            remove_fixture(&id);
            assert!(draft_candidates("fixture-token", &id).is_err());
            for app in AppType::all() {
                let matching: Vec<_> = apps.iter().filter(|a| a.id == app.as_str()).collect();
                let supported = formats
                    .iter()
                    .any(|format| format.native_value(&app).is_some());
                assert_eq!(matching.len(), usize::from(supported), "{}", app.as_str());
                if let Some(candidate) = matching.first() {
                    let proxy = match app {
                        AppType::Claude => claude_proxy,
                        AppType::ClaudeDesktop => desktop_proxy,
                        AppType::Codex | AppType::GrokBuild => responses_proxy,
                        _ => false,
                    };
                    assert_eq!(
                        serde_json::to_value(candidate).unwrap(),
                        serde_json::json!({
                            "id": app.as_str(), "requiresProxy": proxy
                        })
                    );
                }
            }
        }
        assert_eq!(
            choose_format(&[OpenAiResponses], &AppType::Claude),
            Some(OpenAiResponses)
        );
    }

    #[tokio::test]
    async fn concurrent_create_and_retry_issue_one_key_for_the_draft() {
        use std::cell::Cell;

        let id = Uuid::new_v4();
        let canonical = id.to_string();
        let alternate = canonical.to_uppercase();
        let catalog_calls = Cell::new(0);
        let key_calls = Cell::new(0);
        let fetch = || async {
            catalog_calls.set(catalog_calls.get() + 1);
            Ok(vec![MuxueCatalogGroup {
                id: 7,
                name: "Fixture".into(),
                platform: "OpenAI".into(),
                models: vec![MuxueCatalogModel {
                    name: "same-model".into(),
                }],
            }])
        };
        let issue = |key_id, model: String| {
            let key_calls = &key_calls;
            async move {
                assert_eq!(key_id, id);
                assert_eq!(model, "same-model");
                key_calls.set(key_calls.get() + 1);
                tokio::task::yield_now().await;
                Ok("fixture-key".into())
            }
        };
        let create =
            |draft_id| create_draft_with("fixture-token", 7, "same-model", draft_id, fetch, issue);
        let (first, second) = tokio::join!(create(&canonical), create(&alternate));
        first.unwrap();
        second.unwrap();
        create(&canonical).await.unwrap();
        assert!(
            create_draft_with("other-token", 7, "same-model", &canonical, fetch, issue)
                .await
                .is_err()
        );
        assert!(
            create_draft_with("fixture-token", 8, "same-model", &canonical, fetch, issue)
                .await
                .is_err()
        );
        assert_eq!((catalog_calls.get(), key_calls.get()), (1, 1));
        let entry = ready_entry("fixture-token", &alternate).unwrap();
        assert_eq!(entry.ready.get().unwrap().api_key, "fixture-key");
        let provider = prepare_draft("fixture-token", &alternate, "codex").unwrap();
        assert_eq!(provider.name, "Fixture");
        assert_eq!(
            entry.ready.get().unwrap().formats,
            &[OpenAiChat, OpenAiResponses]
        );
        remove_fixture(&canonical);
    }

    #[test]
    #[serial_test::serial]
    fn prepare_is_cached_and_cancel_does_not_create_a_provider() {
        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        let draft = fixture_draft(&[Anthropic], "draft-model", "draft-key");
        let first = prepare_draft("fixture-token", &draft, "claude").unwrap();
        assert_eq!(first.name, "Fixture group");
        let second = prepare_draft("fixture-token", &draft, "claude").unwrap();
        assert_eq!(first.id, second.id);
        assert_eq!(
            first.meta.as_ref().unwrap().muxue_endpoint.as_deref(),
            Some("https://v2.muxueai.pro")
        );
        assert_eq!(
            first.website_url.as_deref(),
            Some(crate::provider::MUXUE_WEBSITE_URL)
        );
        assert!(state
            .db
            .get_all_providers(&AppType::Claude)
            .unwrap()
            .is_empty());
        assert!(state
            .db
            .get_current_provider(&AppType::Claude)
            .unwrap()
            .is_none());
        remove_fixture(&draft);
    }

    #[test]
    fn import_only_constructs_inactive_compatible_providers() {
        let build = |app| {
            provider_request(
                app,
                "https://v2.muxueai.pro",
                "model",
                "openai_chat",
                "model-key",
                "显示名",
            )
        };
        for app in ["claude", "opencode"] {
            let request = build(app).unwrap();
            assert_eq!(request.resource, "provider");
            assert_eq!(request.enabled, Some(false));
            assert_eq!(request.api_key.as_deref(), Some("model-key"));
        }
        assert!(build("gemini").is_err());
    }

    fn fixture_draft(formats: &'static [ApiFormat], model: &str, key: &str) -> String {
        let id = Uuid::new_v4();
        drafts().insert(
            id,
            Arc::new(DraftEntry {
                account_fingerprint: account_fingerprint("fixture-token"),
                group_id: 1,
                model: model.into(),
                ready: OnceCell::new_with(Some(MuxueDraft {
                    formats,
                    group_name: "Fixture group".into(),
                    api_key: key.into(),
                    prepared: Mutex::default(),
                    saved: Mutex::default(),
                })),
            }),
        );
        id.to_string()
    }

    fn remove_fixture(id: &str) {
        drafts().remove(&Uuid::parse_str(id).unwrap());
    }

    #[test]
    #[serial_test::serial]
    fn explicit_empty_claude_mapping_survives_read_edit_and_switch() {
        let home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        let app = AppType::Claude;
        let draft = fixture_draft(&[Anthropic], "same-model", "fixture-key");
        let prepared = prepare_draft("fixture-token", &draft, app.as_str()).unwrap();
        let id = save_prepared("fixture-token", &draft, app.as_str(), prepared, &state).unwrap();
        remove_fixture(&draft);
        assert!(state.db.get_current_provider(&app).unwrap().is_none());
        assert!(!home.path().join(".claude/settings.json").exists());
        let read = || state.db.get_provider_by_id(&id, &app).unwrap().unwrap();
        let check = |settings: &serde_json::Value| {
            let env = &settings["env"];
            assert_eq!(env["ANTHROPIC_MODEL"], "same-model");
            for key in [
                "ANTHROPIC_DEFAULT_SONNET_MODEL",
                "ANTHROPIC_DEFAULT_OPUS_MODEL",
                "ANTHROPIC_DEFAULT_HAIKU_MODEL",
                "ANTHROPIC_DEFAULT_FABLE_MODEL",
                "CLAUDE_CODE_SUBAGENT_MODEL",
            ] {
                assert!(env.get(key).is_none(), "unexpected {key}: {env}");
            }
        };
        let mut provider = read();
        check(&provider.settings_config);
        let (mapped, _, _) = crate::proxy::model_mapper::apply_model_mapping(
            serde_json::json!({"model": "claude-sonnet-5"}),
            &provider,
        );
        assert_eq!(mapped["model"], "same-model");
        // Round-trip the wire shape used when saving an edited provider.
        provider = serde_json::from_value(serde_json::to_value(provider).unwrap()).unwrap();
        provider.name = "edited".into();
        use crate::services::provider::{EditorSave, ProviderService};
        let view =
            ProviderService::editor_view(&state, app.clone(), &provider.settings_config, None)
                .unwrap();
        check(&view.settings);
        provider.settings_config = view.settings.clone();
        ProviderService::update_from_editor(
            &state,
            app.clone(),
            Some(&id),
            provider,
            Some(EditorSave {
                base: view.settings,
                draft: None,
                on_conflict: Default::default(),
            }),
        )
        .unwrap();
        check(&read().settings_config);
        crate::services::ProviderService::switch(&state, app.clone(), &id).unwrap();
        check(&read().settings_config);
        let live: serde_json::Value =
            crate::config::read_json_file(&crate::config::get_claude_settings_path()).unwrap();
        check(&live);
    }

    #[test]
    #[serial_test::serial]
    fn desktop_direct_keeps_only_the_draft_model_route() {
        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        let app = AppType::ClaudeDesktop;
        let model = "claude-sonnet-5";
        let draft = fixture_draft(&[Anthropic], model, "fixture-key");
        let prepared = prepare_draft("fixture-token", &draft, app.as_str()).unwrap();
        let id = save_prepared("fixture-token", &draft, app.as_str(), prepared, &state).unwrap();
        remove_fixture(&draft);
        let provider = state.db.get_provider_by_id(&id, &app).unwrap().unwrap();
        let meta = provider.meta.unwrap();
        assert_eq!(
            meta.claude_desktop_mode,
            Some(crate::provider::ClaudeDesktopMode::Direct)
        );
        assert_eq!(meta.claude_desktop_model_routes.len(), 1);
        assert_eq!(meta.claude_desktop_model_routes[model].model, model);
    }

    #[test]
    #[serial_test::serial]
    fn openai_draft_saves_native_codex_responses_and_keeps_chat_for_claude() {
        use crate::proxy::providers::{
            should_convert_codex_responses_to_chat, CodexAdapter, ProviderAdapter,
        };

        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        let draft = fixture_draft(group_formats(" OpenAI "), "same-model", "fixture-key");
        let save = |app: &AppType| {
            let provider = prepare_draft("fixture-token", &draft, app.as_str())?;
            save_prepared("fixture-token", &draft, app.as_str(), provider, &state)
        };
        let mut codex_provider = prepare_draft("fixture-token", &draft, "codex").unwrap();
        codex_provider.name = "编辑后的名称".into();
        let codex_id =
            save_prepared("fixture-token", &draft, "codex", codex_provider, &state).unwrap();
        let claude_id = save(&AppType::Claude).unwrap();
        let grok_id = save(&AppType::GrokBuild).unwrap();
        assert_eq!(save(&AppType::Codex).unwrap(), codex_id);
        assert_eq!(save(&AppType::Claude).unwrap(), claude_id);
        assert_eq!(save(&AppType::GrokBuild).unwrap(), grok_id);
        assert!(save(&AppType::Gemini).is_err());
        remove_fixture(&draft);
        let grok = state
            .db
            .get_provider_by_id(&grok_id, &AppType::GrokBuild)
            .unwrap()
            .unwrap();
        assert_eq!(
            grok.meta.unwrap().api_format.as_deref(),
            Some("openai_responses")
        );

        let codex = state.db.get_all_providers(&AppType::Codex).unwrap();
        let claude = state.db.get_all_providers(&AppType::Claude).unwrap();
        assert_eq!((codex.len(), claude.len()), (1, 1));
        let codex = &codex[&codex_id];
        let claude = &claude[&claude_id];
        assert_eq!(
            codex.meta.as_ref().unwrap().api_format.as_deref(),
            Some("openai_responses")
        );
        assert_eq!(
            claude.meta.as_ref().unwrap().api_format.as_deref(),
            Some("openai_chat")
        );
        assert_eq!(codex.name, "编辑后的名称");
        assert_eq!(
            codex.settings_config["auth"]["OPENAI_API_KEY"],
            "fixture-key"
        );
        assert_eq!(
            claude.settings_config["env"]["ANTHROPIC_AUTH_TOKEN"],
            "fixture-key"
        );
        assert_eq!(
            claude.settings_config["env"]["ANTHROPIC_MODEL"],
            "same-model"
        );
        assert_eq!(
            claude.settings_config["env"]["ANTHROPIC_BASE_URL"],
            "https://v2.muxueai.pro/v1"
        );

        let config: toml::Value =
            toml::from_str(codex.settings_config["config"].as_str().unwrap()).unwrap();
        assert_eq!(config["model"].as_str(), Some("same-model"));
        let config_provider = &config["model_providers"]["custom"];
        assert_eq!(config_provider["wire_api"].as_str(), Some("responses"));
        assert_eq!(
            config_provider["base_url"].as_str(),
            Some("https://v2.muxueai.pro/v1")
        );
        assert!(config.get("model_catalog_json").is_none());
        assert!(codex.settings_config.get("modelCatalog").is_none());
        let adapter = CodexAdapter::new();
        let base = adapter.extract_base_url(codex).unwrap();
        for path in ["/responses", "/v1/responses"] {
            assert!(!should_convert_codex_responses_to_chat(codex, path));
            assert_eq!(
                adapter.build_url(&base, path),
                "https://v2.muxueai.pro/v1/responses"
            );
        }
        for app in [AppType::Codex, AppType::Claude] {
            assert!(state.db.get_current_provider(&app).unwrap().is_none());
        }
    }

    #[test]
    #[serial_test::serial]
    fn desktop_draft_persists_one_publishable_route_for_non_claude_model() {
        use crate::claude_desktop_config::{
            is_claude_safe_model_id, map_proxy_request_model, proxy_model_routes, validate_provider,
        };

        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        for platform in ["anthropic", "openai"] {
            let draft = fixture_draft(group_formats(platform), "same-model", "fixture-key");
            let app = AppType::ClaudeDesktop;
            assert!(draft_candidates("fixture-token", &draft)
                .unwrap()
                .iter()
                .any(|candidate| candidate.id == app.as_str() && candidate.requires_proxy));
            let provider = prepare_draft("fixture-token", &draft, app.as_str()).unwrap();
            let id =
                save_prepared("fixture-token", &draft, app.as_str(), provider, &state).unwrap();
            remove_fixture(&draft);
            let provider = state.db.get_provider_by_id(&id, &app).unwrap().unwrap();
            validate_provider(&provider).unwrap();
            let meta = provider.meta.as_ref().unwrap();
            assert_eq!(
                meta.claude_desktop_mode,
                Some(crate::provider::ClaudeDesktopMode::Proxy)
            );
            let routes = &meta.claude_desktop_model_routes;
            assert_eq!(routes.len(), 1);
            assert_eq!(routes["same-model"].model, "same-model");
            assert_eq!(
                routes["same-model"].label_override.as_deref(),
                Some("same-model")
            );
            let published = proxy_model_routes(&provider).unwrap();
            assert_eq!(published.len(), 1);
            let route = &published[0];
            assert!(is_claude_safe_model_id(&route.route_id));
            assert_eq!(route.label_override.as_deref(), Some("same-model"));
            let mapped =
                map_proxy_request_model(serde_json::json!({"model": route.route_id}), &provider)
                    .unwrap();
            assert_eq!(mapped["model"], "same-model");
            assert!(state.db.get_current_provider(&app).unwrap().is_none());
        }
    }

    #[test]
    #[serial_test::serial]
    fn same_name_drafts_remain_distinct_and_inactive() {
        let home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        let mut entries = Vec::new();
        for key in ["first-fixture", "second-fixture"].repeat(8) {
            let draft = fixture_draft(&[Anthropic], "same-model", key);
            let provider = prepare_draft("fixture-token", &draft, "claude").unwrap();
            let id =
                save_prepared("fixture-token", &draft, "claude", provider.clone(), &state).unwrap();
            assert_eq!(
                save_prepared("fixture-token", &draft, "claude", provider, &state).unwrap(),
                id
            );
            remove_fixture(&draft);
            entries.push((id, key));
        }
        let rows = state.db.get_all_providers(&AppType::Claude).unwrap();
        assert_eq!(rows.len(), entries.len());
        for (id, key) in entries {
            let env = &rows[&id].settings_config["env"];
            for key in [
                "ANTHROPIC_DEFAULT_HAIKU_MODEL",
                "ANTHROPIC_DEFAULT_OPUS_MODEL",
                "ANTHROPIC_DEFAULT_SONNET_MODEL",
            ] {
                assert!(env.get(key).is_none(), "unexpected {key}");
            }
            assert_eq!(
                rows[&id].settings_config["env"]["ANTHROPIC_AUTH_TOKEN"],
                key
            );
        }
        assert!(state
            .db
            .get_current_provider(&AppType::Claude)
            .unwrap()
            .is_none());
        assert!(!home.path().join(".claude/settings.json").exists());
    }

    #[test]
    #[serial_test::serial]
    fn saved_draft_uses_client_protocol_endpoint() {
        let _home = crate::test_support::TestHome::new();
        let state = AppState::new(std::sync::Arc::new(crate::Database::memory().unwrap()));
        for (app, platform, pointer, endpoint) in [
            (
                AppType::Claude,
                "anthropic",
                "/env/ANTHROPIC_BASE_URL",
                "https://v2.muxueai.pro",
            ),
            (
                AppType::OpenCode,
                "anthropic",
                "/options/baseURL",
                "https://v2.muxueai.pro/v1",
            ),
            (
                AppType::OpenCode,
                "openai_chat",
                "/options/baseURL",
                "https://v2.muxueai.pro/v1",
            ),
            (
                AppType::WorkBuddy,
                "openai_chat",
                "/url",
                "https://v2.muxueai.pro/v1/chat/completions",
            ),
        ] {
            let draft = fixture_draft(group_formats(platform), "same-model", "fixture-key");
            let provider = prepare_draft("fixture-token", &draft, app.as_str()).unwrap();
            let id =
                save_prepared("fixture-token", &draft, app.as_str(), provider, &state).unwrap();
            remove_fixture(&draft);
            let rows = state.db.get_all_providers(&app).unwrap();
            assert_eq!(
                rows[&id]
                    .settings_config
                    .pointer(pointer)
                    .and_then(|v| v.as_str()),
                Some(endpoint)
            );
        }
    }

    #[test]
    fn account_profile_keeps_zero_values_and_ignores_credentials() {
        let profile: MuxueProfile = serde_json::from_value(serde_json::json!({
            "username": "demo",
            "balance": 0,
            "concurrency": 0,
            "created_at": "2026-10-01T00:00:00Z",
            "access_token": "must-not-be-returned"
        }))
        .unwrap();
        let value = serde_json::to_value(profile).unwrap();
        assert_eq!(value["balance"].as_f64(), Some(0.0));
        assert_eq!(value["concurrency"], 0);
        assert_eq!(value["createdAt"], "2026-10-01T00:00:00Z");
        assert!(value.get("access_token").is_none());
    }

    #[test]
    fn muxue_store_uses_a_distinct_keychain_entry() {
        let agy = SystemKeychain::agy();
        let muxue = SystemKeychain::muxue();
        assert_ne!((agy.service, agy.account), (muxue.service, muxue.account));
        assert_eq!(MuxueLoginStore::login_url(), "https://v2.muxueai.pro/login");
    }
}
