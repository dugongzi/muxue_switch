use crate::error::AppError;
use crate::services::agy_account::keychain::{AgyLoginStore, SystemKeychain};

const LOGIN_URL: &str = "https://v2.muxueai.pro/login";
const PROFILE_URL: &str = "https://v2.muxueai.pro/api/v1/auth/me";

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
    match body.code.as_i64().or_else(|| body.code.as_str()?.parse().ok()) {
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
        Self { keychain: SystemKeychain::muxue() }
    }

    pub fn is_logged_in(&self) -> Result<bool, AppError> {
        Ok(self.keychain.read()?.is_some())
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
