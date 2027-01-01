use std::{fs, path::PathBuf};

use tempfile::TempDir;

use super::{
    AnimatePreviews, AppOptions, BorderShape, BorderSurface, ComposerOptions, CredentialOptions,
    CredentialStoreMode, DisplayOptions, HighlightGroup, IconSet, ImagePreviewQualityPreset,
    ImageProtocolPreference, KeymapBinding, KeymapOptions, LastOpenedServer, NotificationOptions,
    PresenceOptions, SafetyOptions, ThemeOptions, TranslationOptions, TranslationProviderKind,
    UiStateOptions, UpdateOptions, VoiceOptions, load_keymap_options_from_path,
    load_options_from_path, parse_app_options, parse_theme_options, save_options_to_path,
};
use crate::discord::{
    MicrophoneBufferMs, MicrophoneSensitivityDb, ReactionEmoji, VoiceParticipantVolumePercent,
    VoiceVolumePercent,
};

#[test]
fn mentions_only_guilds_default_to_empty_and_are_omitted_when_empty() {
    let options = AppOptions::default();
    assert!(options.notifications.mentions_only_guilds.is_empty());
    let (_directory, path) = test_file_path("config.toml");
    save_options_to_path(&path, &options).expect("config should save");
    let saved = fs::read_to_string(path).expect("config should be readable");
    assert!(!saved.contains("mentions_only_guilds"));
}

#[test]
fn mentions_only_guilds_keep_valid_ids_next_to_an_invalid_entry() {
    let (options, warnings) =
        parse_app_options("[notifications]\nmentions_only_guilds = [\"123\", \"oops\", 456]\n")
            .expect("config should load");

    assert_eq!(
        options.notifications.mentions_only_guilds,
        [123, 456].map(crate::discord::ids::Id::new).into()
    );
    assert_eq!(
        warnings,
        [
            "[notifications] mentions_only_guilds[1] = \"oops\" is not a valid server ID and was ignored"
        ]
    );
}

#[test]
fn display_options_default_to_all_media_enabled() {
    let options = DisplayOptions::default();

    assert!(options.avatars_visible());
    assert!(options.images_visible());
    assert!(!options.media_playback_enabled());
    assert!(options.custom_emoji_visible());
    assert!(options.hour_format_24);
    assert_eq!(
        options.image_preview_quality,
        ImagePreviewQualityPreset::Balanced
    );
    assert_eq!(options.image_protocol, ImageProtocolPreference::Auto);
    assert_eq!(options.animate_previews, AnimatePreviews::Always);
}

#[test]
fn global_disable_overrides_individual_toggles() {
    let options = DisplayOptions {
        disable_image_preview: true,
        show_avatars: true,
        show_images: true,
        media_playback: false,
        image_preview_quality: ImagePreviewQualityPreset::Balanced,
        attachment_viewer_quality: ImagePreviewQualityPreset::Original,
        image_protocol: ImageProtocolPreference::Auto,
        animate_previews: AnimatePreviews::Selected,
        show_custom_emoji: true,
        show_reaction_emoji: true,
        circular_avatars: false,
        hour_format_24: true,
        single_click_open: false,
        wrap_selection: true,
    };

    assert!(!options.avatars_visible());
    assert!(!options.images_visible());
    assert!(!options.custom_emoji_visible());
}

#[test]
fn app_config_parses_partial_toml_with_defaults() {
    let cases = [
        (
            "[display]\ndisable_image_preview = true\n",
            app_options_with(|options| options.display.disable_image_preview = true),
        ),
        (
            "[display]\nimage_preview_quality = \"original\"\n",
            app_options_with(|options| {
                options.display.image_preview_quality = ImagePreviewQualityPreset::Original;
            }),
        ),
        (
            "[display]\nmedia_playback = true\n",
            app_options_with(|options| options.display.media_playback = true),
        ),
        (
            "[voice]\nself_mute = true\n",
            app_options_with(|options| options.voice.self_mute = true),
        ),
        (
            "[voice]\nallow_microphone_transmit = true\n",
            app_options_with(|options| options.voice.allow_microphone_transmit = true),
        ),
        (
            "[voice]\nmicrophone_sensitivity = -70\n",
            app_options_with(|options| {
                options.voice.microphone_sensitivity = MicrophoneSensitivityDb::new(-70);
            }),
        ),
        (
            "[voice]\nmicrophone_sensitivity = 10\n",
            app_options_with(|options| {
                options.voice.microphone_sensitivity = MicrophoneSensitivityDb::new(0);
            }),
        ),
        (
            "[voice]\nmicrophone_sensitivity = -500\n",
            app_options_with(|options| {
                options.voice.microphone_sensitivity = MicrophoneSensitivityDb::new(-100);
            }),
        ),
        (
            "[notifications]\ndesktop_notifications = false\n",
            app_options_with(|options| options.notifications.desktop_notifications = false),
        ),
        (
            "[notifications]\nvoice_join_sound = \"/tmp/join.wav\"\nvoice_leave_sound = \"/tmp/leave.wav\"\n",
            app_options_with(|options| {
                options.notifications.voice_join_sound = Some(PathBuf::from("/tmp/join.wav"));
                options.notifications.voice_leave_sound = Some(PathBuf::from("/tmp/leave.wav"));
            }),
        ),
        (
            "[notifications]\nnotification_sound = \"/tmp/message.wav\"\n",
            app_options_with(|options| {
                options.notifications.notification_sound = Some(PathBuf::from("/tmp/message.wav"));
            }),
        ),
        (
            "[composer]\nemojis_as_links = true\n",
            app_options_with(|options| options.composer.emojis_as_links = true),
        ),
        (
            "[composer]\ntyping_indicator = false\n",
            app_options_with(|options| options.composer.typing_indicator = false),
        ),
        (
            "[credentials]\nstore = \"plain\"\n",
            app_options_with(|options| options.credentials.store = CredentialStoreMode::Plain),
        ),
    ];

    for (toml, expected) in cases {
        let config: AppOptions = toml::from_str(toml).expect("partial config should parse");
        assert_eq!(config, expected, "{toml}");
    }
}

fn app_options_with(update: impl FnOnce(&mut AppOptions)) -> AppOptions {
    let mut options = AppOptions::default();
    update(&mut options);
    options
}

#[test]
fn safety_checks_default_to_enabled_and_follow_config() {
    assert!(SafetyOptions::default().enabled);

    for (content, enabled) in [
        ("", true),
        ("[safety]\n", true),
        ("[safety]\nenabled = true\n", true),
        ("[safety]\nenabled = false\n", false),
    ] {
        let direct: AppOptions = toml::from_str(content).expect("safety config parses");
        let (loaded, warnings) = parse_app_options(content).expect("safety config loads");

        assert_eq!(direct.safety.enabled, enabled, "{content}");
        assert_eq!(loaded.safety, direct.safety, "{content}");
        assert!(warnings.is_empty(), "{content}");
    }
}

#[test]
fn share_screen_audio_defaults_to_enabled_and_follows_config() {
    assert!(VoiceOptions::default().share_screen_audio);

    for (content, enabled) in [
        ("", true),
        ("[voice]\n", true),
        ("[voice]\nshare_screen_audio = true\n", true),
        ("[voice]\nshare_screen_audio = false\n", false),
    ] {
        let direct: AppOptions =
            toml::from_str(content).expect("share screen audio config parses");
        let (loaded, warnings) =
            parse_app_options(content).expect("share screen audio config loads");

        assert_eq!(direct.voice.share_screen_audio, enabled, "{content}");
        assert_eq!(loaded.voice, direct.voice, "{content}");
        assert!(warnings.is_empty(), "{content}");
    }
}

#[test]
fn voice_state_export_defaults_to_enabled_and_follows_config() {
    assert!(VoiceOptions::default().export_state);

    for (content, enabled) in [
        ("", true),
        ("[voice]\n", true),
        ("[voice]\nexport_state = true\n", true),
        ("[voice]\nexport_state = false\n", false),
    ] {
        let direct: AppOptions = toml::from_str(content).expect("voice export config parses");
        let (loaded, warnings) = parse_app_options(content).expect("voice export config loads");

        assert_eq!(direct.voice.export_state, enabled, "{content}");
        assert_eq!(loaded.voice, direct.voice, "{content}");
        assert!(warnings.is_empty(), "{content}");
    }
}

#[test]
fn update_check_defaults_to_enabled_and_follows_config() {
    for (content, enabled) in [
        ("", true),
        ("[updates]\n", true),
        ("[updates]\ncheck_for_updates = true\n", true),
        ("[updates]\ncheck_for_updates = false\n", false),
    ] {
        let direct: AppOptions = toml::from_str(content).expect("updates config parses");
        let (loaded, warnings) = parse_app_options(content).expect("updates config loads");

        assert_eq!(direct.updates.check_for_updates, enabled, "{content}");
        assert_eq!(loaded.updates, direct.updates, "{content}");
        assert!(warnings.is_empty(), "{content}");
    }
}

#[test]
fn single_click_open_defaults_to_disabled_and_can_be_enabled() {
    let defaults: AppOptions = toml::from_str("").expect("empty config should parse");
    let enabled: AppOptions = toml::from_str("[display]\nsingle_click_open = true\n")
        .expect("display config should parse");

    assert!(!defaults.display.single_click_open);
    assert!(enabled.display.single_click_open);
}

#[test]
fn hour_format_24_defaults_to_enabled_and_can_be_disabled() {
    let defaults: AppOptions = toml::from_str("[display]\n").expect("display config should parse");
    let twelve_hour: AppOptions =
        toml::from_str("[display]\nhour_format_24 = false\n").expect("display config should parse");

    assert!(defaults.display.hour_format_24);
    assert!(!twelve_hour.display.hour_format_24);
}

#[test]
fn display_image_protocol_parses_supported_values() {
    let cases = [
        ("auto", ImageProtocolPreference::Auto),
        ("iterm2", ImageProtocolPreference::Iterm2),
        ("kitty", ImageProtocolPreference::Kitty),
        ("sixel", ImageProtocolPreference::Sixel),
        ("halfblocks", ImageProtocolPreference::Halfblocks),
    ];

    for (value, expected) in cases {
        let config: AppOptions =
            toml::from_str(&format!("[display]\nimage_protocol = \"{value}\"\n"))
                .expect("image protocol config should parse");

        assert_eq!(config.display.image_protocol, expected);
    }
}

#[test]
fn invalid_app_values_are_skipped_without_discarding_valid_siblings() {
    let (options, warnings) = parse_app_options(
            "[display]\nshow_avatars = false\nimage_protocol = \"bogus\"\nshow_images = \"yes\"\n\n[voice]\nself_mute = true\n",
        )
        .expect("syntactically valid config should parse");

    assert!(!options.display.show_avatars, "valid sibling value applies");
    assert!(
        options.voice.self_mute,
        "valid value in other section applies"
    );
    assert_eq!(
        options.display.image_protocol,
        ImageProtocolPreference::default(),
        "invalid value falls back to default"
    );
    assert!(
        options.display.show_images,
        "wrong-typed value falls back to default"
    );
    assert_eq!(warnings.len(), 2, "one warning per skipped value");
    assert!(warnings.iter().any(|w| w.contains("image_protocol")));
    assert!(warnings.iter().any(|w| w.contains("show_images")));
}

#[test]
fn invalid_theme_values_warn_without_discarding_valid_colors_and_borders() {
    let (theme, warnings) = parse_theme_options(
        "[highlight.Selection]\nforeground = {}\nbackground = \"#112233\"\nstrikethrough = \"yes\"\n\n[ui.border]\npane = 7\ncomposer = \"curved\"\nmodal = \"double\"\n",
    )
    .expect("syntactically valid theme config should parse");
    let (expected, _) = parse_theme_options(
        "[highlight.Selection]\nbackground = \"#112233\"\n\n[ui.border]\nmodal = \"double\"\n",
    )
    .expect("expected theme config should parse");
    assert_eq!(theme, expected);
    assert_eq!(warnings.len(), 4);
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("foreground"))
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("strikethrough"))
    );
    assert!(warnings.iter().any(|warning| warning.contains("curved")));
    assert!(warnings.iter().any(|warning| warning.contains("pane")));
}

#[test]
fn unknown_theme_fields_warn_and_leave_the_default_theme() {
    let (theme, warnings) = parse_theme_options(
        "[theme]\nborder = \"red\"\n\n[highlight.FutureGroup]\nforeground = \"red\"\n\n[highlight.Selection]\nfuture = true\n\n[ui]\nfuture = true\n\n[ui.border]\nfuture = \"plain\"\n",
    )
    .expect("unknown theme fields should not fail parsing");
    assert_eq!(theme, ThemeOptions::default());
    assert_eq!(warnings.len(), 5);
}

#[test]
fn theme_icon_set_defaults_to_nerd_and_accepts_supported_sets() {
    for (content, expected) in [
        ("", IconSet::Nerd),
        ("[ui]\n", IconSet::Nerd),
        ("[ui]\nicon_set = \"unicode\"\n", IconSet::Unicode),
        ("[ui]\nicon_set = \"nerd\"\n", IconSet::Nerd),
    ] {
        let (theme, warnings) = parse_theme_options(content).expect("theme icon set parses");
        assert_eq!(theme.icon_set(), expected);
        assert!(warnings.is_empty());
    }
}

#[test]
fn valid_config_reports_no_warnings() {
    let (_, warnings) =
        parse_app_options("[display]\nshow_avatars = false\n").expect("valid config should parse");

    assert!(warnings.is_empty());

    let mut content = String::new();
    for group in HighlightGroup::ALL {
        content.push_str(&format!(
            "\n[highlight.{}]\nforeground = \"terminal_default\"\n",
            group.name()
        ));
    }
    content.push_str(
        "\n[ui.border]\ndefault = \"plain\"\ncomposer = \"rounded\"\nmodal = \"thick\"\n\n[ui.indicator]\nselection = \"❯ \"\n",
    );
    let (theme, warnings) =
        parse_theme_options(&content).expect("the highlight inventory should parse");
    assert_eq!(theme.highlights().len(), HighlightGroup::COUNT);
    assert_eq!(theme.border_shapes().default, Some(BorderShape::Plain));
    assert_eq!(
        theme.border_shapes().get(BorderSurface::Composer),
        Some(BorderShape::Rounded)
    );
    assert_eq!(
        theme.border_shapes().get(BorderSurface::Modal),
        Some(BorderShape::Thick)
    );
    assert_eq!(theme.selection_marker(), Some("❯ "));
    assert!(warnings.is_empty());
}

#[test]
fn invalid_theme_selection_markers_warn_and_fall_back() {
    for (selection, expected_warning) in [
        ("", "non-zero display width"),
        ("\u{0301}", "non-zero display width"),
        ("first\nsecond", "single line"),
    ] {
        let content = format!(
            "[ui.indicator]\nselection = {}\n",
            toml::Value::String(selection.to_owned())
        );
        let (theme, warnings) =
            parse_theme_options(&content).expect("invalid selection marker TOML should parse");

        assert_eq!(theme.selection_marker(), None, "{selection:?}");
        assert_eq!(warnings.len(), 1, "{selection:?}");
        assert!(warnings[0].contains(expected_warning), "{warnings:?}");
    }
}

#[test]
fn syntax_error_still_fails() {
    assert!(parse_app_options("[display]\nshow_avatars = ").is_err());
    assert!(parse_theme_options("[highlight.Border]\nforeground = ").is_err());
}

#[test]
fn config_options_ignore_keymap_sections() {
    let config: AppOptions = toml::from_str(
        "[keymap]\nStartComposer = { keys = [\"c\"] }\n\n[display]\nshow_avatars = false\n",
    )
    .expect("config should ignore keymap table");

    assert!(!config.display.show_avatars);
}

#[test]
fn keymap_options_parse_partial_toml() {
    let keymap = parse_keymap_options(
        "[keymap]\nleader = \"space\"\nStartComposer = \"<leader>e\"\nReplyMessage = \"<leader>m r\"\n\n[keymap.groups]\n\"<C-w>\" = \"Window\"\n",
    );

    assert_eq!(keymap.leader.as_deref(), Some("space"));
    assert_eq!(
        keymap.mappings.get("StartComposer"),
        Some(&crate::config::KeymapBinding::one("<leader>e"))
    );
    assert_eq!(
        keymap.mappings.get("ReplyMessage"),
        Some(&crate::config::KeymapBinding::one("<leader>m r"))
    );
    assert_eq!(
        keymap.groups.get("<C-w>").map(String::as_str),
        Some("Window")
    );
    assert!(keymap.guild_actions.is_empty());
    assert!(keymap.channel_actions.is_empty());
    assert!(keymap.message_actions.is_empty());
    assert!(keymap.member_actions.is_empty());
    assert!(keymap.notification_inbox_actions.is_empty());
    assert!(keymap.composer.is_empty());
}

#[test]
fn keymap_options_parse_multi_key_bindings() {
    let keymap = parse_keymap_options(
        "[keymap]\nChannelSwitcher = { keys = [\"<C-w>f\", \"<leader><C-w>\"], description = \"find channel\" }\nOpenPaneFilter = { keys = \"<C-f>\" }\n\n[keymap.composer]\nSubmit = [\"<A-enter>\", \"<C-enter>\", \"<S-enter>\"]\n",
    );

    assert_eq!(
        keymap.mappings.get("ChannelSwitcher"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["<C-w>f".to_owned(), "<leader><C-w>".to_owned()],
            description: Some("find channel".to_owned()),
        })
    );
    assert_eq!(
        keymap.mappings.get("OpenPaneFilter"),
        Some(&crate::config::KeymapBinding::one("<C-f>"))
    );

    assert_eq!(
        keymap.composer.get("Submit"),
        Some(&crate::config::KeymapBinding {
            keys: vec![
                "<A-enter>".to_owned(),
                "<C-enter>".to_owned(),
                "<S-enter>".to_owned(),
            ],
            description: None,
        })
    );
}

#[test]
fn keymap_options_parse_disabled_bindings() {
    let keymap = parse_keymap_options(
        "[keymap]\nPlayMedia = \"\"\nOpenPaneFilter = false\n\n[keymap.message_actions]\nPlayMedia = false\nOpenUrl = \"\"\n",
    );

    assert_eq!(
        keymap.mappings.get("PlayMedia"),
        Some(&crate::config::KeymapBinding::disabled())
    );
    assert_eq!(
        keymap.mappings.get("OpenPaneFilter"),
        Some(&crate::config::KeymapBinding::disabled())
    );
    assert_eq!(
        keymap.message_actions.get("PlayMedia"),
        Some(&crate::config::KeymapBinding::disabled())
    );
    assert_eq!(
        keymap.message_actions.get("OpenUrl"),
        Some(&crate::config::KeymapBinding::disabled())
    );
}

#[test]
fn keymap_options_parse_action_table_bindings() {
    let keymap = parse_keymap_options(
        "[keymap.VoiceDeafen]\nkeys = [\"dd\"]\ndescription = \"deafen voice\"\n",
    );

    assert_eq!(
        keymap.mappings.get("VoiceDeafen"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["dd".to_owned()],
            description: Some("deafen voice".to_owned()),
        })
    );
}

#[test]
fn keymap_options_parse_scoped_action_bindings() {
    let keymap = parse_keymap_options(
        "[keymap.guild_actions]\nToggleMute = { keys = [\"m\"], description = \"mute server\" }\n\n[keymap.channel_actions]\nToggleMute = \"x\"\n\n[keymap.message_actions]\nGoToReferencedMessage = { keys = [\"g\"], description = \"go to referenced message\" }\n\n[keymap.member_actions]\nShowProfile = \"p\"\n\n[keymap.composer]\nOpenEditor = \"<C-o>\"\nDeletePreviousWord = { keys = [\"<A-backspace>\"], description = \"delete word\" }\n",
    );

    assert_eq!(
        keymap.guild_actions.get("ToggleMute"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["m".to_owned()],
            description: Some("mute server".to_owned()),
        })
    );
    assert_eq!(
        keymap.channel_actions.get("ToggleMute"),
        Some(&crate::config::KeymapBinding::one("x"))
    );
    assert_eq!(
        keymap.member_actions.get("ShowProfile"),
        Some(&crate::config::KeymapBinding::one("p"))
    );
    assert_eq!(
        keymap.message_actions.get("GoToReferencedMessage"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["g".to_owned()],
            description: Some("go to referenced message".to_owned()),
        })
    );
    assert_eq!(
        keymap.composer.get("OpenEditor"),
        Some(&crate::config::KeymapBinding::one("<C-o>"))
    );
    assert_eq!(
        keymap.composer.get("DeletePreviousWord"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["<A-backspace>".to_owned()],
            description: Some("delete word".to_owned()),
        })
    );
}

#[test]
fn keymap_invalid_binding_is_skipped_without_discarding_the_rest() {
    let (keymap, warnings) = super::parse_keymap_options(
            "[keymap]\nleader = \"space\"\nStartComposer = \"<leader>e\"\nReplyMessage = 123\n\n[keymap.guild_actions]\nToggleMute = \"m\"\nBadAction = 7\n",
        )
        .expect("syntactically valid keymap should parse");

    assert_eq!(keymap.leader.as_deref(), Some("space"));
    assert_eq!(
        keymap.mappings.get("StartComposer"),
        Some(&crate::config::KeymapBinding::one("<leader>e")),
        "valid top-level binding applies"
    );
    assert!(
        !keymap.mappings.contains_key("ReplyMessage"),
        "invalid top-level binding is skipped"
    );
    assert_eq!(
        keymap.guild_actions.get("ToggleMute"),
        Some(&crate::config::KeymapBinding::one("m")),
        "valid action binding survives a bad sibling"
    );
    assert!(
        !keymap.guild_actions.contains_key("BadAction"),
        "invalid action binding is skipped"
    );
    assert_eq!(warnings.len(), 2);
    assert!(warnings.iter().any(|w| w.contains("ReplyMessage")));
    assert!(warnings.iter().any(|w| w.contains("BadAction")));
}

#[test]
fn keymap_action_maps_list_stays_in_sync_with_struct() {
    use std::collections::{BTreeMap, BTreeSet};

    // Built field by field on purpose: adding a named map to KeymapOptions
    // fails to compile here, a reminder to also list it in
    // KEYMAP_ACTION_MAPS so its bindings keep field-level tolerance.
    let action = || BTreeMap::from([("Probe".to_owned(), KeymapBinding::one("a"))]);
    let keymap = KeymapOptions {
        leader: Some("space".to_owned()),
        groups: BTreeMap::from([("Probe".to_owned(), "value".to_owned())]),
        guild_actions: action(),
        channel_actions: action(),
        message_actions: action(),
        member_actions: action(),
        thread_actions: action(),
        notification_inbox_actions: action(),
        composer: action(),
        mappings: BTreeMap::new(),
    };

    let serialized = toml::Value::try_from(&keymap).expect("keymap serializes");
    let named_maps: BTreeSet<&str> = serialized
        .as_table()
        .expect("keymap is a table")
        .iter()
        .filter(|(_, value)| value.is_table())
        .map(|(key, _)| key.as_str())
        .collect();

    let listed: BTreeSet<&str> = super::parse::KEYMAP_ACTION_MAPS.iter().copied().collect();
    assert_eq!(named_maps, listed);
}

#[test]
fn ui_state_parses_persisted_voice_participant_playback_settings() {
    let (ui_state, warnings) = super::parse_ui_state_options(
        r#"
[ui_state]
[[ui_state.voice_participant_playback]]
user_id = "42"
volume = 250
muted = true
"#,
    )
    .expect("participant playback state should parse");

    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(ui_state.voice_participant_playback.len(), 1);
    let option = ui_state.voice_participant_playback[0];
    assert_eq!(option.user_id, crate::discord::ids::Id::new(42));
    assert_eq!(
        option.settings.volume,
        VoiceParticipantVolumePercent::new(200),
        "persisted volume is clamped at the domain boundary"
    );
    assert!(option.settings.muted);
}

#[test]
fn ui_state_keeps_the_last_opened_server_across_a_save_and_load() {
    let temp = TempDir::new().expect("temp dir should be created");
    let path = temp.path().join("state.toml");

    for server in [
        LastOpenedServer::DirectMessages,
        LastOpenedServer::Server(crate::discord::ids::Id::new(42)),
    ] {
        let options = UiStateOptions {
            last_opened_server: Some(server),
            ..UiStateOptions::default()
        };
        super::save_ui_state_options_to_path(&path, &options).expect("UI state should save");
        let (loaded, warnings) =
            super::load_ui_state_options_from_path(&path).expect("UI state should load");

        assert!(warnings.is_empty(), "{warnings:?}");
        assert_eq!(loaded, options);
    }
}

#[test]
fn voice_volume_config_values_are_clamped() {
    let config: AppOptions =
        toml::from_str("[voice]\nmicrophone_volume = 250\nvoice_output_volume = -10\n")
            .expect("voice volume config should parse");

    assert_eq!(config.voice.microphone_volume, VoiceVolumePercent::new(200));
    assert_eq!(config.voice.voice_output_volume, VoiceVolumePercent::new(0));
}

#[test]
fn noise_suppression_defaults_to_enabled_and_can_be_disabled() {
    let disabled: AppOptions =
        toml::from_str("[voice]\nnoise_suppression = false\n").expect("voice config should parse");
    let missing: AppOptions = toml::from_str("[voice]\n").expect("voice config should parse");

    assert!(!disabled.voice.noise_suppression);
    assert!(missing.voice.noise_suppression);
}

#[test]
fn microphone_buffer_defaults_to_auto_and_clamps_explicit_duration() {
    let automatic: AppOptions = toml::from_str("[voice]\n").expect("voice config should parse");
    let cases = [(1, 10), (40, 40), (500, 60)];

    assert_eq!(automatic.voice.microphone_buffer_ms, None);
    for (configured, expected) in cases {
        let options: AppOptions =
            toml::from_str(&format!("[voice]\nmicrophone_buffer_ms = {configured}\n"))
                .expect("microphone buffer config should parse");
        assert_eq!(
            options.voice.microphone_buffer_ms,
            Some(MicrophoneBufferMs::new(expected)),
        );
    }
}

#[test]
fn push_to_talk_defaults_to_disabled_and_can_be_enabled() {
    let defaults: AppOptions = toml::from_str("[voice]\n").expect("voice config should parse");
    let push_to_talk: AppOptions =
        toml::from_str("[voice]\npush_to_talk = true\npush_to_talk_shortcut = \"control+F8\"\n")
            .expect("push-to-talk config should parse");

    assert!(!defaults.voice.push_to_talk);
    assert_eq!(defaults.voice.push_to_talk_shortcut, "F8");
    assert!(push_to_talk.voice.push_to_talk);
    assert_eq!(push_to_talk.voice.push_to_talk_shortcut, "control+F8");
}

#[test]
fn voice_audio_sources_default_to_system_and_preserve_selected_device_ids() {
    let defaults: AppOptions = toml::from_str("[voice]\n").expect("voice config should parse");
    let selected: AppOptions = toml::from_str(
        "[voice]\ninput_source = \"CoreAudio:input-id\"\noutput_source = \"CoreAudio:output-id\"\n",
    )
    .expect("voice source config should parse");

    assert_eq!(defaults.voice.input_source, None);
    assert_eq!(defaults.voice.output_source, None);
    assert_eq!(
        selected.voice.input_source.as_deref(),
        Some("CoreAudio:input-id")
    );
    assert_eq!(
        selected.voice.output_source.as_deref(),
        Some("CoreAudio:output-id")
    );
}

#[test]
fn translation_options_parse_supported_providers_and_redact_secrets() {
    for (name, expected) in [
        ("deepl", TranslationProviderKind::DeepL),
        ("libretranslate", TranslationProviderKind::LibreTranslate),
    ] {
        let (options, warnings) = parse_app_options(&format!(
            "[translation]\nprovider = \"{name}\"\nmessage_target_language = \"ko\"\ncomposer_target_language = \"en\"\nendpoint = \"http://127.0.0.1:5000/translate\"\napi_key = \"config-secret\"\napi_key_env = \"TRANSLATION_KEY\"\n"
        ))
        .expect("translation config should parse");

        assert!(warnings.is_empty(), "{name}: {warnings:?}");
        assert_eq!(options.translation.provider, Some(expected));
        assert_eq!(
            options.translation.message_target_language.as_deref(),
            Some("ko")
        );
        assert_eq!(
            options.translation.composer_target_language.as_deref(),
            Some("en")
        );
        assert_eq!(
            options.translation.endpoint.as_deref(),
            Some("http://127.0.0.1:5000/translate")
        );
        assert_eq!(
            options.translation.api_key.as_deref(),
            Some("config-secret")
        );
        assert_eq!(
            options.translation.api_key_env.as_deref(),
            Some("TRANSLATION_KEY")
        );
        let debug = format!("{:?}", options.translation);
        assert!(!debug.contains("config-secret"));
        assert!(debug.contains("[REDACTED]"));
    }
}

#[test]
fn options_save_and_load_round_trip() {
    let (_directory, path) = test_file_path("config.toml");
    let options = AppOptions {
        klipy: Default::default(),
        display: DisplayOptions {
            disable_image_preview: true,
            show_avatars: false,
            show_images: false,
            media_playback: false,
            image_preview_quality: ImagePreviewQualityPreset::Original,
            attachment_viewer_quality: ImagePreviewQualityPreset::Original,
            image_protocol: ImageProtocolPreference::Kitty,
            animate_previews: AnimatePreviews::Never,
            show_custom_emoji: false,
            show_reaction_emoji: true,
            circular_avatars: true,
            hour_format_24: false,
            single_click_open: true,
            wrap_selection: false,
        },
        composer: ComposerOptions {
            emojis_as_links: true,
            ping_on_reply: false,
            typing_indicator: false,
            picker_cmd: None,
        },
        safety: SafetyOptions { enabled: false },
        reactions: Default::default(),
        credentials: CredentialOptions {
            store: CredentialStoreMode::Plain,
        },
        notifications: NotificationOptions {
            desktop_notifications: false,
            mentions_only_guilds: [crate::discord::ids::Id::new(42)].into(),
            notification_icon: Some("/tmp/icon.svg".to_string()),
            notification_sound: Some(std::path::PathBuf::from("/tmp/message.wav")),
            voice_join_sound: Some(std::path::PathBuf::from("/tmp/join.wav")),
            voice_leave_sound: Some(std::path::PathBuf::from("/tmp/leave.wav")),
        },
        voice: VoiceOptions {
            self_mute: true,
            self_deaf: true,
            input_source: Some("CoreAudio:input-id".to_owned()),
            output_source: Some("CoreAudio:output-id".to_owned()),
            allow_microphone_transmit: true,
            push_to_talk: true,
            push_to_talk_shortcut: "control+F8".to_owned(),
            noise_suppression: true,
            microphone_buffer_ms: Some(MicrophoneBufferMs::new(40)),
            microphone_sensitivity: MicrophoneSensitivityDb::new(-50),
            microphone_volume: VoiceVolumePercent::new(80),
            voice_output_volume: VoiceVolumePercent::new(60),
            share_screen_audio: false,
            export_state: false,
        },
        presence: PresenceOptions {
            share_rich_presence: false,
        },
        translation: TranslationOptions {
            provider: Some(TranslationProviderKind::LibreTranslate),
            message_target_language: Some("ko".to_owned()),
            composer_target_language: Some("en".to_owned()),
            endpoint: Some("http://127.0.0.1:5000/translate".to_owned()),
            api_key: Some("config-secret".to_owned()),
            api_key_env: None,
        },
        updates: UpdateOptions {
            check_for_updates: false,
        },
    };

    save_options_to_path(&path, &options).expect("config should save");
    let saved = fs::read_to_string(&path).expect("config should be readable");
    assert!(!saved.contains("[keymap"));
    assert!(!saved.contains("[ui_state"));
    let (loaded, warnings) = load_options_from_path(&path).expect("config should load");
    assert!(warnings.is_empty());

    assert_eq!(loaded, options);
}

#[test]
fn keymap_options_load_from_path_defaults_when_missing() {
    let (_directory, path) = test_file_path("keymap.toml");

    let (loaded, warnings) =
        load_keymap_options_from_path(&path).expect("missing keymap should load");

    assert_eq!(loaded, KeymapOptions::default());
    assert!(warnings.is_empty());
}

#[test]
fn keymap_options_load_from_path_reads_keymap_file() {
    let (_directory, path) = test_file_path("keymap.toml");
    fs::write(&path, "[keymap]\nStartComposer = { keys = [\"c\"] }\n")
        .expect("test keymap should be written");

    let (loaded, _) = load_keymap_options_from_path(&path).expect("keymap should load");

    assert_eq!(
        loaded.mappings.get("StartComposer"),
        Some(&crate::config::KeymapBinding {
            keys: vec!["c".to_owned()],
            description: None,
        })
    );
}

fn test_file_path(name: &str) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("temporary config directory should be created");
    let path = directory.path().join(name);
    (directory, path)
}

fn parse_keymap_options(toml: &str) -> KeymapOptions {
    let root = toml::from_str::<toml::Table>(toml).expect("keymap config should parse");
    root.get("keymap")
        .cloned()
        .expect("keymap table should exist")
        .try_into()
        .expect("keymap options should parse")
}

#[test]
fn reaction_favorite_emojis_parse_and_normalize() {
    let (options, warnings) = parse_app_options(
        r#"[reactions]
favorite_emojis = ["🔥", "not-an-emoji", "👍", "🔥", "❤️", "😂", "🎉", "😮", "😢", "🙏", "👀", "💯", "✨"]
"#,
    )
    .expect("reactions config should parse");

    assert!(options.reactions.favorite_emojis.is_empty());
    assert_eq!(
        options.reactions.pinned_emojis,
        vec![
            ReactionEmoji::Unicode("🔥".to_owned()),
            ReactionEmoji::Unicode("👍".to_owned()),
            ReactionEmoji::Unicode("❤️".to_owned()),
            ReactionEmoji::Unicode("😂".to_owned()),
            ReactionEmoji::Unicode("🎉".to_owned()),
            ReactionEmoji::Unicode("😮".to_owned()),
            ReactionEmoji::Unicode("😢".to_owned()),
            ReactionEmoji::Unicode("🙏".to_owned()),
            ReactionEmoji::Unicode("👀".to_owned()),
            ReactionEmoji::Unicode("💯".to_owned()),
        ]
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("not a valid unicode emoji"))
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("duplicates an earlier entry"))
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("truncated to 10 entries"))
    );
}

#[test]
fn reaction_favorite_emojis_default_empty() {
    let (options, warnings) =
        parse_app_options("[display]\n").expect("empty reactions should use defaults");
    assert!(options.reactions.favorite_emojis.is_empty());
    assert!(options.reactions.pinned_emojis.is_empty());
    assert!(warnings.is_empty());
}

#[test]
fn reaction_pinned_emojis_round_trips_custom_emoji_through_toml() {
    use crate::config::ReactionOptions;

    let options = ReactionOptions {
        favorite_emojis: Vec::new(),
        pinned_emojis: vec![
            ReactionEmoji::Unicode("🔥".to_owned()),
            ReactionEmoji::Custom {
                id: crate::discord::ids::Id::new(42),
                name: Some("party".to_owned()),
                animated: false,
            },
        ],
    };

    let serialized = toml::to_string(&options).expect("reaction options should serialize");
    let round_tripped: ReactionOptions =
        toml::from_str(&serialized).expect("reaction options should round-trip");
    assert_eq!(round_tripped, options);

    let mut root = toml::Table::new();
    root.insert(
        "reactions".to_owned(),
        toml::Value::try_from(&options).expect("reaction options should convert to a toml value"),
    );
    let (parsed, warnings) =
        parse_app_options(&toml::to_string(&root).unwrap()).expect("reactions config should parse");
    assert!(warnings.is_empty(), "unexpected warnings: {warnings:?}");
    assert_eq!(parsed.reactions, options);
}

#[test]
fn klipy_config_round_trips_and_redacts_key() {
    let (options, warnings) = super::parse::parse_app_options(
        "[klipy]\napi_key = 'secret-klipy-key'\napi_key_env = 'MY_KLIPY_KEY'\n",
    )
    .unwrap();
    assert!(warnings.is_empty());
    assert_eq!(options.klipy.api_key.as_deref(), Some("secret-klipy-key"));
    assert_eq!(options.klipy.api_key_env.as_deref(), Some("MY_KLIPY_KEY"));
    assert!(!format!("{options:?}").contains("secret-klipy-key"));
    let round_trip: AppOptions = toml::from_str(&toml::to_string(&options).unwrap()).unwrap();
    assert_eq!(round_trip, options);
    assert!(AppOptions::default().klipy.api_key.is_none());
}
