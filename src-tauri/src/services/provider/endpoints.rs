//! Custom endpoints management
//!
//! Handles CRUD operations for provider custom endpoints.

use crate::app_config::AppType;
use crate::error::AppError;
use crate::settings::CustomEndpoint;
use crate::store::AppState;

/// Get custom endpoints list for a provider
pub fn get_custom_endpoints(
    state: &AppState,
    app_type: AppType,
    provider_id: &str,
) -> Result<Vec<CustomEndpoint>, AppError> {
    let providers = state.db.get_provider_rows(&app_type)?;
    let Some(provider) = providers.get(provider_id)? else {
        return Ok(vec![]);
    };
    let Some(meta) = provider.meta.as_ref() else {
        return Ok(vec![]);
    };
    if meta.custom_endpoints.is_empty() {
        return Ok(vec![]);
    }

    let mut result: Vec<_> = meta.custom_endpoints.values().cloned().collect();
    result.sort_by_key(|ep| std::cmp::Reverse(ep.added_at));
    Ok(result)
}

/// Add a custom endpoint to a provider
pub fn add_custom_endpoint(
    state: &AppState,
    app_type: AppType,
    provider_id: &str,
    url: String,
) -> Result<(), AppError> {
    let normalized = url.trim().trim_end_matches('/').to_string();
    if normalized.is_empty() {
        return Err(AppError::localized(
            "provider.endpoint.url_required",
            "URL 不能为空",
            "URL cannot be empty",
        ));
    }

    if state
        .db
        .get_provider_by_id(provider_id, &app_type)?
        .is_some_and(|provider| {
            provider
                .meta
                .as_ref()
                .and_then(|meta| meta.muxue_endpoint.as_deref())
                .is_some()
        })
    {
        return Err(AppError::InvalidInput(
            "沐雪渠道不支持添加备用请求地址".into(),
        ));
    }
    state
        .db
        .add_custom_endpoint(&app_type, provider_id, &normalized)?;
    Ok(())
}

/// Remove a custom endpoint from a provider
pub fn remove_custom_endpoint(
    state: &AppState,
    app_type: AppType,
    provider_id: &str,
    url: String,
) -> Result<(), AppError> {
    let normalized = url.trim().trim_end_matches('/').to_string();
    if state
        .db
        .get_provider_by_id(provider_id, &app_type)?
        .is_some_and(|provider| {
            provider
                .meta
                .as_ref()
                .and_then(|meta| meta.muxue_endpoint.as_deref())
                .is_some()
        })
    {
        return Err(AppError::InvalidInput(
            "沐雪渠道不支持修改备用请求地址".into(),
        ));
    }
    state
        .db
        .remove_custom_endpoint(&app_type, provider_id, &normalized)?;
    Ok(())
}
