use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::PathBuf,
};

use serde::{Deserialize, Serialize, de};

use crate::discord::ids::{
    Id,
    marker::{ChannelMarker, GuildMarker, UserMarker},
};
use crate::discord::{
    MicrophoneBufferMs, MicrophoneSensitivityDb, ReactionEmoji, VoiceVolumePercent,
};

pub const DEFAULT_SERVER_WIDTH: u16 = 20;
pub const DEFAULT_CHANNEL_LIST_WIDTH: u16 = 24;
pub const DEFAULT_MEMBER_LIST_WIDTH: u16 = 26;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplayOptions {
    pub disable_image_preview: bool,
    pub show_avatars: bool,
    pub show_images: bool,
    pub media_playback: bool,
    pub image_preview_quality: ImagePreviewQualityPreset,
    pub attachment_viewer_quality: ImagePreviewQualityPreset,
    pub image_protocol: ImageProtocolPreference,
    pub animate_previews: AnimatePreviews,
    pub show_custom_emoji: bool,
    pub show_reaction_emoji: bool,
    pub circular_avatars: bool,
    pub hour_format_24: bool,
    /// Open servers and channels with one click instead of a double click.
    pub single_click_open: bool,
    /// Selection keys go from the last row to the first and back. When off,
    /// they stop at the ends.
    pub wrap_selection: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ComposerOptions {
    pub emojis_as_links: bool,
    pub ping_on_reply: bool,
    pub typing_indicator: bool,
    pub picker_cmd: Option<String>,
}

impl Default for ComposerOptions {
    fn default() -> Self {
        Self {
            emojis_as_links: false,
            ping_on_reply: true,
            typing_indicator: true,
            picker_cmd: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct SafetyOptions {
    /// Extra account-risk safeguards, separate from cooldowns and permissions.
    pub enabled: bool,
}

impl Default for SafetyOptions {
    fn default() -> Self {
        Self { enabled: true }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ReactionOptions {
    /// Deprecated unicode-only favorites list, kept so older config files
    /// round-trip through `normalize_reaction_options` into `pinned_emojis`
    /// instead of being silently dropped. Always empty after normalization.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub favorite_emojis: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pinned_emojis: Vec<ReactionEmoji>,
}

impl ReactionOptions {
    pub const MAX_PINNED_EMOJIS: usize = 10;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct CredentialOptions {
    pub store: CredentialStoreMode,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialStoreMode {
    #[default]
    Auto,
    Keychain,
    Plain,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct NotificationOptions {
    pub desktop_notifications: bool,
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub mentions_only_guilds: BTreeSet<Id<GuildMarker>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notification_icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notification_sound: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_join_sound: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub voice_leave_sound: Option<PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct VoiceOptions {
    pub self_mute: bool,
    pub self_deaf: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input_source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_source: Option<String>,
    pub allow_microphone_transmit: bool,
    pub push_to_talk: bool,
    pub push_to_talk_shortcut: String,
    pub noise_suppression: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub microphone_buffer_ms: Option<MicrophoneBufferMs>,
    pub microphone_sensitivity: MicrophoneSensitivityDb,
    pub microphone_volume: VoiceVolumePercent,
    pub voice_output_volume: VoiceVolumePercent,
    pub share_screen_audio: bool,
    pub export_state: bool,
}

impl Default for VoiceOptions {
    fn default() -> Self {
        Self {
            self_mute: false,
            self_deaf: false,
            input_source: None,
            output_source: None,
            allow_microphone_transmit: false,
            push_to_talk: false,
            push_to_talk_shortcut: "F8".to_owned(),
            noise_suppression: true,
            microphone_buffer_ms: None,
            microphone_sensitivity: MicrophoneSensitivityDb::default(),
            microphone_volume: VoiceVolumePercent::default(),
            voice_output_volume: VoiceVolumePercent::default(),
            share_screen_audio: true,
            export_state: true,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct KeymapOptions {
    pub leader: Option<String>,
    pub groups: BTreeMap<String, String>,
    pub guild_actions: BTreeMap<String, KeymapBinding>,
    pub channel_actions: BTreeMap<String, KeymapBinding>,
    pub message_actions: BTreeMap<String, KeymapBinding>,
    pub member_actions: BTreeMap<String, KeymapBinding>,
    pub thread_actions: BTreeMap<String, KeymapBinding>,
    pub notification_inbox_actions: BTreeMap<String, KeymapBinding>,
    pub composer: BTreeMap<String, KeymapBinding>,
    #[serde(flatten)]
    pub mappings: BTreeMap<String, KeymapBinding>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct KeymapBinding {
    pub keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum KeymapBindingInput {
    // Variant order matters: `untagged` tries top to bottom, so `Disabled`
    // catches `false` before `Keys` reads it, and `Keys` catches an array
    // before `Structured`.
    Disabled(bool),
    Keys(KeymapKeysInput),
    Structured {
        keys: KeymapKeysInput,
        description: Option<String>,
    },
}

#[derive(Deserialize)]
#[serde(untagged)]
enum KeymapKeysInput {
    One(String),
    Many(Vec<String>),
}

impl KeymapKeysInput {
    fn into_keys(self) -> Vec<String> {
        match self {
            Self::One(key) if key.trim().is_empty() => Vec::new(),
            Self::One(key) => vec![key],
            Self::Many(keys) if keys.iter().all(|key| key.trim().is_empty()) => Vec::new(),
            Self::Many(keys) => keys,
        }
    }
}

impl KeymapBinding {
    pub fn one(key: impl Into<String>) -> Self {
        Self {
            keys: vec![key.into()],
            description: None,
        }
    }

    pub fn disabled() -> Self {
        Self {
            keys: Vec::new(),
            description: None,
        }
    }

    pub fn is_disabled(&self) -> bool {
        self.keys.is_empty()
    }
}

impl<'de> Deserialize<'de> for KeymapBinding {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let (keys, description) = match KeymapBindingInput::deserialize(deserializer)? {
            KeymapBindingInput::Disabled(false) => return Ok(Self::disabled()),
            KeymapBindingInput::Disabled(true) => {
                return Err(de::Error::custom(
                    "keymap binding boolean must be false to disable the shortcut",
                ));
            }
            KeymapBindingInput::Keys(keys) => (keys.into_keys(), None),
            KeymapBindingInput::Structured { keys, description } => (keys.into_keys(), description),
        };
        if keys.is_empty() {
            Ok(Self::disabled())
        } else {
            Ok(Self { keys, description })
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct PresenceOptions {
    pub share_rich_presence: bool,
}

impl Default for PresenceOptions {
    fn default() -> Self {
        Self {
            share_rich_presence: true,
        }
    }
}

#[derive(Clone, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct TranslationOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub provider: Option<TranslationProviderKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message_target_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub composer_target_language: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endpoint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
}

impl fmt::Debug for TranslationOptions {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("TranslationOptions")
            .field("provider", &self.provider)
            .field("message_target_language", &self.message_target_language)
            .field("composer_target_language", &self.composer_target_language)
            .field("endpoint", &self.endpoint)
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("api_key_env", &self.api_key_env)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[non_exhaustive]
pub enum TranslationProviderKind {
    #[serde(rename = "deepl")]
    DeepL,
    #[serde(rename = "libretranslate")]
    LibreTranslate,
}

impl TranslationProviderKind {
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::DeepL => "DeepL",
            Self::LibreTranslate => "LibreTranslate",
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct AppOptions {
    pub display: DisplayOptions,
    pub composer: ComposerOptions,
    pub safety: SafetyOptions,
    pub reactions: ReactionOptions,
    pub credentials: CredentialOptions,
    pub notifications: NotificationOptions,
    pub voice: VoiceOptions,
    pub presence: PresenceOptions,
    pub translation: TranslationOptions,
    pub klipy: KlipyOptions,
    pub updates: UpdateOptions,
}

/// Optional KLIPY integration. Keys are never included in diagnostic output.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct UpdateOptions {
    pub check_for_updates: bool,
}

impl Default for UpdateOptions {
    fn default() -> Self {
        Self {
            check_for_updates: true,
        }
    }
}

#[derive(Clone, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct KlipyOptions {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub api_key_env: Option<String>,
}

impl fmt::Debug for KlipyOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("KlipyOptions")
            .field("api_key", &self.api_key.as_ref().map(|_| "[REDACTED]"))
            .field("api_key_env", &self.api_key_env)
            .finish()
    }
}

/// Validated Highlight Group and UI definitions from `theme.toml`.
///
/// The storage is private so only registered names cross the configuration
/// boundary into runtime theme resolution.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ThemeOptions {
    highlights: BTreeMap<HighlightGroup, HighlightDefinitionOptions>,
    border_shapes: BorderShapeOptions,
    selection_marker: Option<String>,
    icon_set: IconSet,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum IconSet {
    Unicode,
    #[default]
    Nerd,
}

impl IconSet {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name {
            "unicode" => Some(Self::Unicode),
            "nerd" => Some(Self::Nerd),
            _ => None,
        }
    }
}

impl ThemeOptions {
    pub(crate) const fn icon_set(&self) -> IconSet {
        self.icon_set
    }

    pub(crate) fn set_icon_set(&mut self, icon_set: IconSet) {
        self.icon_set = icon_set;
    }

    pub(crate) fn highlights(&self) -> &BTreeMap<HighlightGroup, HighlightDefinitionOptions> {
        &self.highlights
    }

    pub(crate) const fn border_shapes(&self) -> &BorderShapeOptions {
        &self.border_shapes
    }

    pub(crate) const fn border_shapes_mut(&mut self) -> &mut BorderShapeOptions {
        &mut self.border_shapes
    }

    pub(crate) fn selection_marker(&self) -> Option<&str> {
        self.selection_marker.as_deref()
    }

    pub(crate) fn set_selection_marker(&mut self, marker: String) {
        self.selection_marker = Some(marker);
    }

    pub(crate) fn highlight_mut(
        &mut self,
        group: HighlightGroup,
    ) -> &mut HighlightDefinitionOptions {
        self.highlights.entry(group).or_default()
    }
}

macro_rules! define_border_surfaces {
    ($($variant:ident => $name:literal, rounded_by_default = $rounded:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, PartialEq)]
        #[repr(usize)]
        pub(crate) enum BorderSurface {
            $($variant),+
        }

        impl BorderSurface {
            pub(crate) const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub(crate) const COUNT: usize = Self::ALL.len();

            pub(crate) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }

            pub(crate) const fn rounded_by_default(self) -> bool {
                match self {
                    $(Self::$variant => $rounded),+
                }
            }
        }
    };
}

define_border_surfaces! {
    Pane => "pane", rounded_by_default = false,
    Composer => "composer", rounded_by_default = true,
    Modal => "modal", rounded_by_default = false,
    Picker => "picker", rounded_by_default = false,
    Login => "login", rounded_by_default = false,
    Message => "message", rounded_by_default = true,
    Forum => "forum", rounded_by_default = true,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct BorderShapeOptions {
    pub(crate) default: Option<BorderShape>,
    surfaces: [Option<BorderShape>; BorderSurface::COUNT],
}

impl BorderShapeOptions {
    pub(crate) const fn get(&self, surface: BorderSurface) -> Option<BorderShape> {
        self.surfaces[surface as usize]
    }

    pub(crate) fn set(&mut self, surface: BorderSurface, shape: BorderShape) {
        self.surfaces[surface as usize] = Some(shape);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BorderShape {
    Plain,
    Rounded,
    Double,
    Thick,
    LightDoubleDashed,
    HeavyDoubleDashed,
    LightTripleDashed,
    HeavyTripleDashed,
    LightQuadrupleDashed,
    HeavyQuadrupleDashed,
    QuadrantInside,
    QuadrantOutside,
}

impl BorderShape {
    pub(super) fn from_name(name: &str) -> Option<Self> {
        match name {
            "plain" => Some(Self::Plain),
            "rounded" => Some(Self::Rounded),
            "double" => Some(Self::Double),
            "thick" => Some(Self::Thick),
            "light_double_dashed" => Some(Self::LightDoubleDashed),
            "heavy_double_dashed" => Some(Self::HeavyDoubleDashed),
            "light_triple_dashed" => Some(Self::LightTripleDashed),
            "heavy_triple_dashed" => Some(Self::HeavyTripleDashed),
            "light_quadruple_dashed" => Some(Self::LightQuadrupleDashed),
            "heavy_quadruple_dashed" => Some(Self::HeavyQuadrupleDashed),
            "quadrant_inside" => Some(Self::QuadrantInside),
            "quadrant_outside" => Some(Self::QuadrantOutside),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct HighlightDefinitionOptions {
    pub(crate) link: Option<HighlightLinkOptions>,
    pub(crate) foreground: Option<String>,
    pub(crate) background: Option<String>,
    pub(crate) bold: Option<bool>,
    pub(crate) italic: Option<bool>,
    pub(crate) dim: Option<bool>,
    pub(crate) underline: Option<bool>,
    pub(crate) strikethrough: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HighlightLinkOptions {
    Inherit(HighlightGroup),
    Detached,
}

macro_rules! define_highlight_groups {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
        #[repr(usize)]
        pub(crate) enum HighlightGroup {
            $($variant),+
        }

        impl HighlightGroup {
            pub(crate) const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub(crate) const COUNT: usize = Self::ALL.len();

            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name),+
                }
            }

            pub(super) fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($name => Some(Self::$variant),)+
                    _ => None,
                }
            }
        }
    };
}

define_highlight_groups! {
    Normal => "Normal",
    Strong => "Strong",
    Emphasis => "Emphasis",
    Muted => "Muted",
    Title => "Title",
    Heading => "Heading",
    Decoration => "Decoration",
    Hint => "Hint",
    Description => "Description",
    Shortcut => "Shortcut",
    Activity => "Activity",
    ChannelTypeMarker => "ChannelTypeMarker",
    FieldLabel => "FieldLabel",
    SearchContext => "SearchContext",
    Timestamp => "Timestamp",
    Placeholder => "Placeholder",
    Disabled => "Disabled",
    Loading => "Loading",
    Edited => "Edited",
    Unavailable => "Unavailable",
    LoginTitle => "LoginTitle",
    LoginHint => "LoginHint",
    PaneTitle => "PaneTitle",
    ModalTitle => "ModalTitle",
    ComposerTitle => "ComposerTitle",
    HeaderTitle => "HeaderTitle",
    HeaderLabel => "HeaderLabel",
    MessageAuthor => "MessageAuthor",
    MessageTimestamp => "MessageTimestamp",
    CategoryHeading => "CategoryHeading",
    MemberGroupHeading => "MemberGroupHeading",
    MessageSecondary => "MessageSecondary",
    ForumSecondary => "ForumSecondary",
    EmbedAuthor => "EmbedAuthor",
    EmbedTitle => "EmbedTitle",
    EmbedFieldName => "EmbedFieldName",
    EmbedFooter => "EmbedFooter",
    CodeBlockBorder => "CodeBlockBorder",
    ScrollbarTrack => "ScrollbarTrack",
    UnavailableEmoji => "UnavailableEmoji",
    HeaderError => "HeaderError",
    HeaderWarning => "HeaderWarning",
    Border => "Border",
    FocusBorder => "FocusBorder",
    Selection => "Selection",
    SelectionBorder => "SelectionBorder",
    PaneBorder => "PaneBorder",
    FocusedPaneBorder => "FocusedPaneBorder",
    LoginBorder => "LoginBorder",
    ComposerBorder => "ComposerBorder",
    ActiveComposerBorder => "ActiveComposerBorder",
    ModalBorder => "ModalBorder",
    ComposerPickerBorder => "ComposerPickerBorder",
    SelectedRow => "SelectedRow",
    SelectionMarker => "SelectionMarker",
    ActiveField => "ActiveField",
    ActiveTab => "ActiveTab",
    MessageSelectedBorder => "MessageSelectedBorder",
    ForumBorder => "ForumBorder",
    ForumSelectedBorder => "ForumSelectedBorder",
    ScrollbarThumb => "ScrollbarThumb",
    UnreadNotice => "UnreadNotice",
    Editing => "Editing",
    Reaction => "Reaction",
    SelfReaction => "SelfReaction",
    PresenceOnline => "PresenceOnline",
    PresenceIdle => "PresenceIdle",
    PresenceDnd => "PresenceDnd",
    PresenceOffline => "PresenceOffline",
    VoiceDisabled => "VoiceDisabled",
    VoiceConnection => "VoiceConnection",
    FolderFallback => "FolderFallback",
    NavigationActive => "NavigationActive",
    NavigationMentioned => "NavigationMentioned",
    NavigationNotified => "NavigationNotified",
    NavigationUnread => "NavigationUnread",
    MentionBadge => "MentionBadge",
    NotificationBadge => "NotificationBadge",
    JoinedVoiceChannel => "JoinedVoiceChannel",
    VoiceSpeaking => "VoiceSpeaking",
    ReplyPingEnabled => "ReplyPingEnabled",
    Tag => "Tag",
    RelationshipFriend => "RelationshipFriend",
    RelationshipIncoming => "RelationshipIncoming",
    RelationshipOutgoing => "RelationshipOutgoing",
    RelationshipBlocked => "RelationshipBlocked",
    RelationshipNone => "RelationshipNone",
    GaugeFill => "GaugeFill",
    MessageBody => "MessageBody",
    MarkdownHeading1 => "MarkdownHeading1",
    MarkdownHeading2 => "MarkdownHeading2",
    MarkdownHeading3 => "MarkdownHeading3",
    MarkdownQuote => "MarkdownQuote",
    MarkdownMarker => "MarkdownMarker",
    MessageAttachment => "MessageAttachment",
    ImageOverflow => "ImageOverflow",
    InlineCode => "InlineCode",
    InlineTimestamp => "InlineTimestamp",
    MessageLink => "MessageLink",
    MentionSelf => "MentionSelf",
    MentionOther => "MentionOther",
    MentionRole => "MentionRole",
    MentionPickerRole => "MentionPickerRole",
    EmbedGutter => "EmbedGutter",
    EmbedLink => "EmbedLink",
    CommandName => "CommandName",
    SystemThreadName => "SystemThreadName",
    PollAnswerSelected => "PollAnswerSelected",
    PollWinner => "PollWinner",
    UnreadBanner => "UnreadBanner",
    UnreadDivider => "UnreadDivider",
    ForumPinnedBadge => "ForumPinnedBadge",
    BotBadge => "BotBadge",
    Error => "Error",
    Warning => "Warning",
    Success => "Success",
    Info => "Info",
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub(super) struct UiStateFileOptions {
    pub(super) ui_state: UiStateOptions,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
pub struct VoiceParticipantPlaybackOption {
    pub user_id: Id<UserMarker>,
    #[serde(flatten)]
    pub settings: crate::discord::VoiceParticipantPlaybackSettings,
}

/// Server pane entry to reopen on the next launch.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LastOpenedServer {
    DirectMessages,
    Server(Id<GuildMarker>),
}

#[derive(Clone, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct UiStateOptions {
    pub guild_pane_visible: bool,
    pub channel_pane_visible: bool,
    pub member_pane_visible: bool,
    pub server_width: u16,
    pub channel_list_width: u16,
    pub member_list_width: u16,
    pub collapsed_channel_categories: Vec<Id<ChannelMarker>>,
    pub collapsed_server_folder_ids: Vec<u64>,
    pub collapsed_server_folder_guilds: Vec<Vec<Id<GuildMarker>>>,
    /// One-to-one DMs confirmed to contain enough messages from the current
    /// user. This avoids reclassifying an established conversation when those
    /// messages later fall outside the latest 50-message window.
    pub established_dms: Vec<Id<ChannelMarker>>,
    /// Last opened channel for each server and for Direct Messages.
    pub last_opened_channels: Vec<Id<ChannelMarker>>,
    /// Stored separately from `last_opened_channels` because a server can be
    /// opened without a channel, and a remembered thread may not be cached yet
    /// at launch, so its server could not be looked up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_opened_server: Option<LastOpenedServer>,
    pub voice_participant_playback: Vec<VoiceParticipantPlaybackOption>,
}

impl Default for UiStateOptions {
    fn default() -> Self {
        Self {
            guild_pane_visible: true,
            channel_pane_visible: true,
            member_pane_visible: true,
            server_width: DEFAULT_SERVER_WIDTH,
            channel_list_width: DEFAULT_CHANNEL_LIST_WIDTH,
            member_list_width: DEFAULT_MEMBER_LIST_WIDTH,
            collapsed_channel_categories: Vec::new(),
            collapsed_server_folder_ids: Vec::new(),
            collapsed_server_folder_guilds: Vec::new(),
            established_dms: Vec::new(),
            last_opened_channels: Vec::new(),
            last_opened_server: None,
            voice_participant_playback: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImagePreviewQualityPreset {
    Efficient,
    #[default]
    Balanced,
    High,
    Original,
}

/// How much of an animated preview keeps moving. Every animation frame costs a
/// fresh terminal graphics protocol (~4ms and ~1.3MB for a message-pane
/// preview), so animating each one on screen is what makes a busy channel
/// expensive. Emoji are excluded: theirs cost ~87us and stay animated.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AnimatePreviews {
    #[default]
    Always,
    Selected,
    Never,
}

impl AnimatePreviews {
    pub fn label(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Selected => "selected",
            Self::Never => "never",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Always => Self::Selected,
            Self::Selected => Self::Never,
            Self::Never => Self::Always,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ImageProtocolPreference {
    #[default]
    Auto,
    Iterm2,
    Kitty,
    Sixel,
    Halfblocks,
}

impl ImagePreviewQualityPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Efficient => "efficient",
            Self::Balanced => "balanced",
            Self::High => "high",
            Self::Original => "original",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Efficient => Self::Balanced,
            Self::Balanced => Self::High,
            Self::High => Self::Original,
            Self::Original => Self::Efficient,
        }
    }
}

impl Default for NotificationOptions {
    fn default() -> Self {
        Self {
            desktop_notifications: true,
            mentions_only_guilds: BTreeSet::new(),
            notification_icon: None,
            notification_sound: None,
            voice_join_sound: None,
            voice_leave_sound: None,
        }
    }
}

impl Default for CredentialOptions {
    fn default() -> Self {
        Self {
            store: CredentialStoreMode::Auto,
        }
    }
}

impl Default for DisplayOptions {
    fn default() -> Self {
        Self {
            disable_image_preview: false,
            show_avatars: true,
            show_images: true,
            media_playback: false,
            image_preview_quality: ImagePreviewQualityPreset::default(),
            attachment_viewer_quality: ImagePreviewQualityPreset::Original,
            animate_previews: AnimatePreviews::default(),
            image_protocol: ImageProtocolPreference::default(),
            show_custom_emoji: true,
            show_reaction_emoji: true,
            circular_avatars: false,
            hour_format_24: true,
            single_click_open: false,
            wrap_selection: true,
        }
    }
}

impl DisplayOptions {
    pub fn avatars_visible(self) -> bool {
        !self.disable_image_preview && self.show_avatars
    }

    pub fn images_visible(self) -> bool {
        !self.disable_image_preview && self.show_images
    }

    pub fn media_playback_enabled(self) -> bool {
        self.media_playback
    }

    pub fn custom_emoji_visible(self) -> bool {
        !self.disable_image_preview && self.show_custom_emoji
    }

    pub fn reaction_emoji_visible(self) -> bool {
        self.show_reaction_emoji
    }
}
