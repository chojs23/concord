use serde_json::Value;
use wreq::{Response, StatusCode};

use crate::{AppError, Result};

use super::{DiscordRest, discord_error_code};

const TOKEN_VALIDATION_LABEL: &str = "token validation";

impl DiscordRest {
    pub async fn validate_token_authentication(&self) -> Result<()> {
        let response = self
            .execute_authenticated(
                self.raw_http.get("https://discord.com/api/v9/users/@me"),
                TOKEN_VALIDATION_LABEL,
            )
            .await?;
        token_validation_result(response).await
    }
}

/// Only a 401 is Discord's verdict on the token, and callers delete a saved
/// token on that verdict. A 403 can come from Discord's edge blocking this
/// client (code 40333) before the token is checked, so it stays separate.
pub(super) async fn token_validation_result(response: Response) -> Result<()> {
    match response.status() {
        StatusCode::UNAUTHORIZED => Err(AppError::DiscordTokenRejected),
        StatusCode::FORBIDDEN => {
            let body = response.json::<Value>().await.ok();
            Err(AppError::DiscordTokenCheckForbidden {
                discord_code: body.as_ref().and_then(discord_error_code),
            })
        }
        _ => response.error_for_status().map(drop).map_err(|error| {
            AppError::DiscordRequest(format!("{TOKEN_VALIDATION_LABEL} failed: {error}"))
        }),
    }
}
