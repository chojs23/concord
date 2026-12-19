use std::{
    collections::HashMap,
    ops::{Deref, DerefMut},
};

use crate::discord::ids::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker, UserMarker},
};
use crate::discord::{
    ActionBlockReason, AppEvent, ApplicationCommandInfo, ChannelUnreadState, DiscordAction,
    DiscordSnapshot, DiscordState, GuildParticipationRestriction, MessageInfo, PremiumTier,
    SnapshotAreas, SnapshotRevision,
};

use super::message_viewport::MessageViewportAnchor;
use super::popups::ChannelActionMenuState;
use super::{ChannelPaneCursor, DashboardState, DesktopNotification, message_notification_body};

#[derive(Debug, Default)]
pub(super) struct DiscordUiState {
    pub(super) cache: DiscordState,
    /// Test-only stand-in for the state `DiscordClient` owns in production.
    /// Tests drive events through it so `push_event` reproduces the real
    /// apply -> snapshot -> restore path instead of writing `cache` directly.
    #[cfg(test)]
    pub(super) authoritative: DiscordState,
    #[cfg(test)]
    pub(super) authoritative_revision: SnapshotRevision,
    pub(super) current_user: Option<String>,
    pub(super) current_user_id: Option<Id<UserMarker>>,
    pub(super) application_commands: HashMap<Option<Id<GuildMarker>>, Vec<ApplicationCommandInfo>>,
    pub(super) current_user_premium_tier: Option<PremiumTier>,
    pub(super) update_available_version: Option<String>,
}

impl Deref for DiscordUiState {
    type Target = DiscordState;

    fn deref(&self) -> &Self::Target {
        &self.cache
    }
}

impl DerefMut for DiscordUiState {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.cache
    }
}

impl DashboardState {
    pub(super) fn discord_action_allowed_in_channel(
        &self,
        channel_id: Id<ChannelMarker>,
        action: DiscordAction,
    ) -> bool {
        self.discord_action_block_reason_in_channel(channel_id, action)
            .is_none()
    }

    pub(super) fn discord_action_block_reason_in_channel(
        &self,
        channel_id: Id<ChannelMarker>,
        action: DiscordAction,
    ) -> Option<String> {
        let channel = self.discord.cache.channel(channel_id)?;
        let reason = self
            .discord
            .cache
            .channel_action_decision(channel, action)
            .optimistic_ui_block_reason()?;
        Some(match reason {
            ActionBlockReason::ChannelDataUnavailable => "channel unavailable".to_owned(),
            ActionBlockReason::ThreadStateUnavailable => "thread state unavailable".to_owned(),
            ActionBlockReason::ThreadArchived => "thread archived".to_owned(),
            ActionBlockReason::PermissionDenied(permission) => {
                format!("{permission} required")
            }
            ActionBlockReason::PermissionDataUnavailable(_) => return None,
            ActionBlockReason::ParticipationRestricted(restriction) => {
                participation_restriction_label(restriction)
            }
            ActionBlockReason::ParticipationDataUnavailable(_) => {
                "verification status unknown".to_owned()
            }
            ActionBlockReason::MemberNotInVoice => "not in voice".to_owned(),
        })
    }

    pub(super) fn current_user_has_nitro(&self) -> bool {
        self.discord
            .current_user_premium_tier
            .is_some_and(PremiumTier::has_nitro)
    }

    pub fn restore_discord_snapshot(&mut self, discord: DiscordState) {
        self.restore_discord_snapshot_with(SnapshotAreas::all(), true, |state| {
            *state = discord;
        });
    }

    pub fn restore_discord_snapshot_areas(
        &mut self,
        snapshot: &DiscordSnapshot,
        previous_revision: SnapshotRevision,
    ) {
        let areas = snapshot.revision.changed_areas_since(previous_revision);
        let thread_card_catalog_changed = snapshot.thread_card_catalog_changed_from(&self.discord);
        self.restore_discord_snapshot_with(areas, thread_card_catalog_changed, |state| {
            state.restore_snapshot_areas(snapshot, previous_revision);
        });
    }

    fn restore_discord_snapshot_with(
        &mut self,
        areas: SnapshotAreas,
        thread_card_catalog_changed: bool,
        restore: impl FnOnce(&mut DiscordState),
    ) {
        let anchor = MessageViewportAnchor::capture(self);
        let channel_cursor = self.selected_channel_cursor();
        // Live permissions and destinations can reorder moderation actions.
        // Preserve the selected action rather than activating its replacement row.
        let participant_action = match self.popups.channel_action_menu() {
            Some(ChannelActionMenuState::ParticipantActions { selection, .. }) => {
                let items = self.selected_channel_action_items();
                items
                    .get(selection.selected_for_len(items.len()))
                    .map(|item| item.kind)
            }
            _ => None,
        };

        restore(&mut self.discord.cache);
        self.reconcile_pending_messages_with_cache();
        self.clear_message_row_content_metrics_cache();
        if thread_card_catalog_changed {
            // Presence, voice, and other navigation updates do not change the
            // thread catalog. Reusing it avoids sorting every forum post for
            // unrelated Gateway traffic.
            self.clear_thread_card_list_cache();
        }
        if areas.navigation {
            self.repair_navigation_after_discord_restore(channel_cursor);
        }
        if let Some(kind) = participant_action {
            let row = self
                .selected_channel_action_items()
                .iter()
                .position(|item| item.kind == kind);
            if let Some(row) = row {
                self.select_channel_action_row(row);
            } else {
                self.close_channel_action_menu();
            }
        }

        let in_message_view = self.message_pane_supports_auto_follow();
        let should_follow = anchor.was_following_cursor && in_message_view;
        let should_scroll = should_follow || (anchor.was_at_latest && in_message_view);
        if areas.message || areas.navigation {
            self.repair_message_after_discord_restore(
                anchor.selected_message_id,
                anchor.scroll_message_id,
                should_follow,
                should_scroll,
            );
        }
        self.close_composer_for_safety_lock();
        self.refresh_search_popup_after_member_cache_update();
    }

    fn repair_navigation_after_discord_restore(
        &mut self,
        channel_cursor: Option<ChannelPaneCursor>,
    ) {
        if let Some(user) = self.discord.current_user() {
            self.discord.current_user = Some(user.to_owned());
        }
        if let Some(user_id) = self.discord.current_user_id() {
            self.discord.current_user_id = Some(user_id);
        }
        self.refresh_composer_emoji_candidates_for_current_query();

        self.clamp_active_selection();
        self.restore_channel_pane_cursor(channel_cursor);
        self.navigation.guilds.list.selected = self.selected_guild();
        self.navigation.channels.list.selected = self.selected_channel();
        self.navigation.members.list.selected = self.selected_member();
        self.clamp_guild_viewport();
        self.clamp_channel_viewport();
        self.clamp_member_viewport();
    }

    fn repair_message_after_discord_restore(
        &mut self,
        selected_message_id: Option<Id<MessageMarker>>,
        scroll_message_id: Option<Id<MessageMarker>>,
        should_follow: bool,
        should_scroll: bool,
    ) {
        self.messages.selected_message = self.selected_message();
        if should_follow {
            self.follow_latest_message();
        } else {
            self.restore_message_position(selected_message_id, scroll_message_id);
        }
        if should_scroll {
            self.messages.message_auto_follow = true;
        }
        self.clamp_message_viewport();
        if !should_scroll {
            self.refresh_message_auto_follow();
        }
    }
}

fn participation_restriction_label(restriction: GuildParticipationRestriction) -> String {
    match restriction {
        GuildParticipationRestriction::MembershipScreening => "screening incomplete".to_owned(),
        GuildParticipationRestriction::OnboardingIncomplete => "onboarding incomplete".to_owned(),
        GuildParticipationRestriction::EmailVerificationRequired => "email not verified".to_owned(),
        GuildParticipationRestriction::AccountTooNew { remaining_seconds } => {
            format!("account too new, wait {remaining_seconds}s")
        }
        GuildParticipationRestriction::MemberTooNew { remaining_seconds } => {
            format!("new server member, wait {remaining_seconds}s")
        }
        GuildParticipationRestriction::PhoneVerificationRequired => "phone not verified".to_owned(),
        GuildParticipationRestriction::UnsupportedLevel { value } => {
            format!("verification level {value} unsupported")
        }
    }
}

impl DashboardState {
    pub fn channel_unread(&self, channel_id: Id<ChannelMarker>) -> ChannelUnreadState {
        self.discord.cache.channel_unread(channel_id)
    }

    pub fn sidebar_channel_unread(&self, channel_id: Id<ChannelMarker>) -> ChannelUnreadState {
        self.discord.cache.channel_sidebar_unread(channel_id)
    }

    pub fn sidebar_guild_unread(&self, guild_id: Id<GuildMarker>) -> ChannelUnreadState {
        self.discord.cache.guild_sidebar_unread(guild_id)
    }

    pub fn channel_notification_muted(&self, channel_id: Id<ChannelMarker>) -> bool {
        self.discord.cache.channel_notification_muted(channel_id)
    }

    pub fn guild_notification_muted(&self, guild_id: Id<GuildMarker>) -> bool {
        self.discord.cache.guild_notification_muted(guild_id)
    }

    pub fn direct_message_unread_count(&self) -> usize {
        self.discord.cache.direct_message_unread_count()
    }

    pub fn channel_unread_message_count(&self, channel_id: Id<ChannelMarker>) -> usize {
        self.discord.cache.channel_unread_message_count(channel_id)
    }

    /// Whether `channel_id` is a thread whose parent is a forum channel.
    pub fn is_forum_post_thread(&self, channel_id: Id<ChannelMarker>) -> bool {
        self.discord
            .cache
            .channel(channel_id)
            .filter(|channel| channel.is_thread())
            .and_then(|channel| channel.parent_id)
            .and_then(|parent_id| self.discord.cache.channel(parent_id))
            .is_some_and(|parent| parent.is_forum())
    }
}

impl DashboardState {
    pub(crate) fn desktop_notification_for_event(
        &self,
        event: &AppEvent,
    ) -> Option<DesktopNotification> {
        let (message, guild_id) = self.deliverable_message(event)?;
        let channel = self.discord.cache.channel(message.channel_id);
        let title = match guild_id.and_then(|guild_id| self.discord.cache.guild(guild_id)) {
            Some(guild) => {
                let channel_name = channel
                    .map(|channel| channel.name.as_str())
                    .unwrap_or("unknown-channel");
                format!("{} in {} #{channel_name}", message.author, guild.name)
            }
            None => message.author.clone(),
        };
        let body = message_notification_body(
            message.summary_text(),
            message.stickers.len(),
            message.attachments.len(),
            message.embeds.len(),
        );
        Some(DesktopNotification { title, body })
    }

    pub(crate) fn notification_sound_for_event(&self, event: &AppEvent) -> bool {
        self.deliverable_message(event).is_some()
    }

    fn deliverable_message<'a>(
        &self,
        event: &'a AppEvent,
    ) -> Option<(&'a MessageInfo, Option<Id<GuildMarker>>)> {
        let AppEvent::MessageCreate { message } = event else {
            return None;
        };
        if !self.desktop_notifications_enabled()
            || (self.terminal_focused()
                && self.navigation.channels.active_channel_id == Some(message.channel_id))
        {
            return None;
        }

        let cache = &self.discord.cache;
        let guild_id = message
            .guild_id
            .or_else(|| cache.channel(message.channel_id)?.guild_id);
        let guilds = &self.options.notification_options.mentions_only_guilds;
        let audible = if guild_id.is_some_and(|id| guilds.contains(&id)) {
            cache.message_event_is_audible_mention(event)
        } else {
            cache.message_event_triggers_notification(event)
        };
        audible.then_some((message, guild_id))
    }
}

impl DashboardState {
    pub fn current_user(&self) -> Option<&str> {
        self.discord.current_user.as_deref()
    }

    pub fn current_user_id(&self) -> Option<Id<UserMarker>> {
        self.discord.current_user_id
    }
}
