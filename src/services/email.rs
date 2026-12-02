#[derive(Clone)]
pub struct Mailer {
    api_key: String,
    from: String,
    debug: bool,
}

impl Mailer {
    pub fn new(api_key: String, from: String, debug: bool) -> Self {
        Self {
            api_key,
            from,
            debug,
        }
    }

    pub fn is_debug(&self) -> bool {
        self.debug || self.api_key.is_empty()
    }

#[allow(dead_code)]
    pub fn default_from(&self) -> &str {
        if self.from.is_empty() {
            "no-reply@localhost"
        } else {
            &self.from
        }
    }

    pub async fn send(
        &self,
        to: &[String],
        subject: &str,
        text: &str,
        from_override: Option<&str>,
    ) -> Result<(), String> {
        let from = if !self.from.is_empty() {
            self.from.clone()
        } else if let Some(value) = from_override.filter(|value| !value.is_empty()) {
            value.to_string()
        } else {
            "no-reply@localhost".to_string()
        };

        if self.is_debug() {
            tracing::info!(
                target: "mail",
                "to={} from={} subject={}\n{}",
                to.join(","),
                from,
                subject,
                text
            );
            return Ok(());
        }

        let response = reqwest::Client::new()
            .post("https://api.resend.com/emails")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&serde_json::json!({
                "from": from,
                "to": to,
                "subject": subject,
                "text": text,
            }))
            .send()
            .await
            .map_err(|error| format!("resend request failed: {error}"))?;

        if !response.status().is_success() {
            let status = response.status();
            let body = response.text().await.unwrap_or_default();
            return Err(format!("Resend request failed ({status}): {body}"));
        }
        Ok(())
    }
}