use std::{future::Future, time::Duration};

use crate::discord::ids::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker},
};

use crate::{
    AppError, DiscordClient,
    discord::{AppEvent, MessageHistoryAfterMode, MessageHistoryLoadTarget, MessageSearchQuery},
    logging,
};

const MESSAGE_HISTORY_LIMIT: u16 = 50;
const THREAD_PREVIEW_LIMIT: u16 = 1;
const INBOX_CHANNEL_HISTORY_LIMIT: u16 = 5;
// Catch-up runs right after a reconnect, often before the network is back
// after sleep, and nothing re-requests it: one failure loses missed messages.
const CATCH_UP_RETRY_DELAYS: [Duration; 4] = [
    Duration::from_secs(2),
    Duration::from_secs(5),
    Duration::from_secs(10),
    Duration::from_secs(20),
];

pub(super) async fn load_history(
    client: DiscordClient,
    channel_id: Id<ChannelMarker>,
    before: Option<Id<MessageMarker>>,
) {
    if let Some(before) = before
        && !client.begin_older_message_history_request(channel_id, before)
    {
        return;
    }
    let endpoint = format_message_history_endpoint(channel_id, before, MESSAGE_HISTORY_LIMIT);
    match client
        .load_message_history(channel_id, before, MESSAGE_HISTORY_LIMIT)
        .await
    {
        Ok(messages) => {
            client
                .publish_event(AppEvent::MessageHistoryLoaded {
                    channel_id,
                    before,
                    messages,
                })
                .await;
        }
        Err(error) => {
            let message = format!("load message history failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_message_history channel_id={} before={} limit={} endpoint=\"{endpoint}\" {message}; detail={detail}",
                    channel_id.get(),
                    before.map(|id| id.get()).unwrap_or_default(),
                    MESSAGE_HISTORY_LIMIT,
                ),
            );
            publish_message_history_load_failed(
                &client,
                channel_id,
                before
                    .map(|before| MessageHistoryLoadTarget::Older { before })
                    .unwrap_or(MessageHistoryLoadTarget::Latest),
                message,
            )
            .await;
        }
    }
}

pub(super) async fn refresh_history(client: DiscordClient, channel_id: Id<ChannelMarker>) {
    let endpoint = format_message_history_endpoint(channel_id, None, MESSAGE_HISTORY_LIMIT);
    match client
        .load_message_history(channel_id, None, MESSAGE_HISTORY_LIMIT)
        .await
    {
        Ok(messages) => {
            client
                .publish_event(AppEvent::MessageHistoryRefreshed {
                    channel_id,
                    messages,
                })
                .await;
        }
        Err(error) => {
            let message = format!("refresh message history failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=refresh_message_history channel_id={} limit={} endpoint=\"{endpoint}\" {message}; detail={detail}",
                    channel_id.get(),
                    MESSAGE_HISTORY_LIMIT,
                ),
            );
            publish_message_history_load_failed(
                &client,
                channel_id,
                MessageHistoryLoadTarget::Latest,
                message,
            )
            .await;
        }
    }
}

pub(super) async fn load_history_after(
    client: DiscordClient,
    channel_id: Id<ChannelMarker>,
    after: Id<MessageMarker>,
    mode: MessageHistoryAfterMode,
) {
    if !client.begin_message_history_after_request(channel_id, after, mode) {
        return;
    }
    let (operation, failure_prefix) = match mode {
        MessageHistoryAfterMode::GapFill => {
            ("load_message_history_after", "load message history failed")
        }
        MessageHistoryAfterMode::CatchUp => (
            "catch_up_message_history_after",
            "catch up message history failed",
        ),
    };
    let endpoint =
        format_message_history_anchor_endpoint(channel_id, "after", after, MESSAGE_HISTORY_LIMIT);
    let retry_delays: &[Duration] = match mode {
        MessageHistoryAfterMode::GapFill => &[],
        MessageHistoryAfterMode::CatchUp => &CATCH_UP_RETRY_DELAYS,
    };
    let result = retry_transport_failures(
        retry_delays,
        || client.load_message_history_after(channel_id, after, MESSAGE_HISTORY_LIMIT),
        || !client.is_session_closed(),
        |error, delay| {
            logging::error(
                "history",
                format!(
                    "op={operation} channel_id={} after={} retrying in {}s: {error}",
                    channel_id.get(),
                    after.get(),
                    delay.as_secs(),
                ),
            );
        },
    )
    .await;
    match result {
        Ok(messages) => {
            let has_more = messages.len() >= usize::from(MESSAGE_HISTORY_LIMIT);
            client
                .publish_event(AppEvent::MessageHistoryAfterLoaded {
                    channel_id,
                    after,
                    messages,
                    has_more,
                    mode,
                })
                .await;
        }
        Err(error) => {
            let message = format!("{failure_prefix}: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op={operation} channel_id={} after={} limit={} endpoint=\"{endpoint}\" {message}; detail={detail}",
                    channel_id.get(),
                    after.get(),
                    MESSAGE_HISTORY_LIMIT,
                ),
            );
            publish_message_history_load_failed(
                &client,
                channel_id,
                MessageHistoryLoadTarget::Newer { after },
                message,
            )
            .await;
        }
    }
}

/// Runs `request`, retrying after each of `delays` while it fails with
/// `AppError::DiscordTransport` and `still_wanted` holds. Any other outcome is
/// returned at once.
async fn retry_transport_failures<T, F, Fut>(
    delays: &[Duration],
    mut request: F,
    still_wanted: impl Fn() -> bool,
    mut on_retry: impl FnMut(&str, Duration),
) -> crate::Result<T>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = crate::Result<T>>,
{
    let mut result = request().await;
    for &delay in delays {
        let Err(AppError::DiscordTransport(error)) = &result else {
            break;
        };
        on_retry(error, delay);
        tokio::time::sleep(delay).await;
        if !still_wanted() {
            break;
        }
        result = request().await;
    }
    result
}

pub(super) async fn load_history_around(
    client: DiscordClient,
    channel_id: Id<ChannelMarker>,
    message_id: Id<MessageMarker>,
) {
    let endpoint = format_message_history_anchor_endpoint(
        channel_id,
        "around",
        message_id,
        MESSAGE_HISTORY_LIMIT,
    );
    match client
        .load_message_history_around(channel_id, message_id, MESSAGE_HISTORY_LIMIT)
        .await
    {
        Ok(messages) => {
            client
                .publish_event(AppEvent::MessageHistoryAroundLoaded {
                    channel_id,
                    message_id,
                    messages,
                })
                .await;
        }
        Err(error) => {
            let message = format!("load message history failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_message_history_around channel_id={} message_id={} limit={} endpoint=\"{endpoint}\" {message}; detail={detail}",
                    channel_id.get(),
                    message_id.get(),
                    MESSAGE_HISTORY_LIMIT,
                ),
            );
            publish_message_history_load_failed(
                &client,
                channel_id,
                MessageHistoryLoadTarget::Around { message_id },
                message,
            )
            .await;
        }
    }
}

pub(super) async fn load_thread_preview(
    client: DiscordClient,
    channel_id: Id<ChannelMarker>,
    message_id: Id<MessageMarker>,
) {
    match client
        .load_message_history(channel_id, None, THREAD_PREVIEW_LIMIT)
        .await
    {
        Ok(messages) => {
            if let Some(message) = messages
                .into_iter()
                .next()
                .filter(|message| message.message_id == message_id)
            {
                client
                    .publish_event(AppEvent::ThreadPreviewLoaded {
                        channel_id,
                        message,
                    })
                    .await;
            } else {
                logging::error(
                    "history",
                    format!(
                        "load thread preview missing requested message: channel_id={} message_id={}",
                        channel_id.get(),
                        message_id.get(),
                    ),
                );
                client
                    .publish_event(AppEvent::ThreadPreviewLoadFailed {
                        channel_id,
                        message_id,
                    })
                    .await;
            }
        }
        Err(error) => {
            let message = format!("load thread preview failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_thread_preview channel_id={} message_id={} {message}; detail={detail}",
                    channel_id.get(),
                    message_id.get(),
                ),
            );
            client
                .publish_event(AppEvent::ThreadPreviewLoadFailed {
                    channel_id,
                    message_id,
                })
                .await;
        }
    }
}

pub(super) async fn load_forum_post_data(
    client: DiscordClient,
    guild_id: Id<GuildMarker>,
    channel_id: Id<ChannelMarker>,
    thread_ids: Vec<Id<ChannelMarker>>,
) {
    match client
        .load_forum_post_data(guild_id, channel_id, &thread_ids)
        .await
    {
        Ok(posts) => {
            client
                .publish_event(AppEvent::ForumPostDataLoaded {
                    channel_id,
                    requested_thread_ids: thread_ids,
                    posts,
                })
                .await;
        }
        Err(error) => {
            let message = format!("load forum post data failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_forum_post_data guild_id={} channel_id={} thread_count={} {message}; detail={detail}",
                    guild_id.get(),
                    channel_id.get(),
                    thread_ids.len(),
                ),
            );
            client
                .publish_event(AppEvent::ForumPostDataLoadFailed {
                    channel_id,
                    thread_ids,
                    message,
                })
                .await;
        }
    }
}

pub(super) async fn load_archived_threads(
    client: DiscordClient,
    guild_id: Id<GuildMarker>,
    channel_id: Id<ChannelMarker>,
    before: Option<String>,
) {
    match client
        .load_public_archived_threads(guild_id, channel_id, before.as_deref())
        .await
    {
        Ok(page) => {
            client
                .publish_event(AppEvent::ArchivedThreadsLoaded {
                    guild_id,
                    channel_id,
                    before,
                    page,
                })
                .await;
        }
        Err(error) => {
            let message = format!("load archived threads failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_archived_threads guild_id={} channel_id={} before={:?} {message}; detail={detail}",
                    guild_id.get(),
                    channel_id.get(),
                    before,
                ),
            );
            client
                .publish_event(AppEvent::ArchivedThreadsLoadFailed {
                    guild_id,
                    channel_id,
                    before,
                    message,
                })
                .await;
        }
    }
}

pub(super) async fn search_messages(
    client: DiscordClient,
    request_id: u64,
    query: MessageSearchQuery,
) {
    match client.search_messages(query.clone()).await {
        Ok(page) => {
            client
                .publish_event(AppEvent::MessageSearchLoaded { request_id, page })
                .await;
        }
        Err(error) => {
            let message = format!("message search failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "search",
                format!(
                    "op=message_search offset={} {message}; detail={detail}",
                    query.offset,
                ),
            );
            client
                .publish_event(AppEvent::MessageSearchLoadFailed {
                    request_id,
                    query,
                    message,
                })
                .await;
        }
    }
}

pub(super) async fn load_inbox_channel_history(
    client: DiscordClient,
    channel_id: Id<ChannelMarker>,
    request_id: u64,
) {
    let endpoint = format_message_history_endpoint(channel_id, None, INBOX_CHANNEL_HISTORY_LIMIT);
    match client
        .load_message_history(channel_id, None, INBOX_CHANNEL_HISTORY_LIMIT)
        .await
    {
        Ok(messages) => {
            client
                .publish_event(AppEvent::InboxChannelMessagesLoaded {
                    request_id,
                    channel_id,
                    messages,
                })
                .await;
        }
        Err(error) => {
            let message = format!("load inbox channel history failed: {error}");
            let detail = error.log_detail();
            logging::error(
                "history",
                format!(
                    "op=load_inbox_channel_history channel_id={} limit={INBOX_CHANNEL_HISTORY_LIMIT} endpoint=\"{endpoint}\" {message}; detail={detail}",
                    channel_id.get(),
                ),
            );
            client
                .publish_event(AppEvent::InboxChannelMessagesLoadFailed {
                    request_id,
                    channel_id,
                })
                .await;
        }
    }
}

async fn publish_message_history_load_failed(
    client: &DiscordClient,
    channel_id: Id<ChannelMarker>,
    target: MessageHistoryLoadTarget,
    message: String,
) {
    client
        .publish_event(AppEvent::MessageHistoryLoadFailed {
            channel_id,
            target,
            message,
        })
        .await;
}

/// Builds the Discord REST endpoint string for a message-history request so
/// debug logs name exactly what was attempted, e.g.
/// `GET /channels/123/messages?limit=50&before=789`.
fn format_message_history_endpoint(
    channel_id: Id<ChannelMarker>,
    before: Option<Id<MessageMarker>>,
    limit: u16,
) -> String {
    match before {
        Some(message_id) => format!(
            "GET /channels/{}/messages?limit={limit}&before={}",
            channel_id.get(),
            message_id.get(),
        ),
        None => format!("GET /channels/{}/messages?limit={limit}", channel_id.get(),),
    }
}

fn format_message_history_anchor_endpoint(
    channel_id: Id<ChannelMarker>,
    anchor_name: &str,
    message_id: Id<MessageMarker>,
    limit: u16,
) -> String {
    format!(
        "GET /channels/{}/messages?limit={limit}&{anchor_name}={}",
        channel_id.get(),
        message_id.get(),
    )
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    const NO_WAIT: [Duration; 4] = [Duration::ZERO; 4];

    fn transport_error() -> AppError {
        AppError::DiscordTransport("error sending request".to_owned())
    }

    #[tokio::test]
    async fn transport_failures_are_retried_until_the_request_succeeds() {
        let attempts = Cell::new(0);
        let mut retries = Vec::new();

        let result = retry_transport_failures(
            &NO_WAIT,
            || {
                attempts.set(attempts.get() + 1);
                let attempt = attempts.get();
                async move {
                    if attempt < 3 {
                        Err(transport_error())
                    } else {
                        Ok(attempt)
                    }
                }
            },
            || true,
            |error, delay| retries.push((error.to_owned(), delay)),
        )
        .await;

        assert_eq!(result.expect("third attempt succeeds"), 3);
        assert_eq!(retries.len(), 2);
        assert_eq!(retries[0].0, "error sending request");
    }

    #[tokio::test]
    async fn http_failures_are_not_retried() {
        let attempts = Cell::new(0);

        let result: crate::Result<()> = retry_transport_failures(
            &NO_WAIT,
            || {
                attempts.set(attempts.get() + 1);
                async { Err(AppError::DiscordRequest("404 Not Found".to_owned())) }
            },
            || true,
            |_, _| panic!("HTTP failures must not be retried"),
        )
        .await;

        assert!(matches!(result, Err(AppError::DiscordRequest(_))));
        assert_eq!(attempts.get(), 1);
    }

    #[tokio::test]
    async fn retries_stop_after_the_last_delay() {
        let attempts = Cell::new(0);

        let result: crate::Result<()> = retry_transport_failures(
            &NO_WAIT,
            || {
                attempts.set(attempts.get() + 1);
                async { Err(transport_error()) }
            },
            || true,
            |_, _| {},
        )
        .await;

        assert!(matches!(result, Err(AppError::DiscordTransport(_))));
        assert_eq!(attempts.get(), NO_WAIT.len() + 1);
    }

    #[tokio::test]
    async fn retries_stop_once_the_session_is_gone() {
        let attempts = Cell::new(0);

        let result: crate::Result<()> = retry_transport_failures(
            &NO_WAIT,
            || {
                attempts.set(attempts.get() + 1);
                async { Err(transport_error()) }
            },
            || false,
            |_, _| {},
        )
        .await;

        assert!(matches!(result, Err(AppError::DiscordTransport(_))));
        assert_eq!(attempts.get(), 1);
    }

    #[tokio::test]
    async fn no_delays_means_a_single_attempt() {
        let attempts = Cell::new(0);

        let result: crate::Result<()> = retry_transport_failures(
            &[],
            || {
                attempts.set(attempts.get() + 1);
                async { Err(transport_error()) }
            },
            || true,
            |_, _| panic!("gap-fill requests must not be retried"),
        )
        .await;

        assert!(result.is_err());
        assert_eq!(attempts.get(), 1);
    }

    #[test]
    fn history_endpoints_name_the_anchor_that_was_requested() {
        let channel_id = Id::new(123);
        let message_id = Id::new(789);

        assert_eq!(
            format_message_history_endpoint(channel_id, None, 50),
            "GET /channels/123/messages?limit=50"
        );
        assert_eq!(
            format_message_history_endpoint(channel_id, Some(message_id), 50),
            "GET /channels/123/messages?limit=50&before=789"
        );
        assert_eq!(
            format_message_history_anchor_endpoint(channel_id, "after", message_id, 25),
            "GET /channels/123/messages?limit=25&after=789"
        );
        assert_eq!(
            format_message_history_anchor_endpoint(channel_id, "around", message_id, 25),
            "GET /channels/123/messages?limit=25&around=789"
        );
    }
}
