use anyhow::Result;
use serde::Deserialize;
use std::time::Duration;
use tracing::info;

use super::{ServiceUrls, get_client};

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub size: String,
    pub quant: String,
}

fn base_url() -> String {
    ServiceUrls::from_config()
        .modelhub
        .trim_end_matches('/')
        .to_string()
}

#[allow(dead_code)]
pub async fn list_models() -> Result<Vec<ModelEntry>> {
    let client = get_client();
    let url = format!("{}/v1/models", base_url());
    info!(url = %url, "Listing ModelHub models");
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(5))
        .send()
        .await?;
    let data: serde_json::Value = super::json_or_error(resp, "modelhub list_models").await?;
    let models: Vec<ModelEntry> = serde_json::from_value(data)?;
    Ok(models)
}

#[allow(dead_code)]
pub async fn search(name: &str) -> Result<Vec<ModelEntry>> {
    let client = get_client();
    let url = format!("{}/v1/models?q={}", base_url(), name);
    info!(url = %url, query = name, "Searching ModelHub");
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(5))
        .send()
        .await?;
    let data: serde_json::Value = super::json_or_error(resp, "modelhub search").await?;
    let models: Vec<ModelEntry> = serde_json::from_value(data)?;
    Ok(models)
}

pub async fn download_model(name: &str) -> Result<String> {
    super::validate_path_segment("model name", name)?;
    let client = get_client();
    let url = format!("{}/v1/models/{}/download", base_url(), name);
    info!(url = %url, model = name, "Requesting model download");
    let resp = client
        .post(&url)
        .timeout(Duration::from_secs(300))
        .send()
        .await?;

    if resp.status().is_success() {
        let body: serde_json::Value = resp.json().await?;
        let path = body["path"].as_str().unwrap_or("unknown").to_string();
        Ok(path)
    } else {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        anyhow::bail!("Download failed: HTTP {} — {}", status, body)
    }
}

pub async fn health_check() -> Result<bool> {
    let client = get_client();
    let url = format!("{}/v1/models", base_url());
    match client
        .get(&url)
        .timeout(Duration::from_secs(2))
        .send()
        .await
    {
        Ok(resp) => Ok(resp.status().is_success()),
        Err(_) => Ok(false),
    }
}

/// Query the Hub catalog for the entry marked `default: true`.
/// Returns `None` if the Hub is unreachable, the catalog is empty, or no
/// entry carries the default flag. Used by inference commands when no
/// model is explicitly specified (issue #60, fusion-models-hub#113).
pub async fn catalog_default_model() -> Option<String> {
    let client = get_client();
    let url = format!("{}/api/v1/catalog", base_url());
    let resp = client
        .get(&url)
        .timeout(Duration::from_secs(3))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let entries: serde_json::Value = resp.json().await.ok()?;
    let arr = entries.as_array()?;
    for entry in arr {
        if entry.get("default").and_then(|v| v.as_bool()) == Some(true)
            && let Some(name) = entry.get("name").and_then(|v| v.as_str())
        {
            info!(model = name, "Using Hub catalog default model");
            return Some(name.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_default_model_returns_none_when_unreachable() {
        // No Hub running on localhost:11444 in test environment.
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(catalog_default_model());
        // Must not panic; returns None when Hub is unreachable.
        assert!(result.is_none());
    }
}
