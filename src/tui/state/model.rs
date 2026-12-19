use crate::discord::ids::{
    Id,
    marker::{ChannelMarker, GuildMarker, MessageMarker, UserMarker},
};
use crate::discord::{
    AttachmentDownloadId, AttachmentInfo, AttachmentMediaType, ChannelState, ChannelUnreadState,
    DiscordAction, GuildFolder, GuildState, MuteDuration, PresenceStatus, ReactionEmoji,
    ReactionInfo, VoiceParticipantState,
};
use ratatui_image::protocol::Protocol;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ChannelSwitcherMode {
    Channels,
    Guilds,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelSwitcherDisplay {
    pub group_label: String,
    pub parent_label: Option<String>,
    pub label: String,
    pub unread: ChannelUnreadState,
    /// Direct messages may show a numeric badge while keeping the same unread
    /// name style as the channel pane.
    pub badge_state: ChannelUnreadState,
    pub search_text: String,
    pub depth: usize,
    pub group_order: usize,
    pub original_index: usize,
}

/// Keeps target-specific navigation data separate from the shared presentation
/// data used to render and rank every switcher row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ChannelSwitcherItem {
    Channel {
        channel_id: Id<ChannelMarker>,
        guild_name: Option<String>,
        display: ChannelSwitcherDisplay,
    },
    Guild {
        guild_id: Id<GuildMarker>,
        display: ChannelSwitcherDisplay,
    },
}

impl ChannelSwitcherItem {
    pub fn channel_id(&self) -> Option<Id<ChannelMarker>> {
        match self {
            Self::Channel { channel_id, .. } => Some(*channel_id),
            Self::Guild { .. } => None,
        }
    }

    pub fn display(&self) -> &ChannelSwitcherDisplay {
        match self {
            Self::Channel { display, .. } | Self::Guild { display, .. } => display,
        }
    }

    pub fn display_mut(&mut self) -> &mut ChannelSwitcherDisplay {
        match self {
            Self::Channel { display, .. } | Self::Guild { display, .. } => display,
        }
    }
}

/// A consistent popup snapshot shared by rendering, cursor placement, and hit
/// testing.
#[derive(Clone, Copy, Debug)]
pub struct ChannelSwitcherView<'a> {
    pub query: &'a str,
    pub query_cursor: usize,
    pub mode: ChannelSwitcherMode,
    pub items: &'a [ChannelSwitcherItem],
    pub selected: usize,
    pub scroll: usize,
}

#[cfg(test)]
#[allow(dead_code)]
impl ChannelSwitcherDisplay {
    pub(crate) fn test() -> Self {
        Self {
            group_label: String::new(),
            parent_label: None,
            label: String::new(),
            unread: ChannelUnreadState::Seen,
            badge_state: ChannelUnreadState::Seen,
            search_text: String::new(),
            depth: 0,
            group_order: 0,
            original_index: 0,
        }
    }
}

#[cfg(test)]
#[allow(dead_code)]
impl ChannelSwitcherItem {
    pub(crate) fn test(channel_id: Id<ChannelMarker>, display: ChannelSwitcherDisplay) -> Self {
        Self::Channel {
            channel_id,
            guild_name: None,
            display,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FocusPane {
    Guilds,
    Channels,
    Messages,
    Members,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttachmentDownloadProgressView {
    pub id: AttachmentDownloadId,
    pub filename: String,
    pub downloaded_bytes: u64,
    pub total_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageActionKind {
    CopyContent,
    Translate,
    OpenReactionPicker,
    Reply,
    OpenDeleteConfirmation,
    Edit,
    OpenUrl,
    RemoveEmbeds,
    PlayMedia,
    ViewAttachment,
    ShowProfile,
    OpenPinConfirmation,
    OpenThread,
    ShowReactionUsers,
    OpenPollVotePicker,
    GoToReferencedMessage,
}

impl MessageActionKind {
    pub(crate) const fn discord_action(self) -> Option<DiscordAction> {
        match self {
            Self::OpenReactionPicker => Some(DiscordAction::AddReaction),
            Self::Reply => Some(DiscordAction::SendMessage),
            Self::OpenDeleteConfirmation => Some(DiscordAction::DeleteMessage),
            Self::Edit => Some(DiscordAction::EditMessage),
            Self::RemoveEmbeds => Some(DiscordAction::RemoveMessageEmbeds),
            Self::OpenPinConfirmation => Some(DiscordAction::PinMessage),
            Self::OpenPollVotePicker => Some(DiscordAction::VotePoll),
            Self::CopyContent
            | Self::Translate
            | Self::OpenUrl
            | Self::PlayMedia
            | Self::ViewAttachment
            | Self::ShowProfile
            | Self::OpenThread
            | Self::ShowReactionUsers
            | Self::GoToReferencedMessage => None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ActionAvailability {
    Enabled,
    Disabled(String),
}

impl From<Option<String>> for ActionAvailability {
    fn from(disabled_reason: Option<String>) -> Self {
        match disabled_reason {
            Some(reason) => Self::Disabled(reason),
            None => Self::Enabled,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ActionItem<K> {
    pub kind: K,
    pub label: String,
    availability: ActionAvailability,
}

impl<K> ActionItem<K> {
    pub(crate) fn new(
        kind: K,
        label: impl Into<String>,
        availability: impl Into<ActionAvailability>,
    ) -> Self {
        Self {
            kind,
            label: label.into(),
            availability: availability.into(),
        }
    }

    pub fn is_enabled(&self) -> bool {
        matches!(self.availability, ActionAvailability::Enabled)
    }

    pub fn disabled_reason(&self) -> Option<&str> {
        match &self.availability {
            ActionAvailability::Enabled => None,
            ActionAvailability::Disabled(reason) => Some(reason),
        }
    }
}

pub type MessageActionItem = ActionItem<MessageActionKind>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageUrlItem {
    pub url: String,
    pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchFieldView {
    pub label: String,
    pub value: String,
    pub placeholder: String,
    pub active: bool,
    pub cursor: usize,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageSearchResultItem {
    pub channel_id: Id<ChannelMarker>,
    pub message_id: Id<MessageMarker>,
    pub author_id: Id<UserMarker>,
    pub channel_label: String,
    pub author: String,
    pub content: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemberSearchResultItem {
    pub user_id: Id<UserMarker>,
    pub guild_id: Option<Id<GuildMarker>>,
    pub display_name: String,
    pub username: Option<String>,
    pub status: PresenceStatus,
    pub is_bot: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelSearchSuggestionItem {
    pub channel_id: Id<ChannelMarker>,
    pub channel_label: String,
    pub guild_label: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchSuggestionItem {
    Member(MemberSearchResultItem),
    Channel(ChannelSearchSuggestionItem),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SearchResultItem {
    Message(MessageSearchResultItem),
    Member(MemberSearchResultItem),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchPopupMode {
    Message,
    Member,
}

impl SearchPopupMode {
    pub fn title(self) -> &'static str {
        match self {
            Self::Message => "Message Search",
            Self::Member => "Member Search",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchPopupView {
    pub mode: SearchPopupMode,
    pub fields: Vec<SearchFieldView>,
    pub suggestions: Vec<SearchSuggestionItem>,
    pub selected_suggestion: usize,
    pub suggestion_scroll: usize,
    pub results: Vec<SearchResultItem>,
    pub selected: usize,
    pub scroll: usize,
    pub loading: bool,
    pub error: Option<String>,
    pub total_results: Option<usize>,
    pub has_more: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ForumPostComposerField {
    Title,
    Body,
    Attachments,
    Tags,
    Submit,
    Cancel,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForumTagView {
    pub name: String,
    /// Unicode emoji shown inline. `None` for a custom or emoji-less tag.
    pub unicode_emoji: Option<String>,
    /// CDN url of a custom tag emoji, overlaid as an image on a reserved gap.
    pub custom_emoji_url: Option<String>,
    /// Resolved `:name:` text fallback shown until the custom emoji image loads.
    pub custom_emoji_label: Option<String>,
    pub selected: bool,
    pub active: bool,
    /// Whether this tag can still be toggled on. `false` for unselected tags
    /// once the five-tag cap is reached, so the renderer can dim them.
    pub selectable: bool,
}

pub type ForumPostComposerTagView = ForumTagView;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForumPostComposerAttachmentView {
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForumPostComposerView {
    pub channel_label: String,
    pub active_field: ForumPostComposerField,
    pub editing_field: Option<ForumPostComposerField>,
    pub title: String,
    pub title_cursor: usize,
    pub body: String,
    pub body_cursor: usize,
    /// First wrapped body row shown inside the bounded body editor.
    pub body_scroll: usize,
    /// Character count after shortcode expansion and trimming, matching the
    /// payload that is validated on submit.
    pub body_character_count: usize,
    pub body_character_limit: usize,
    pub attachments: Vec<ForumPostComposerAttachmentView>,
    pub tags: Vec<ForumPostComposerTagView>,
    pub tag_scroll: usize,
    pub requires_tag: bool,
    pub paste_pending: bool,
    pub status: Option<String>,
    /// Field that owns the current validation message. `None` is a form-level
    /// request error or editing hint.
    pub status_field: Option<ForumPostComposerField>,
}

/// Focusable cells in the thread edit popup. A leaner mirror of
/// [`ForumPostComposerField`]: there is no body or attachments, and the
/// slow-mode and auto-archive selectors replace them. The Tags cell only
/// applies to forum posts and is hidden for regular threads.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreadEditField {
    Title,
    Tags,
    SlowMode,
    AutoArchive,
    Submit,
    Cancel,
}

pub type ThreadEditTagView = ForumTagView;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadEditView {
    pub channel_label: String,
    pub active_field: ThreadEditField,
    pub editing_title: bool,
    pub editing_tags: bool,
    pub title: String,
    pub title_cursor: usize,
    /// Whether the edited thread is a forum post. Only forum posts have tags, so
    /// the renderer omits the Tags row entirely when this is `false`.
    pub is_forum_post: bool,
    pub tags: Vec<ThreadEditTagView>,
    pub tag_scroll: usize,
    pub requires_tag: bool,
    /// Display label for the current slow-mode option, e.g. "5s" or "Off".
    pub slow_mode_label: String,
    /// Whether the slow-mode selector can be changed (Manage Threads permission).
    pub can_set_slow_mode: bool,
    /// Display label for the current auto-archive option, e.g. "1 day".
    pub auto_archive_label: String,
    pub status: Option<String>,
    /// Field that owns the current validation message. `None` is form-level.
    pub status_field: Option<ThreadEditField>,
}

pub enum LocalUploadPreviewView<'a> {
    Loading { filename: &'a str },
    Ready { protocol: &'a Protocol },
    Failed { filename: &'a str, message: &'a str },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AttachmentViewerItem {
    pub index: usize,
    pub total: usize,
    pub filename: String,
    pub url: Option<String>,
    pub size_bytes: u64,
    pub media_type: Option<AttachmentMediaType>,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ChannelActionKind {
    JoinVoice,
    LeaveVoice,
    ToggleStream,
    ShowPinnedMessages,
    ShowThreads,
    MarkAsRead,
    CloseDm,
    LeaveGroup,
    ToggleMute,
    WatchStream,
    ParticipantAudioSettings,
    ServerMute,
    ServerDeafen,
    MoveMember,
    DisconnectMember,
}

pub type ChannelActionItem = ActionItem<ChannelActionKind>;

/// Actions on a thread (a regular thread or a forum post). Mirrors Discord's
/// thread/forum-post right-click menu. `Pin` only applies to forum posts. The
/// rest apply to every thread (see `selected_thread_action_items`).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ThreadActionKind {
    MarkAsRead,
    ToggleFollow,
    Close,
    Lock,
    Edit,
    CopyLink,
    ToggleMute,
    NotificationSettings,
    Pin,
    Delete,
    CopyId,
}

impl ThreadActionKind {
    pub(crate) const fn discord_action(self) -> Option<DiscordAction> {
        match self {
            Self::ToggleFollow => Some(DiscordAction::ChangeThreadMembership),
            Self::Lock => Some(DiscordAction::ChangeThreadLock),
            Self::Edit => Some(DiscordAction::EditThread),
            Self::Pin => Some(DiscordAction::PinForumPost),
            Self::Delete => Some(DiscordAction::DeleteThread),
            Self::MarkAsRead
            | Self::Close
            | Self::CopyLink
            | Self::ToggleMute
            | Self::NotificationSettings
            | Self::CopyId => None,
        }
    }
}

pub type ThreadActionItem = ActionItem<ThreadActionKind>;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum GuildActionKind {
    NoActionsYet,
    MarkAsRead,
    ToggleMute,
    ToggleMentionsOnly,
    LeaveServer,
    FolderSettings,
}

pub type GuildActionItem = ActionItem<GuildActionKind>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MuteActionDurationItem {
    pub label: &'static str,
    pub duration: MuteDuration,
}

/// A single row in the thread notification-settings submenu. The label already
/// includes the selected palette's checkbox so the renderer needs no extra logic.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadNotificationItem {
    pub label: String,
    pub flags: u64,
}

impl ThreadNotificationItem {
    pub(crate) fn new(raw_label: &str, flags: u64, current_flags: u64) -> Self {
        let prefix = if flags == current_flags {
            crate::tui::icons::Icon::Checked.glyph()
        } else {
            crate::tui::icons::Icon::Unchecked.glyph()
        };
        Self {
            label: format!("{prefix} {raw_label}"),
            flags,
        }
    }
}

pub const MUTE_ACTION_DURATIONS: [MuteActionDurationItem; 6] = [
    MuteActionDurationItem {
        label: "15 minutes",
        duration: MuteDuration::Minutes(15),
    },
    MuteActionDurationItem {
        label: "1 hour",
        duration: MuteDuration::Minutes(60),
    },
    MuteActionDurationItem {
        label: "3 hours",
        duration: MuteDuration::Minutes(180),
    },
    MuteActionDurationItem {
        label: "8 hours",
        duration: MuteDuration::Minutes(480),
    },
    MuteActionDurationItem {
        label: "24 hours",
        duration: MuteDuration::Minutes(1_440),
    },
    MuteActionDurationItem {
        label: "Permanently",
        duration: MuteDuration::Permanent,
    },
];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum MemberActionKind {
    ShowProfile,
}

pub type MemberActionItem = ActionItem<MemberActionKind>;

/// A forum tag applied to a post, resolved into display-ready form. At most one
/// emoji field is set: a unicode character, or a custom emoji's CDN image url.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AppliedForumTag {
    pub name: String,
    pub unicode_emoji: Option<String>,
    pub custom_emoji_url: Option<String>,
}

#[cfg(test)]
#[allow(dead_code)]
impl AppliedForumTag {
    pub(crate) fn test(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            unicode_emoji: None,
            custom_emoji_url: None,
        }
    }
}

/// The first image attachment shown in a thread card. Keeping the source
/// attachment here lets the shared media runtime choose its normal proxy and
/// quality settings instead of adding a second image-loading path.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadCardImagePreview {
    pub message_id: Id<MessageMarker>,
    pub attachment: AttachmentInfo,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChannelThreadItem {
    pub channel_id: Id<ChannelMarker>,
    pub section_label: Option<String>,
    pub label: String,
    pub archived: bool,
    pub locked: bool,
    pub pinned: bool,
    pub preview_author_id: Option<Id<UserMarker>>,
    pub preview_author: Option<String>,
    pub preview_author_color: Option<u32>,
    pub preview_content: Option<String>,
    pub preview_loading: bool,
    pub preview_image: Option<ThreadCardImagePreview>,
    pub applied_tags: Vec<AppliedForumTag>,
    pub preview_reactions: Vec<ReactionInfo>,
    pub comment_count: Option<u64>,
    pub new_message_count: usize,
    pub last_activity_message_id: Option<Id<MessageMarker>>,
}

#[cfg(test)]
#[allow(dead_code)]
impl ChannelThreadItem {
    pub(crate) fn test(channel_id: Id<ChannelMarker>) -> Self {
        Self {
            channel_id,
            section_label: None,
            label: String::new(),
            archived: false,
            locked: false,
            pinned: false,
            preview_author_id: None,
            preview_author: None,
            preview_author_color: None,
            preview_content: None,
            preview_loading: false,
            preview_image: None,
            applied_tags: Vec::new(),
            preview_reactions: Vec::new(),
            comment_count: None,
            new_message_count: 0,
            last_activity_message_id: None,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EmojiReactionItem {
    pub emoji: ReactionEmoji,
    pub label: String,
}

impl EmojiReactionItem {
    pub fn custom_image_url(&self) -> Option<String> {
        self.emoji.custom_image_url()
    }
}

#[cfg(test)]
#[allow(dead_code)]
impl EmojiReactionItem {
    pub(crate) fn test(emoji: ReactionEmoji) -> Self {
        Self {
            emoji,
            label: String::new(),
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PollVotePickerItem {
    pub answer_id: u8,
    pub label: String,
    pub selected: bool,
}

#[cfg(test)]
#[allow(dead_code)]
impl PollVotePickerItem {
    pub(crate) fn test(answer_id: u8) -> Self {
        Self {
            answer_id,
            label: String::new(),
            selected: false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadSummary {
    pub channel_id: Id<ChannelMarker>,
    pub name: String,
    pub message_count: Option<u64>,
    pub total_message_sent: Option<u64>,
    pub archived: Option<bool>,
    pub locked: Option<bool>,
    pub latest_message_id: Option<Id<MessageMarker>>,
    pub latest_message_preview: Option<ThreadMessagePreview>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadMessagePreview {
    pub author: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub enum ChannelPaneEntry<'a> {
    CategoryHeader {
        state: &'a ChannelState,
        collapsed: bool,
    },
    Channel {
        state: &'a ChannelState,
        branch: ChannelBranch,
    },
    Thread {
        state: &'a ChannelState,
        parent_branch: ChannelBranch,
        branch: ChannelBranch,
    },
    VoiceParticipant {
        channel_id: Id<ChannelMarker>,
        participant: VoiceParticipantState,
        parent_branch: ChannelBranch,
    },
}

impl ChannelPaneEntry<'_> {
    pub fn channel_state(&self) -> Option<&ChannelState> {
        match self {
            Self::Channel { state, .. } | Self::Thread { state, .. } => Some(state),
            Self::CategoryHeader { .. } | Self::VoiceParticipant { .. } => None,
        }
    }

    pub fn channel_id(&self) -> Option<Id<ChannelMarker>> {
        self.channel_state().map(|state| state.id)
    }

    pub fn display_name(&self) -> &str {
        match self {
            Self::CategoryHeader { state, .. }
            | Self::Channel { state, .. }
            | Self::Thread { state, .. } => state.name.as_str(),
            Self::VoiceParticipant { participant, .. } => participant.display_name.as_str(),
        }
    }

    pub(super) fn cursor(&self) -> ChannelPaneCursor {
        match self {
            Self::CategoryHeader { state, .. }
            | Self::Channel { state, .. }
            | Self::Thread { state, .. } => ChannelPaneCursor::Channel(state.id),
            Self::VoiceParticipant {
                channel_id,
                participant,
                ..
            } => ChannelPaneCursor::VoiceParticipant {
                channel_id: *channel_id,
                user_id: participant.user_id,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ChannelPaneCursor {
    Channel(Id<ChannelMarker>),
    VoiceParticipant {
        channel_id: Id<ChannelMarker>,
        user_id: Id<UserMarker>,
    },
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum TreeBranch {
    None,
    Middle,
    Last,
}

impl TreeBranch {
    pub fn prefix(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Middle => "├ ",
            Self::Last => "└ ",
        }
    }

    pub fn participant_prefix(self) -> &'static str {
        match self {
            Self::None => "  ",
            Self::Middle => "│ ",
            Self::Last => "  ",
        }
    }

    pub(super) fn is_category_child(self) -> bool {
        !matches!(self, Self::None)
    }

    pub(super) fn is_folder_child(self) -> bool {
        !matches!(self, Self::None)
    }
}

pub type ChannelBranch = TreeBranch;

#[derive(Debug, Clone, Copy)]
pub enum GuildPaneEntry<'a> {
    DirectMessages,
    FolderHeader {
        folder: &'a GuildFolder,
        collapsed: bool,
    },
    Guild {
        state: &'a GuildState,
        branch: GuildBranch,
    },
}

pub type GuildBranch = TreeBranch;

impl GuildPaneEntry<'_> {
    pub fn guild_state(&self) -> Option<&GuildState> {
        match self {
            Self::Guild { state, .. } => Some(state),
            Self::DirectMessages | Self::FolderHeader { .. } => None,
        }
    }

    pub fn guild_id(&self) -> Option<Id<GuildMarker>> {
        self.guild_state().map(|state| state.id)
    }

    pub fn label(&self) -> &str {
        match self {
            Self::DirectMessages => "Direct Messages",
            Self::FolderHeader { folder, .. } => folder.name.as_deref().unwrap_or("Folder"),
            Self::Guild { state, .. } => state.name.as_str(),
        }
    }
}

#[cfg(test)]
mod icon_tests {
    use super::ThreadNotificationItem;

    #[test]
    fn thread_notification_choices_use_the_selected_palette() {
        for (icon_set, checked, unchecked) in [
            (crate::config::IconSet::Unicode, "[x]", "[ ]"),
            (crate::config::IconSet::Nerd, "\u{f0132}", "\u{f0131}"),
        ] {
            let mut options = crate::config::ThemeOptions::default();
            options.set_icon_set(icon_set);
            let custom = crate::tui::theme::Theme::from_options(&options, &mut Vec::new());
            crate::tui::theme::with_test_theme(custom, || {
                assert_eq!(
                    ThreadNotificationItem::new("All messages", 2, 2).label,
                    format!("{checked} All messages")
                );
                assert_eq!(
                    ThreadNotificationItem::new("Nothing", 8, 2).label,
                    format!("{unchecked} Nothing")
                );
            });
        }
    }
}
