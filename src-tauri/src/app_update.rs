//! 应用更新检查：读取自建更新服务的 `latest.json`，判断是否有新版本。
//!
//! 更新产物（安装包）由用户到下载页手动下载安装，本模块只负责「有没有新版本」，
//! 不下载、不验签、不安装。

use serde::{Deserialize, Serialize};

/// 自建更新服务的最新版本清单地址。
const MANIFEST_URL: &str = "https://upswitch.muxueai.pro/latest.json";

/// 请求更新服务的超时。
const REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// 返回给前端的更新信息。
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AppUpdateInfo {
    pub version: String,
    pub notes: Option<String>,
    /// 下载页地址（网盘），由用户在浏览器里打开。
    pub url: String,
}

/// 更新服务返回的清单结构。
#[derive(Debug, Deserialize)]
struct Manifest {
    version: String,
    #[serde(default)]
    notes: Option<String>,
    url: String,
}

/// 便携版：可执行文件旁边有 `portable.ini`。便携版没有安装器，直接去下载页手动换。
pub fn is_portable() -> bool {
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join("portable.ini").is_file()))
        .unwrap_or(false)
}

/// 拉取最新版本清单并和当前版本比较：有新版本返回信息，否则返回 `None`。
pub async fn check_latest(current: &str) -> Result<Option<AppUpdateInfo>, String> {
    let manifest: Manifest = reqwest::Client::new()
        .get(MANIFEST_URL)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await
        .map_err(|e| format!("请求更新服务失败: {e}"))?
        .error_for_status()
        .map_err(|e| format!("更新服务返回异常: {e}"))?
        .json()
        .await
        .map_err(|e| format!("解析更新清单失败: {e}"))?;

    if !is_newer(&manifest.version, current) {
        return Ok(None);
    }
    Ok(Some(AppUpdateInfo {
        version: manifest.version,
        notes: manifest.notes,
        url: manifest.url,
    }))
}

/// `latest` 是否比 `current` 新。
fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest.cmp_precedence(&current).is_gt(),
        _ => false,
    }
}

/// 兼容 `v` 前缀及省略次版本号或修订号的写法，保留预发布和构建后缀。
fn parse_version(raw: &str) -> Option<semver::Version> {
    let raw = raw.trim().trim_start_matches('v');
    let (core, suffix) = raw.split_at(raw.find(['-', '+']).unwrap_or(raw.len()));
    match core.split('.').count() {
        1 => semver::Version::parse(&format!("{core}.0.0{suffix}")),
        2 => semver::Version::parse(&format!("{core}.0{suffix}")),
        _ => semver::Version::parse(raw),
    }
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_comparison_handles_common_forms() {
        assert!(is_newer("4.0.47", "4.0.46"));
        assert!(is_newer("v4.1.0", "4.0.47"));
        assert!(is_newer("4.1", "4.0.9"));
        assert!(is_newer("5.0.0", "4.9.9"));
        assert!(is_newer("4.1.0", "4.1.0-beta.1"));
        assert!(!is_newer("4.1.0-beta.1", "4.1.0"));
        assert!(is_newer(" v4.1-beta.10 ", "4.1.0-beta.2"));
        assert!(!is_newer("4.1.0+build.2", "4.1+build.1"));
        assert!(!is_newer("4.0.47", "4.0.47"));
        assert!(!is_newer("4.0.46", "4.0.47"));
        assert!(!is_newer("4.0.47", "v4.1.0"));
    }
}
