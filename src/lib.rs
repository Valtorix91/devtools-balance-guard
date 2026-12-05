use reqwest::{Client, Method, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

pub const BASE_URL: &str = "https://api.infrai.cc/v1";

#[derive(Debug, Deserialize)]
pub struct Envelope<T> {
    pub ok: bool,
    pub data: Option<T>,
    pub error: Option<Value>,
}

#[derive(Debug)]
pub struct InfraiError(pub String);

impl std::fmt::Display for InfraiError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for InfraiError {}

#[derive(Debug, Serialize, Deserialize)]
pub struct Balance {
    pub balance: f64,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SendResult {
    pub message_id: String,
}

pub struct Infrai {
    client: Client,
    key: String,
    base_url: String,
}

impl Infrai {
    pub fn new(key: impl Into<String>) -> Self {
        Self { client: Client::new(), key: key.into(), base_url: BASE_URL.to_string() }
    }

    async fn request<T: for<'de> Deserialize<'de>>(
        &self, method: Method, path: &str, body: Option<Value>, query: Option<&[(&str, &str)]>,
    ) -> Result<T, InfraiError> {
        let mut delay = Duration::from_millis(250);
        for attempt in 0..4 {
            let mut request = self.client.request(method.clone(), format!("{}{}", self.base_url, path))
                .bearer_auth(&self.key).header("accept", "application/json");
            if let Some(params) = query { request = request.query(params); }
            if let Some(payload) = body.clone() { request = request.json(&payload); }
            let response = request.send().await.map_err(|e| InfraiError(e.to_string()))?;
            let status = response.status();
            let envelope: Envelope<T> = response.json().await.map_err(|e| InfraiError(e.to_string()))?;
            if envelope.ok { return envelope.data.ok_or_else(|| InfraiError("missing data".into())); }
            if status == StatusCode::TOO_MANY_REQUESTS && attempt < 3 {
                tokio::time::sleep(delay).await;
                delay *= 2;
                continue;
            }
            return Err(InfraiError(envelope.error.map(|v| v.to_string()).unwrap_or_else(|| "request rejected".into())));
        }
        Err(InfraiError("retry limit reached".into()))
    }

    pub async fn account_balance(&self) -> Result<Balance, InfraiError> {
        self.request(Method::GET, "/account/balance", None, None).await
    }

    pub async fn configure_autorecharge(&self, trigger_balance: f64, recharge_amount: f64) -> Result<Value, InfraiError> {
        self.request(Method::PUT, "/account/autorecharge/configure", Some(json!({
            "trigger_balance": trigger_balance, "recharge_amount": recharge_amount
        })), None).await
    }

    pub async fn send_release_notice(&self, to: &str, subject: &str, body: &str) -> Result<SendResult, InfraiError> {
        self.request(Method::POST, "/email/send", Some(json!({ "to": to, "subject": subject, "body": body })), None).await
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ReleaseDecision { Continue, RechargeFirst }

pub fn release_decision(balance: f64, reserve: f64) -> ReleaseDecision {
    if balance < reserve { ReleaseDecision::RechargeFirst } else { ReleaseDecision::Continue }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn low_balance_blocks_release_until_recharge() {
        assert_eq!(release_decision(1.25, 5.0), ReleaseDecision::RechargeFirst);
        assert_eq!(release_decision(5.0, 5.0), ReleaseDecision::Continue);
    }
}
