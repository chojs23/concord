use ratatui::style::Stylize;

use super::*;
use crate::discord::ComponentMediaItemInfo;
use crate::discord::test_builders::{
    GuildCreateFixture, MessageHistoryLoadedFixture, MessageReactionAddFixture, guild_create_event,
    message_history_loaded_event, message_reaction_add_event,
};
use crate::tui::message::format::format_message_translation_lines;

#[test]
fn server_pane_shows_guild_mention_badge() {
    let guild_id = Id::new(1);
    let channel_id = Id::new(2);
    let mut state = DashboardState::new();
    state.push_event(guild_create_event(GuildCreateFixture {
        channels: vec![ChannelInfo {
            guild_id: Some(guild_id),
            last_message_id: Some(Id::new(10)),
            name: "general".to_owned(),
            ..ChannelInfo::test(channel_id, "GuildText")
        }],
        ..GuildCreateFixture::new(guild_id)
    }));
    state.push_event(AppEvent::ReadStateInit {
        entries: vec![ReadStateInfo {
            last_acked_message_id: Some(Id::new(10)),
            mention_count: 2,
            ..ReadStateInfo::test(channel_id)
        }],
    });
    state.set_guild_view_height(20);
    state.focus_pane(FocusPane::Guilds);
    assert!(state.select_visible_pane_row(FocusPane::Guilds, 1));
    let backend = TestBackend::new(40, 6);
    let mut terminal = Terminal::new(backend).expect("test terminal should build");

    terminal
        .draw(|frame| render_guilds(frame, frame.area(), &state))
        .expect("draw should succeed");

    let buffer = terminal.backend().buffer();
    let server_rows = (0..buffer.area.height)
        .map(|row| {
            (0..buffer.area.width)
                .map(|col| buffer[(col, row)].symbol().to_owned())
                .collect::<String>()
        })
        .collect::<Vec<_>>();

    assert!(server_rows.iter().any(|row| row.contains("(2)")));
    let row = server_rows
        .iter()
        .position(|row| row.contains("(2)") && row.contains("guild"))
        .expect("selected mentioned guild row");
    let badge_start = server_rows[row].find("(2)").expect("mention badge");
    let name_start = server_rows[row].find("guild").expect("guild name");
    let badge_col = server_rows[row][..badge_start].width();
    let name_col = server_rows[row][..name_start].width();
    assert_eq!(
        buffer[(badge_col as u16, row as u16)].fg,
        theme::current().foreground(theme::HighlightGroup::SelectedRow)
    );
    assert_eq!(
        buffer[(name_col as u16, row as u16)].fg,
        theme::current().foreground(theme::HighlightGroup::SelectedRow)
    );
    assert_eq!(
        buffer[(name_col as u16, row as u16)].bg,
        theme::current().background(theme::HighlightGroup::SelectedRow)
    );
}

#[test]
fn active_server_mention_badge_keeps_active_name_style() {
    let guild_id = Id::new(1);
    let channel_id = Id::new(2);
    let mut state = DashboardState::new();
    state.push_event(guild_create_event(GuildCreateFixture {
        channels: vec![ChannelInfo {
            guild_id: Some(guild_id),
            last_message_id: Some(Id::new(10)),
            name: "general".to_owned(),
            ..ChannelInfo::test(channel_id, "GuildText")
        }],
        ..GuildCreateFixture::new(guild_id)
    }));
    state.set_guild_view_height(20);
    assert!(state.select_visible_pane_row(FocusPane::Guilds, 1));
    state.confirm_selected_guild();
    state.focus_pane(FocusPane::Messages);
    state.push_event(AppEvent::ReadStateInit {
        entries: vec![ReadStateInfo {
            last_acked_message_id: Some(Id::new(10)),
            mention_count: 2,
            ..ReadStateInfo::test(channel_id)
        }],
    });
    let backend = TestBackend::new(40, 6);
    let mut terminal = Terminal::new(backend).expect("test terminal should build");

    terminal
        .draw(|frame| render_guilds(frame, frame.area(), &state))
        .expect("draw should succeed");

    let buffer = terminal.backend().buffer();
    let mut checked = false;
    for row in 0..buffer.area.height {
        let text = (0..buffer.area.width)
            .map(|col| buffer[(col, row)].symbol().to_owned())
            .collect::<String>();
        if let Some(badge_col) = text.find("(2)") {
            let name_col = text[badge_col..]
                .find('g')
                .map(|offset| badge_col + offset)
                .expect("guild name starts with g after mention badge");
            assert_eq!(
                buffer[(badge_col as u16, row)].fg,
                theme::current().foreground(theme::HighlightGroup::MentionBadge)
            );
            assert_eq!(buffer[(name_col as u16, row)].fg, Color::Green);
            assert!(
                buffer[(name_col as u16, row)]
                    .modifier
                    .contains(Modifier::BOLD)
            );
            checked = true;
            break;
        }
    }

    assert!(
        checked,
        "active guild row should include mention badge and guild name"
    );
}

#[test]
fn message_viewport_author_uses_resolved_role_color() {
    let guild_id = Id::new(1);
    let channel_id = Id::new(2);
    let author_id = Id::new(99);
    let role_id = Id::new(100);
    let mut state = DashboardState::new();

    state.push_event(guild_create_event(GuildCreateFixture {
        channels: vec![ChannelInfo {
            guild_id: Some(guild_id),
            name: "general".to_owned(),
            ..ChannelInfo::test(channel_id, "GuildText")
        }],
        members: vec![MemberInfo {
            role_ids: vec![role_id],
            ..MemberInfo::test(author_id, "neo")
        }],
        presences: vec![PresenceEventFields {
            user_id: author_id,
            status: PresenceStatus::Online,
            activities: Vec::new(),
        }],
        roles: vec![RoleInfo {
            color: Some(0x3366CC),
            position: 10,
            ..RoleInfo::test(role_id, "Blue")
        }],
        ..GuildCreateFixture::new(guild_id)
    }));
    state.confirm_selected_guild();
    state.confirm_selected_channel();
    state.push_event(message_create_event(MessageCreateFixture {
        channel_id,
        message_id: Id::new(1),
        author_id,
        author: "fallback".to_owned(),
        author_is_bot: true,
        content: Some("hello".to_owned()),
        ..MessageCreateFixture::test_fixture_default()
    }));

    let custom = theme::Theme::default().with_style(
        theme::HighlightGroup::MessageAuthor,
        Style::default().fg(Color::Red).add_modifier(Modifier::BOLD),
    );
    theme::with_test_theme(custom, || {
        let messages = state.messages();
        let lines = message_viewport_lines(
            &messages,
            None,
            &state,
            super::narrow_message_viewport_layout(40),
            &[],
        );

        assert_eq!(
            lines[1].spans[1].style.fg,
            Some(Color::Rgb(0x33, 0x66, 0xCC))
        );
        assert!(
            lines[1].spans[1]
                .style
                .add_modifier
                .contains(Modifier::BOLD)
        );

        assert_eq!(lines[1].spans[2].content.as_ref(), " ");
        assert_eq!(lines[1].spans[2].style.fg, None);
        assert_eq!(lines[1].spans[2].style.bg, None);
        assert_eq!(lines[1].spans[3].content.as_ref(), "[bot]");
        assert_eq!(lines[1].spans[3].style.fg, Some(Color::Reset));
        assert_eq!(lines[1].spans[3].style.bg, Some(Color::Rgb(88, 101, 242)));
    });
}

#[test]
fn pinned_message_remains_selectable_for_unpin_action() {
    let mut state = state_with_message();
    state.push_event(AppEvent::PinnedMessagesLoaded {
        channel_id: Id::new(2),
        messages: vec![message_info(10, "mod", "important announcement", true)],
    });
    state.enter_pinned_message_view(Id::new(2));
    state.jump_bottom();

    assert_eq!(
        state.selected_message_state().map(|message| message.pinned),
        Some(true)
    );
    state.direct_open_selected_message_pin_confirmation();

    assert!(
        state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::MessageConfirmation)
    );
}

#[test]
fn forum_post_reaction_summary_reserves_custom_emoji_image_slot() {
    let reactions = vec![ReactionInfo {
        me: true,
        ..ReactionInfo::test(ReactionEmoji::Custom {
            id: Id::new(42),
            name: Some("party".to_owned()),
            animated: false,
        })
    }];

    assert_eq!(
        thread_card_reaction_summary(&reactions, 80).as_deref(),
        Some("[   1]")
    );
}

#[test]
fn history_message_author_uses_channel_guild_for_role_color() {
    let guild_id = Id::new(1);
    let channel_id = Id::new(2);
    let author_id = Id::new(99);
    let role_id = Id::new(100);
    let mut state = DashboardState::new();

    state.push_event(guild_create_event(GuildCreateFixture {
        channels: vec![ChannelInfo {
            guild_id: Some(guild_id),
            name: "general".to_owned(),
            ..ChannelInfo::test(channel_id, "GuildText")
        }],
        members: vec![MemberInfo {
            role_ids: vec![role_id],
            ..MemberInfo::test(author_id, "neo")
        }],
        presences: vec![PresenceEventFields {
            user_id: author_id,
            status: PresenceStatus::Online,
            activities: Vec::new(),
        }],
        roles: vec![RoleInfo {
            color: Some(0x3366CC),
            position: 10,
            ..RoleInfo::test(role_id, "Blue")
        }],
        ..GuildCreateFixture::new(guild_id)
    }));
    state.confirm_selected_guild();
    state.confirm_selected_channel();
    state.push_event(message_history_loaded_event(MessageHistoryLoadedFixture {
        channel_id,
        messages: vec![MessageInfo {
            guild_id: None,
            channel_id,
            message_id: Id::new(1),
            author_id,
            author: "fallback".to_owned(),
            author_avatar_url: None,
            author_role_ids: Vec::new(),
            message_kind: crate::discord::MessageKind::regular(),
            reference: None,
            reply: None,
            poll: None,
            pinned: false,
            reactions: Vec::new(),
            content: Some("hello".to_owned()),
            mentions: Vec::new(),
            attachments: Vec::new(),
            embeds: Vec::new(),
            forwarded_snapshots: Vec::new(),
            ..MessageInfo::default()
        }],
        ..MessageHistoryLoadedFixture::new()
    }));

    let messages = state.messages();
    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::narrow_message_viewport_layout(40),
        &[],
    );

    assert_eq!(
        lines[1].spans[1].style.fg,
        Some(Color::Rgb(0x33, 0x66, 0xCC))
    );
}

#[test]
fn attachment_summary_replaces_or_follows_the_message_body() {
    let mut spoiler_image = image_attachment();
    spoiler_image.flags = 1 << 3;
    let cases = [
        (
            "image",
            message_with_attachment(Some(String::new()), image_attachment()),
            "[image: cat.png] 640x480",
        ),
        (
            "video",
            message_with_attachment(Some(String::new()), video_attachment()),
            "[video: clip.mp4] 1920x1080",
        ),
        (
            "spoiler image",
            message_with_attachment(Some(String::new()), spoiler_image),
            "[image: cat.png] 640x480",
        ),
        (
            "forwarded, no body",
            message_with_forwarded_snapshot(forwarded_snapshot(Some(""), vec![image_attachment()])),
            "\u{f0496} Forwarded │ [image: cat.png] 640x480",
        ),
        (
            "forwarded, with body",
            message_with_forwarded_snapshot(forwarded_snapshot(
                Some("hello"),
                vec![image_attachment()],
            )),
            "\u{f0496} Forwarded │ hello │ [image: cat.png] 640x480",
        ),
    ];

    for (name, message, expected) in cases {
        assert_eq!(format_message_content(&message, 200), expected, "{name}");
    }
}

#[test]
fn components_v2_message_renders_text_layout_and_link_fallback() {
    let message = MessageState {
        content: Some(String::new()),
        flags: MESSAGE_FLAG_IS_COMPONENTS_V2,
        components: vec![MessageComponentInfo::Container {
            accent_color: Some(0x3366cc),
            spoiler: false,
            components: vec![
                MessageComponentInfo::TextDisplay {
                    content: "# Last.fm\n**neo** listened to a track".to_owned(),
                },
                MessageComponentInfo::Section {
                    components: vec![MessageComponentInfo::TextDisplay {
                        content: "Artist · Album".to_owned(),
                    }],
                    accessory: Some(Box::new(MessageComponentInfo::Thumbnail {
                        media: ComponentMediaInfo {
                            url: "attachment://cover.png".to_owned(),
                            ..ComponentMediaInfo::default()
                        },
                        description: Some("Album cover".to_owned()),
                        spoiler: false,
                    })),
                },
                MessageComponentInfo::Separator {
                    divider: true,
                    spacing: 1,
                },
                MessageComponentInfo::MediaGallery {
                    items: vec![ComponentMediaItemInfo {
                        media: ComponentMediaInfo {
                            url: "https://example.com/gallery.png".to_owned(),
                            content_type: Some("image/png".to_owned()),
                            width: Some(1280),
                            height: Some(720),
                            ..ComponentMediaInfo::default()
                        },
                        description: Some("Gallery image".to_owned()),
                        spoiler: false,
                    }],
                },
                MessageComponentInfo::ActionRow {
                    components: vec![MessageComponentInfo::Button {
                        label: Some("Open Last.fm".to_owned()),
                        emoji: None,
                        url: Some("https://www.last.fm/user/neo".to_owned()),
                        disabled: false,
                    }],
                },
            ],
        }],
        attachments: vec![AttachmentInfo {
            filename: "cover.png".to_owned(),
            ..image_attachment()
        }],
        ..MessageState::default()
    };

    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    let text = line_texts(&lines).join("\n");

    assert!(text.contains("# Last.fm"));
    assert!(text.contains("neo listened to a track"));
    assert!(text.contains("Artist · Album"));
    assert!(!text.contains("[image: Album cover]"));
    assert!(text.contains("[image: Gallery image]"));
    assert!(text.contains("[Open Last.fm] https://www.last.fm/user/neo"));
    assert!(!text.contains("<empty message>"));
    assert_eq!(message.inline_previews().len(), 2);
    let flow_previews = message.flow_inline_previews();
    assert_eq!(flow_previews.len(), 1);
    assert_eq!(flow_previews[0].filename, "gallery.png");
    let section_thumbnails = message.section_thumbnail_previews();
    assert_eq!(section_thumbnails.len(), 1);
    assert_eq!(section_thumbnails[0].1.filename, "cover.png");
    assert_eq!(section_thumbnails[0].1.accent_color, Some(0x3366cc));
    let preview_slots = lines
        .iter()
        .flat_map(|line| line.preview_slots.iter())
        .collect::<Vec<_>>();
    assert_eq!(preview_slots.len(), 1);
    assert!(preview_slots[0].col > 0);
    assert!((8..=18).contains(&preview_slots[0].width));
    assert_eq!(preview_slots[0].height, 6);
    assert_eq!(message.attachments_in_display_order().count(), 1);
}

#[test]
fn components_v2_text_renders_discord_timestamp_markup() {
    let timestamp = 1_735_689_600;
    let expected = chrono::DateTime::from_timestamp(timestamp, 0)
        .expect("static timestamp is valid")
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string();
    let message = MessageState {
        flags: MESSAGE_FLAG_IS_COMPONENTS_V2,
        components: vec![MessageComponentInfo::TextDisplay {
            content: format!("Starts <t:{timestamp}:t>"),
        }],
        ..MessageState::default()
    };

    assert_eq!(
        line_texts(&format_message_content_lines(
            &message,
            &DashboardState::new(),
            80,
        )),
        vec![format!("Starts {expected}")]
    );
}

#[test]
fn rendered_discord_timestamp_is_distinct_from_identical_plain_text() {
    let timestamp = 1_735_689_600;
    let expected = chrono::DateTime::from_timestamp(timestamp, 0)
        .expect("static timestamp is valid")
        .with_timezone(&chrono::Local)
        .format("%H:%M")
        .to_string();
    let message = message_with_content(Some(format!("Discord <t:{timestamp}:t> plain {expected}")));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    let spans = lines[0].spans();
    let timestamp_style = theme::current().style(theme::HighlightGroup::InlineTimestamp);

    assert_eq!(spans[1].content.as_ref(), expected);
    assert_eq!(spans[1].style, timestamp_style);
    assert_eq!(spans[2].content.as_ref(), format!(" plain {expected}"));
    assert_ne!(spans[2].style.bg, timestamp_style.bg);
}

#[test]
fn timestamp_markup_inside_a_resolved_mention_name_remains_literal() {
    let timestamp = 1_735_689_600;
    let markup = format!("<t:{timestamp}:t>");
    let message = message_with_content(Some("<@10>".to_owned()));
    let state = state_with_member(10, &markup);

    let lines = format_message_content_lines(&message, &state, 80);
    let spans = lines[0].spans();

    assert_eq!(line_texts(&lines), vec![format!("@{markup}")]);
    assert_eq!(spans.len(), 1);
    assert_eq!(
        spans[0].style.bg,
        text_highlight_style(TextHighlightKind::OtherMention).bg
    );
    assert_ne!(
        spans[0].style.bg,
        theme::current()
            .style(theme::HighlightGroup::InlineTimestamp)
            .bg
    );
}

#[test]
fn message_timestamps_remain_literal_inside_markdown_code() {
    let timestamp = 1_735_689_600;
    let message = message_with_content(Some(format!(
        "outside <t:{timestamp}:d>\ninline `<t:{timestamp}:d>`\n```text\n<t:{timestamp}:d>\n```"
    )));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    let timestamp_markup = format!("<t:{timestamp}:d>");

    assert_eq!(
        line_texts(&lines)
            .iter()
            .filter(|line| line.contains(&timestamp_markup))
            .count(),
        2
    );
    assert!(line_texts(&lines)[0].starts_with("outside "));
    assert!(!line_texts(&lines)[0].contains("<t:"));
    let timestamp_background = theme::current()
        .style(theme::HighlightGroup::InlineTimestamp)
        .bg;
    assert_eq!(
        lines
            .iter()
            .flat_map(MessageContentLine::spans)
            .filter(|span| span.style.bg == timestamp_background)
            .count(),
        1
    );
}

#[test]
fn attachment_summary_uses_own_accent_line_after_text_content() {
    let message = message_with_attachment(Some("look".to_owned()), image_attachment());
    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["look", "[image: cat.png] 640x480"]);
    assert_eq!(
        lines[1].style,
        theme::current().style(theme::HighlightGroup::MessageAttachment)
    );
}

#[test]
fn edited_message_appends_dim_italic_marker_to_content() {
    let mut message = message_with_content(Some("hello".to_owned()));
    message.edited_timestamp = Some("2026-05-07T12:34:56.000000+00:00".to_owned());

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["hello (edited)"]);
    let marker = lines[0]
        .spans()
        .into_iter()
        .find(|span| span.content == " (edited)")
        .expect("edited marker span should be present");
    assert_eq!(marker.style.fg, None);
    assert!(marker.style.add_modifier.contains(Modifier::DIM));
    assert!(marker.style.add_modifier.contains(Modifier::ITALIC));
}

#[test]
fn attachment_summary_renders_multiple_attachments_one_per_line() {
    let mut message = message_with_attachment(Some("look".to_owned()), image_attachment());
    message.attachments.push(file_attachment());

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(
        line_texts(&lines),
        vec!["look", "[image: cat.png] 640x480", "[file: notes.txt]"]
    );
    assert_eq!(
        lines[1].style,
        theme::current().style(theme::HighlightGroup::MessageAttachment)
    );
    assert_eq!(
        lines[2].style,
        theme::current().style(theme::HighlightGroup::MessageAttachment)
    );
}

#[test]
fn message_content_lines_render_discord_embed_preview() {
    let mut message = message_with_content(Some(
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ".to_owned(),
    ));
    message.embeds = vec![youtube_embed()];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);

    assert_eq!(
        line_texts(&lines),
        vec![
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "  ▎ YouTube",
            "  ▎ Example Video",
            "  ▎ A video description",
        ]
    );
    assert_eq!(lines[1].style.fg, None);
    assert!(lines[1].style.add_modifier.contains(Modifier::DIM));
    assert!(lines[2].style.add_modifier.contains(Modifier::BOLD));
    assert_eq!(lines[2].style.fg, Some(Color::Blue));
    let marker_spans = lines[1].spans();
    assert_eq!(marker_spans[0].content.as_ref(), "  ▎ ");
    assert_eq!(marker_spans[0].style.fg, Some(Color::Rgb(255, 0, 0)));
    assert!(
        !marker_spans[0]
            .style
            .add_modifier
            .contains(Modifier::UNDERLINED)
    );

    message.embeds[0].color = None;
    let custom = theme::Theme::default().with_style(
        theme::HighlightGroup::EmbedGutter,
        Style::default().fg(Color::LightMagenta),
    );
    theme::with_test_theme(custom, || {
        let fallback_lines = format_message_content_lines(&message, &DashboardState::new(), 80);
        assert_eq!(
            fallback_lines[1].spans()[0].style.fg,
            Some(Color::LightMagenta)
        );
    });

    message.embeds[0].color = Some(0);
    let black_lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    assert_eq!(
        black_lines[1].spans()[0].style.fg,
        Some(Color::Rgb(0, 0, 0))
    );
}

#[test]
fn message_embed_url_underlines_url_text() {
    let mut message = message_with_content(Some("watch this".to_owned()));
    let mut embed = youtube_embed();
    embed.description = None;
    embed.image_url = None;
    message.embeds = vec![embed];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    let url_spans = lines[3].spans();

    assert_eq!(
        line_texts(&lines),
        vec![
            "watch this",
            "  ▎ YouTube",
            "  ▎ Example Video",
            "  ▎ https://www.youtube.com/watch?v=dQw4w9WgXcQ",
        ]
    );
    assert_eq!(url_spans[0].content.as_ref(), "  ▎ ");
    assert_eq!(url_spans[0].style.fg, Some(Color::Rgb(255, 0, 0)));
    assert_eq!(
        url_spans[1].content.as_ref(),
        "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
    );
    assert!(
        url_spans[1]
            .style
            .add_modifier
            .contains(Modifier::UNDERLINED)
    );
}

#[test]
fn message_embed_renders_documented_link_targets_and_media_descriptions() {
    let mut message = message_with_content(Some("watch this".to_owned()));
    message.embeds = vec![EmbedInfo {
        provider_name: Some("Provider".to_owned()),
        provider_url: Some("https://provider.example".to_owned()),
        author_name: Some("Uploader".to_owned()),
        author_url: Some("https://provider.example/uploader".to_owned()),
        thumbnail_url: Some("https://cdn.example/thumb.png".to_owned()),
        thumbnail_description: Some("Small preview".to_owned()),
        image_url: Some("https://cdn.example/image.png".to_owned()),
        image_description: Some("Main diagram".to_owned()),
        video_url: Some("https://cdn.example/video.mp4".to_owned()),
        video_description: Some("Video walkthrough".to_owned()),
        ..EmbedInfo::test()
    }];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 120);
    let texts = line_texts(&lines);

    assert!(texts.contains(&"  ▎ Provider · https://provider.example"));
    assert!(texts.contains(&"  ▎ Uploader · https://provider.example/uploader"));
    assert!(texts.contains(&"  ▎ [thumbnail: Small preview]"));
    assert!(texts.contains(&"  ▎ [image: Main diagram]"));
    assert!(texts.contains(&"  ▎ [video: Video walkthrough]"));
}

#[test]
fn message_embed_groups_documented_inline_fields() {
    let mut message = message_with_content(Some("stats".to_owned()));
    message.embeds = vec![EmbedInfo {
        fields: vec![
            crate::discord::EmbedFieldInfo {
                name: "Duration".to_owned(),
                value: "3:33".to_owned(),
                inline: true,
            },
            crate::discord::EmbedFieldInfo {
                name: "Quality".to_owned(),
                value: "HD".to_owned(),
                inline: true,
            },
            crate::discord::EmbedFieldInfo {
                name: "Notes".to_owned(),
                value: "Full description".to_owned(),
                inline: false,
            },
        ],
        ..EmbedInfo::test()
    }];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 120);

    assert_eq!(
        line_texts(&lines),
        vec![
            "stats",
            "  ▎ Duration: 3:33 │ Quality: HD",
            "  ▎ Notes",
            "  ▎ Full description",
        ]
    );
}

#[test]
fn duplicate_embed_urls_render_text_once_but_keep_distinct_media() {
    let mut message = message_with_content(Some("link".to_owned()));
    message.embeds = vec![
        EmbedInfo {
            title: Some("Primary embed".to_owned()),
            url: Some("https://example.com/article".to_owned()),
            image_url: Some("https://example.com/one.png".to_owned()),
            ..EmbedInfo::test()
        },
        EmbedInfo {
            title: Some("Duplicate text".to_owned()),
            url: Some("https://example.com/article".to_owned()),
            image_url: Some("https://example.com/two.png".to_owned()),
            ..EmbedInfo::test()
        },
        EmbedInfo {
            url: Some("https://example.com/article".to_owned()),
            image_url: Some("https://example.com/two.png".to_owned()),
            ..EmbedInfo::test()
        },
    ];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 120);
    let text = line_texts(&lines).join("\n");
    let previews = message.inline_previews();

    assert!(text.contains("Primary embed"));
    assert!(!text.contains("Duplicate text"));
    assert_eq!(previews.len(), 2);
    assert_eq!(previews[0].url, "https://example.com/one.png");
    assert_eq!(previews[1].url, "https://example.com/two.png");
}

#[test]
fn message_embed_renders_tweet_description_as_readable_text() {
    let mut message = message_with_content(Some(
        "Fx'ed that for you! https://www.fxtwitter.com/MikeReiss/status/2054582956438524124"
            .to_owned(),
    ));
    let mut embed = youtube_embed();
    embed.color = Some(0x6364ff);
    embed.provider_name = None;
    embed.author_name = Some("Mike Reiss (@MikeReiss)".to_owned());
    embed.title = None;
    embed.description = Some(
        "Patriots rookie Quintayvious Hutchins \\(seventh round, Boston College\\) was arraigned\\.\n\u{fe00}\n**[💬](https://x.com/intent/tweet?in_reply_to=1) 2 [🔁](https://x.com/intent/retweet?tweet_id=1) 11 [❤️](https://x.com/intent/like?tweet_id=1) 44 👁️ 12\\.4K **"
            .to_owned(),
    );
    embed.footer_text = Some("FxTwitter".to_owned());
    embed.url = Some("https://www.fxtwitter.com/MikeReiss/status/2054582956438524124".to_owned());
    message.embeds = vec![embed];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 120);
    let texts = line_texts(&lines);

    assert!(texts.contains(&"  ▎ Mike Reiss (@MikeReiss)"));
    assert!(texts.contains(
        &"  ▎ Patriots rookie Quintayvious Hutchins (seventh round, Boston College) was arraigned."
    ));
    assert!(texts.contains(&"  ▎ 💬 2 🔁 11 ❤️ 44 👁️ 12.4K "));
    assert!(texts.contains(&"  ▎ FxTwitter"));
}

#[test]
fn message_content_applies_supported_markdown_formatting() {
    let message = message_with_content(Some(
            "# Project Update\n## Highlights\n### Detail\nMessage body\n> Keep the layout calm\n>\nNext paragraph\n- First action\n* Alternate action\nUse **bold**, *italic*, _under italic_, ***both***, `code`, and snake_case text\n```rust\nlet answer = 42;\n**not bold in code**\n```\nAfter\n```css\nTEST```\n\n```cs\nsadfasdf\n```\n\n```css\nzdasfffaewfewf\n\n```"
            .to_owned(),
    ));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(
        line_texts(&lines),
        vec![
            "# Project Update",
            "## Highlights",
            "### Detail",
            "Message body",
            "▎ Keep the layout calm",
            "▎ ",
            "Next paragraph",
            "• First action",
            "• Alternate action",
            "Use bold, italic, under italic, both, code, and snake_case text",
            "╭─ rust ───────────────╮",
            "│ let answer = 42;     │",
            "│ **not bold in code** │",
            "╰──────────────────────╯",
            "After",
            "╭─ css ╮",
            "│ TEST │",
            "╰──────╯",
            "",
            "╭─ cs ─────╮",
            "│ sadfasdf │",
            "╰──────────╯",
            "",
            "╭─ css ──────────╮",
            "│ zdasfffaewfewf │",
            "│                │",
            "╰────────────────╯",
        ]
    );

    assert_eq!(lines[0].style.fg, Some(Color::Cyan));
    assert!(lines[0].style.add_modifier.contains(Modifier::BOLD));
    assert!(lines[1].style.add_modifier.contains(Modifier::BOLD));
    assert!(lines[1].style.add_modifier.contains(Modifier::UNDERLINED));
    assert!(lines[2].style.add_modifier.contains(Modifier::BOLD));
    assert_eq!(lines[4].style.fg, Some(Color::DarkGray));
    assert_eq!(
        lines[14].style,
        theme::current().style(theme::HighlightGroup::MessageBody)
    );

    let h1_spans = lines[0].spans();
    assert_eq!(h1_spans[0].content.as_ref(), "# ");
    assert_eq!(h1_spans[0].style.fg, Some(Color::DarkGray));

    let h2_spans = lines[1].spans();
    assert_eq!(h2_spans[0].content.as_ref(), "## ");
    assert_eq!(h2_spans[0].style.fg, Some(Color::DarkGray));

    let h3_spans = lines[2].spans();
    assert_eq!(h3_spans[0].content.as_ref(), "### ");
    assert_eq!(h3_spans[0].style.fg, Some(Color::DarkGray));

    let quote_spans = lines[4].spans();
    assert_eq!(quote_spans[0].content.as_ref(), "▎ ");
    assert_eq!(quote_spans[0].style.fg, Some(Color::DarkGray));

    for line in [&lines[7], &lines[8]] {
        let bullet_spans = line.spans();
        assert_eq!(bullet_spans[0].content.as_ref(), "• ");
        assert_eq!(bullet_spans[0].style.fg, Some(Color::DarkGray));
    }

    let inline_spans = lines[9].spans();
    let bold = inline_spans
        .iter()
        .find(|span| span.content == "bold")
        .expect("bold span should be present");
    assert!(bold.style.add_modifier.contains(Modifier::BOLD));

    let italic = inline_spans
        .iter()
        .find(|span| span.content == "italic")
        .expect("italic span should be present");
    assert!(italic.style.add_modifier.contains(Modifier::ITALIC));

    let under_italic = inline_spans
        .iter()
        .find(|span| span.content == "under italic")
        .expect("underscore italic span should be present");
    assert!(under_italic.style.add_modifier.contains(Modifier::ITALIC));

    let bold_italic = inline_spans
        .iter()
        .find(|span| span.content == "both")
        .expect("bold italic span should be present");
    assert!(bold_italic.style.add_modifier.contains(Modifier::BOLD));
    assert!(bold_italic.style.add_modifier.contains(Modifier::ITALIC));

    let code = inline_spans
        .iter()
        .find(|span| span.content == "code")
        .expect("code span should be present");
    assert_eq!(code.style.fg, Some(Color::Rgb(255, 165, 0)));
    assert_eq!(code.style.bg, None);

    assert_eq!(
        lines[10].style.fg,
        theme::current().style(theme::HighlightGroup::Border).fg
    );
    assert_eq!(
        lines[13].style.fg,
        theme::current().style(theme::HighlightGroup::Border).fg
    );
    assert!(lines[10].style.add_modifier.contains(Modifier::DIM));
    assert!(lines[13].style.add_modifier.contains(Modifier::DIM));

    let code_line = lines[11].spans();
    assert_eq!(
        code_line,
        vec![
            ratatui::text::Span::from("│ ")
                .fg(theme::current().foreground(theme::HighlightGroup::Border))
                .dim(),
            ratatui::text::Span::from("let").fg(Color::Rgb(180, 142, 173)),
            ratatui::text::Span::from(" answer ").fg(Color::Rgb(192, 197, 206)),
            ratatui::text::Span::from("=").fg(Color::Rgb(192, 197, 206)),
            ratatui::text::Span::from(" ").fg(Color::Rgb(192, 197, 206)),
            ratatui::text::Span::from("42").fg(Color::Rgb(208, 135, 112)),
            ratatui::text::Span::from(";").fg(Color::Rgb(192, 197, 206)),
            ratatui::text::Span::from("    ").dark_gray().dim(),
            ratatui::text::Span::from(" │")
                .fg(theme::current().foreground(theme::HighlightGroup::Border))
                .dim()
        ]
    );

    let literal_code_line = lines[12].spans();
    assert_eq!(literal_code_line[1].content.as_ref(), "*");
    assert!(
        !literal_code_line
            .iter()
            .any(|span| span.style.add_modifier.contains(Modifier::BOLD))
    );

    let mut quote = message_with_content(Some("> hello <@10>".to_owned()));
    quote.mentions = vec![mention_info(10, "alice")];
    let quote_lines = format_message_content_lines(&quote, &DashboardState::new(), 200);
    let mention = quote_lines[0]
        .spans()
        .into_iter()
        .find(|span| span.content == "@alice")
        .expect("mention span should survive quote formatting");
    assert_eq!(
        mention.style.fg,
        text_highlight_style(TextHighlightKind::OtherMention).fg
    );

    let emoji = message_with_content(Some("- <:party:99> party".to_owned()));
    let loaded_urls = vec!["https://cdn.discordapp.com/emojis/99.png".to_owned()];
    let emoji_lines = format_message_content_lines_with_loaded_custom_emoji_urls(
        &emoji,
        &DashboardState::new(),
        200,
        &loaded_urls,
    );
    assert_eq!(emoji_lines[0].image_slots[0].col, 2);
    assert_eq!(emoji_lines[0].image_slots[0].byte_start, "• ".len());

    let wrapped = message_with_content(Some("**abcdef**".to_owned()));
    let wrapped_lines = format_message_content_lines(&wrapped, &DashboardState::new(), 3);
    assert_eq!(line_texts(&wrapped_lines), vec!["abc", "def"]);
    assert!(
        wrapped_lines
            .iter()
            .all(|line| line.spans()[0].style.add_modifier.contains(Modifier::BOLD))
    );

    let mut mention = message_with_content(Some("**<@10>**".to_owned()));
    mention.mentions = vec![mention_info(10, "alice")];
    let mention_lines = format_message_content_lines(&mention, &DashboardState::new(), 200);
    let mention_span = mention_lines[0]
        .spans()
        .into_iter()
        .find(|span| span.content == "@alice")
        .expect("mention span should survive inline formatting");
    assert!(mention_span.style.add_modifier.contains(Modifier::BOLD));
    assert_eq!(
        mention_span.style.fg,
        text_highlight_style(TextHighlightKind::OtherMention).fg
    );

    let emoji = message_with_content(Some("**<:party:99>**".to_owned()));
    let emoji_lines = format_message_content_lines_with_loaded_custom_emoji_urls(
        &emoji,
        &DashboardState::new(),
        200,
        &loaded_urls,
    );
    assert_eq!(line_texts(&emoji_lines), vec!["  "]);
    assert_eq!(emoji_lines[0].image_slots[0].col, 0);
    assert_eq!(emoji_lines[0].image_slots[0].byte_start, 0);
    assert_eq!(
        emoji_lines[0].image_slots[0].image_size,
        EmojiImageSize::Compact
    );

    let quote = message_with_content(Some("> **bold quote**".to_owned()));
    let quote_lines = format_message_content_lines(&quote, &DashboardState::new(), 200);
    let quote_span = quote_lines[0]
        .spans()
        .into_iter()
        .find(|span| span.content == "bold quote")
        .expect("inline bold span should survive quote formatting");
    assert_eq!(quote_span.style.fg, Some(Color::DarkGray));
    assert!(quote_span.style.add_modifier.contains(Modifier::BOLD));

    let lines = format_message_content_lines(
        &message_with_content(Some("```\nabcdefghijkl\n```".to_owned())),
        &DashboardState::new(),
        9,
    );
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭───────╮",
            "│ abcde │",
            "│ fghij │",
            "│ kl    │",
            "╰───────╯",
        ]
    );
    assert_eq!(lines[1].spans()[1].style.fg, None);

    let lines = format_message_content_lines(
        &message_with_content(Some("```".to_owned())),
        &DashboardState::new(),
        200,
    );
    assert_eq!(line_texts(&lines), vec!["```"]);
    assert_eq!(
        lines[0].style,
        theme::current().style(theme::HighlightGroup::MessageBody)
    );

    let lines = format_message_content_lines(
        &message_with_content(Some("```\none\n\nthree\n```".to_owned())),
        &DashboardState::new(),
        200,
    );
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭───────╮",
            "│ one   │",
            "│       │",
            "│ three │",
            "╰───────╯",
        ]
    );

    let lines = format_message_content_lines(
        &message_with_content(Some("```\n漢字仮名交じ\n```".to_owned())),
        &DashboardState::new(),
        10,
    );
    assert_eq!(
        line_texts(&lines),
        vec!["╭────────╮", "│ 漢字仮 │", "│ 名交じ │", "╰────────╯",]
    );

    let lines = format_message_content_lines_with_loaded_custom_emoji_urls(
        &message_with_content(Some("```\n- not a bullet\n<:party:99>\n```".to_owned())),
        &DashboardState::new(),
        200,
        &loaded_urls,
    );
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭────────────────╮",
            "│ - not a bullet │",
            "│ :party:        │",
            "╰────────────────╯",
        ]
    );
    assert!(lines.iter().all(|line| line.image_slots.is_empty()));
    assert_eq!(lines[1].spans()[1].style.fg, None);
}

#[test]
fn discord_code_delimiters_render_without_residual_backticks() {
    let state = DashboardState::new();
    let message = message_with_content(Some("```hello world```\nafter\n```\nlast```".to_owned()));
    let lines = format_message_content_lines(&message, &state, 80);
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭─────────────╮",
            "│ hello world │",
            "╰─────────────╯",
            "after",
            "╭──────╮",
            "│ last │",
            "╰──────╯",
        ]
    );
    assert_eq!(
        lines[0].style,
        theme::current().style(theme::HighlightGroup::CodeBlockBorder)
    );

    for (input, expected) in [
        ("`hello world`", "hello world"),
        ("``hello world``", "hello world"),
        ("``a ` **b**``", "a ` **b**"),
        (r"`a\*b\*`", r"a\*b\*"),
        (r"``a\*b\*``", r"a\*b\*"),
    ] {
        let message = message_with_content(Some(input.to_owned()));
        let lines = format_message_content_lines(&message, &state, 80);
        assert_eq!(line_texts(&lines), vec![expected], "{input}");
        let spans = lines[0].spans();
        assert_eq!(spans.len(), 1, "{input}");
        assert_eq!(
            spans[0].style,
            theme::current().style(theme::HighlightGroup::InlineCode)
        );
    }
    for input in ["``hello`", "`hello``", "``hello", "```hello"] {
        let message = message_with_content(Some(input.to_owned()));
        let lines = format_message_content_lines(&message, &state, 80);
        assert_eq!(line_texts(&lines), vec![input]);
        assert!(
            lines[0].spans().iter().all(
                |span| span.style == theme::current().style(theme::HighlightGroup::MessageBody)
            )
        );
    }
}

#[test]
fn unclosed_code_fences_preserve_text_and_mention_metadata() {
    for input in [
        "```rs",
        "```rs\n",
        "```rs\npub fn main",
        "```rs\npub fn main\n漢 <@10>\nafter",
    ] {
        let mut message = message_with_content(Some(input.to_owned()));
        message.mentions = vec![mention_info(10, "alice")];
        let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
        let expected = input.replace("<@10>", "@alice");
        assert_eq!(line_texts(&lines), expected.split('\n').collect::<Vec<_>>());
        assert!(
            lines
                .iter()
                .flat_map(MessageContentLine::spans)
                .all(|span| span.style.fg
                    != theme::current().style(theme::HighlightGroup::InlineCode).fg)
        );
        if input.contains("<@10>") {
            let mention = lines[2]
                .spans()
                .into_iter()
                .find(|span| span.content == "@alice")
                .expect("resolved mention");
            assert_eq!(
                mention.style.bg,
                text_highlight_style(TextHighlightKind::OtherMention).bg
            );
        }
    }
}

#[test]
fn message_timestamp_scanner_matches_discord_code_delimiters() {
    let timestamp = 1_735_689_600;
    let markup = format!("<t:{timestamp}:d>");
    let expected = chrono::DateTime::from_timestamp(timestamp, 0)
        .expect("static timestamp is valid")
        .with_timezone(&chrono::Local)
        .format("%m/%d/%Y")
        .to_string();
    let message = message_with_content(Some(format!(
        "{markup}\n``{markup}`` {markup}\n```{markup}```\n{markup}\n```rs\n{markup}"
    )));
    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    assert_eq!(
        line_texts(&lines),
        vec![
            expected.clone(),
            format!("{markup} {expected}"),
            "╭──────────────────╮".to_owned(),
            format!("│ {markup} │"),
            "╰──────────────────╯".to_owned(),
            expected.clone(),
            "```rs".to_owned(),
            expected,
        ]
    );
    let timestamp_style = theme::current().style(theme::HighlightGroup::InlineTimestamp);
    assert_eq!(
        lines
            .iter()
            .flat_map(MessageContentLine::spans)
            .filter(|span| span.style.bg == timestamp_style.bg)
            .count(),
        4
    );
}

#[test]
fn fenced_code_block_preserves_space_indentation() {
    let message = message_with_content(Some("```\nfunc f() {\n    return\n}\n```".to_owned()));
    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭────────────╮",
            "│ func f() { │",
            "│     return │",
            "│ }          │",
            "╰────────────╯",
        ]
    );
}

#[test]
fn fenced_code_block_expands_tabs_at_display_column_stops() {
    let message = message_with_content(Some(
        "```\nfunc f() {\n\tif ok {\n\t\treturn\n\t}\n}\na\tX\nab\tX\nabcd\tX\n漢\tX\n👩‍💻\tX\n```"
            .to_owned(),
    ));
    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
    assert_eq!(
        line_texts(&lines),
        vec![
            "╭────────────────╮",
            "│ func f() {     │",
            "│     if ok {    │",
            "│         return │",
            "│     }          │",
            "│ }              │",
            "│ a   X          │",
            "│ ab  X          │",
            "│ abcd    X      │",
            "│ 漢  X          │",
            "│ 👩‍💻  X          │",
            "╰────────────────╯",
        ]
    );
}

#[test]
fn fenced_code_block_preserves_tab_sensitive_syntax_highlighting() {
    let message = message_with_content(Some(
        "```make\ntarget:\n\t@echo one\n    @echo two\n```".to_owned(),
    ));
    let lines = format_message_content_lines(&message, &DashboardState::new(), 80);

    let recipe_echo = lines[2]
        .spans()
        .into_iter()
        .find(|span| span.content == "echo")
        .expect("tab-indented recipe should use shell highlighting");
    let inconsistent_echo = lines[3]
        .spans()
        .into_iter()
        .find(|span| span.content == "echo two")
        .expect("space-indented recipe should keep inconsistent highlighting");

    assert_ne!(recipe_echo.style.fg, inconsistent_echo.style.fg);
}

#[test]
fn wrapped_markdown_bullets_use_indented_continuation_lines() {
    let message = message_with_content(Some("- alpha beta\n* gamma delta".to_owned()));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 7);

    assert_eq!(
        line_texts(&lines),
        vec!["• alpha", "  beta", "• gamma", "  delta"]
    );

    for index in [0, 2] {
        assert_eq!(lines[index].spans()[0].content.as_ref(), "• ");
    }
    for index in [1, 3] {
        assert_eq!(lines[index].spans()[0].content.as_ref(), "  ");
    }
}

#[test]
fn markdown_colors_follow_theme_groups() {
    let message = message_with_content(Some(
        "# one\n## two\n### three\n> quote\n- bullet".to_owned(),
    ));
    let custom = theme::Theme::default()
        .with_style(
            theme::HighlightGroup::MessageBody,
            Style::default().fg(Color::White).bg(Color::Blue),
        )
        .with_style(
            theme::HighlightGroup::MarkdownHeading1,
            Style::default().fg(Color::LightRed),
        )
        .with_style(
            theme::HighlightGroup::MarkdownHeading2,
            Style::default().fg(Color::LightGreen),
        )
        .with_style(
            theme::HighlightGroup::MarkdownHeading3,
            Style::default().fg(Color::LightBlue),
        )
        .with_style(
            theme::HighlightGroup::MarkdownQuote,
            Style::default().fg(Color::Magenta),
        )
        .with_style(
            theme::HighlightGroup::MarkdownMarker,
            Style::default().fg(Color::Yellow),
        );

    theme::with_test_theme(custom, || {
        let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

        assert_eq!(lines[0].style.fg, Some(Color::LightRed));
        assert_eq!(lines[1].style.fg, Some(Color::LightGreen));
        assert_eq!(lines[2].style.fg, Some(Color::LightBlue));
        assert_eq!(lines[3].style.fg, Some(Color::Magenta));
        assert_eq!(lines[4].style.fg, Some(Color::White));
        for line in &lines {
            assert_eq!(line.style.bg, Some(Color::Blue));
            assert_eq!(line.spans()[0].style.fg, Some(Color::Yellow));
        }
    });
}

#[test]
fn message_content_resolves_user_mentions_by_precedence() {
    // The nick carried on the message wins over the cached member alias, which
    // wins over the mention's own display name. With no source at all the
    // markup has to stay raw rather than inventing a name.
    let cases = [
        (
            "cached member only",
            Vec::new(),
            Some("alice"),
            "hello @alice",
        ),
        (
            "mention metadata only",
            vec![mention_info(10, "alice")],
            None,
            "hello @alice",
        ),
        ("no source", Vec::new(), None, "hello <@10>"),
        (
            "cached alias beats metadata",
            vec![mention_info(10, "username")],
            Some("server alias"),
            "hello @server alias",
        ),
        (
            "message nick beats cached alias",
            vec![mention_info_with_nick(10, "server alias")],
            Some("username"),
            "hello @server alias",
        ),
    ];

    for (name, mentions, member_alias, expected) in cases {
        let mut message = message_with_content(Some("hello <@10>".to_owned()));
        message.mentions = mentions;
        let state = match member_alias {
            Some(alias) => state_with_member(10, alias),
            None => DashboardState::new(),
        };

        let lines = format_message_content_lines(&message, &state, 200);

        assert_eq!(line_texts(&lines), vec![expected], "{name}");
    }
}

#[test]
fn message_content_preserves_literal_mention_names_with_markdown_escapes() {
    for (name, content, expected, bold) in [
        (r"a\!b", r"\*hello <@10>\*", r"*hello @a\!b*", false),
        (
            r"a\!b",
            r"**hello <@10> \* world**",
            r"hello @a\!b * world",
            true,
        ),
        (r"a\*b\*", "**hello <@10>**", r"hello @a\*b\*", true),
        (r"a\", "**hello <@10>**", r"hello @a\", true),
        ("a``b", "``hello <@10> world``", "hello @a``b world", false),
    ] {
        let mut message = message_with_content(Some(content.to_owned()));
        message.mentions = vec![mention_info(10, name)];

        let lines = format_message_content_lines(&message, &DashboardState::new(), 200);
        let spans = lines[0].spans();

        assert_eq!(line_texts(&lines), vec![expected], "{content}: {name}");
        let expected_mention = format!("@{name}");
        let mention = spans
            .iter()
            .find(|span| span.content.as_ref() == expected_mention)
            .expect("literal mention keeps its own highlight");
        assert_eq!(mention.style.add_modifier.contains(Modifier::BOLD), bold);
    }
}

#[test]
fn message_content_highlights_current_user_mentions() {
    let mut message = message_with_content(Some("hello <@10>".to_owned()));
    message.mentions = vec![mention_info(10, "username")];
    let mut state = state_with_member(10, "server alias");
    state.push_event(AppEvent::Ready {
        user: "server alias".to_owned(),
        user_id: Some(Id::new(10)),
    });

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["  oooo  neo 00:00", "  oooo  hello @server alias", ""]
    );
    assert_eq!(lines[1].spans[2].content.as_ref(), "@server alias");
    assert_eq!(
        lines[1].spans[2].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg
    );
}

#[test]
fn message_content_highlights_other_user_mentions_with_softer_color() {
    // Discord still paints non-self mentions, just with a calmer tint than
    // the gold "you" highlight, so the user can tell whether they were the
    // one being pinged at a glance.
    let mut message = message_with_content(Some("hello <@10>".to_owned()));
    message.mentions = vec![mention_info(10, "alice")];
    let mut state = DashboardState::new();
    state.push_event(AppEvent::Ready {
        user: "neo".to_owned(),
        user_id: Some(Id::new(99)),
    });

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["  oooo  neo 00:00", "  oooo  hello @alice", ""]
    );
    assert_eq!(lines[1].spans[2].content.as_ref(), "@alice");
    assert_eq!(
        lines[1].spans[2].style.fg,
        text_highlight_style(TextHighlightKind::OtherMention).fg
    );
    assert_ne!(
        lines[1].spans[2].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg,
        "other-user mentions must not look like a self-mention notification"
    );
}

#[test]
fn message_content_highlights_detected_urls() {
    let message = message_with_content(Some(
        "open https://thisis.com/a.test?with=querystrings#page now".to_owned(),
    ));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(
        line_texts(&lines),
        vec!["open https://thisis.com/a.test?with=querystrings#page now"]
    );
    assert_eq!(
        lines[0].spans()[1].content.as_ref(),
        "https://thisis.com/a.test?with=querystrings#page"
    );
    assert_eq!(
        lines[0].spans()[1].style.fg,
        text_highlight_style(TextHighlightKind::Url).fg
    );
    assert!(
        lines[0].spans()[1]
            .style
            .add_modifier
            .contains(Modifier::UNDERLINED)
    );
}

#[test]
fn message_content_highlights_markdown_link_urls() {
    let message = message_with_content(Some(
        "[Tweet](<https://x.com/i/status/2055068765671305537>)".to_owned(),
    ));

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);
    let spans = lines[0].spans();

    let url_span = spans
        .iter()
        .find(|span| span.content.as_ref() == "https://x.com/i/status/2055068765671305537")
        .expect("markdown link URL is rendered as its own span");

    assert!(url_span.style.add_modifier.contains(Modifier::UNDERLINED));
}

#[test]
fn message_url_actions_match_links_after_markdown_escapes() {
    for (content, expected_text, expected_url) in [
        (r"https\://example.com", "https://example.com", None),
        (
            r"\! https://example.com/a\_b",
            r"! https://example.com/a\_b",
            Some(r"https://example.com/a\_b"),
        ),
        (
            r"**open https://example.com/a\_b now**",
            r"open https://example.com/a\_b now",
            Some(r"https://example.com/a\_b"),
        ),
    ] {
        let message = message_with_content(Some(content.to_owned()));
        let mut state = state_with_message_id(Id::new(1), content);
        state.focus_pane(FocusPane::Messages);

        let lines = format_message_content_lines(&message, &state, 200);
        let spans = lines[0].spans();
        let link_spans = spans
            .iter()
            .filter(|span| span.style.add_modifier.contains(Modifier::UNDERLINED))
            .map(|span| span.content.as_ref())
            .collect::<Vec<_>>();

        assert_eq!(line_texts(&lines), vec![expected_text], "{content}");
        assert_eq!(
            link_spans,
            expected_url.into_iter().collect::<Vec<_>>(),
            "{content}"
        );
        assert_eq!(
            state.direct_open_selected_message_url(),
            expected_url.map(|url| crate::discord::AppCommand::OpenUrl {
                url: url.to_owned(),
            }),
            "{content}",
        );
    }
}

#[test]
fn message_content_highlights_broadcast_mentions_for_current_user() {
    for keyword in ["@everyone", "@here"] {
        let mut message = message_with_content(Some(format!("ping {keyword}")));
        message.mention_everyone = true;
        let mut state = DashboardState::new();
        state.push_event(AppEvent::Ready {
            user: "neo".to_owned(),
            user_id: Some(Id::new(99)),
        });

        let lines = message_item_lines(
            message.author.clone(),
            message_author_style(None),
            "00:00".to_owned(),
            format_message_content_lines(&message, &state, 200),
            40,
            0,
            None,
            0,
        );

        assert_eq!(
            line_texts_from_ratatui(&lines),
            vec![
                "  oooo  neo 00:00".to_owned(),
                format!("  oooo  ping {keyword}"),
                String::new()
            ]
        );
        assert_eq!(lines[1].spans[2].content.as_ref(), keyword);
        assert_eq!(
            lines[1].spans[2].style.fg,
            text_highlight_style(TextHighlightKind::SelfMention).fg
        );
    }
}

#[test]
fn message_content_highlights_mixed_everyone_and_direct_mentions_in_order() {
    let mut message = message_with_content(Some("@everyone hello <@10>".to_owned()));
    message.mentions = vec![mention_info(10, "neo")];
    message.mention_everyone = true;
    let mut state = DashboardState::new();
    state.push_event(AppEvent::Ready {
        user: "neo".to_owned(),
        user_id: Some(Id::new(10)),
    });

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["  oooo  neo 00:00", "  oooo  @everyone hello @neo", ""]
    );
    assert_eq!(lines[1].spans[1].content.as_ref(), "@everyone");
    assert_eq!(lines[1].spans[3].content.as_ref(), "@neo");
    assert_eq!(
        lines[1].spans[1].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg
    );
    assert_eq!(
        lines[1].spans[3].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg
    );
}

#[test]
fn message_content_highlights_role_mentions_with_role_name() {
    let message = message_with_content(Some("hello <@&10>".to_owned()));
    let state = state_with_role(10, "moderators", Some(0x123456));

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["  oooo  neo 00:00", "  oooo  hello @moderators", ""]
    );
    assert_eq!(lines[1].spans[2].content.as_ref(), "@moderators");
    assert_eq!(
        lines[1].spans[2].style.fg,
        Some(Color::Rgb(0x12, 0x34, 0x56))
    );
    assert_eq!(
        lines[1].spans[2].style.bg,
        Some(Color::Rgb(0x07, 0x14, 0x22))
    );

    let light_background = theme::Theme::default().with_style(
        theme::HighlightGroup::Normal,
        Style::default().bg(Color::Rgb(0xFF, 0xFF, 0xFF)),
    );
    theme::with_test_theme(light_background, || {
        let lines = format_message_content_lines(&message, &state, 200);
        let mention = lines[0]
            .spans()
            .into_iter()
            .find(|span| span.content.as_ref() == "@moderators")
            .expect("colored role mention span");
        assert_eq!(mention.style.bg, Some(Color::Rgb(0xA0, 0xAD, 0xBB)));
    });

    let custom = theme::Theme::default().with_style(
        theme::HighlightGroup::MentionRole,
        Style::default()
            .fg(Color::Red)
            .bg(Color::LightMagenta)
            .add_modifier(Modifier::BOLD),
    );
    theme::with_test_theme(custom, || {
        let lines = format_message_content_lines(&message, &state, 200);
        let mention = lines[0]
            .spans()
            .into_iter()
            .find(|span| span.content.as_ref() == "@moderators")
            .expect("colored role mention span");
        assert_eq!(mention.style.fg, Some(Color::Rgb(0x12, 0x34, 0x56)));
        assert_eq!(mention.style.bg, Some(Color::LightMagenta));
        assert!(mention.style.add_modifier.contains(Modifier::BOLD));
    });

    let mut options = crate::config::ThemeOptions::default();
    options
        .highlight_mut(theme::HighlightGroup::MentionRole)
        .background = Some("none".to_owned());
    let cleared = theme::Theme::from_options(&options, &mut Vec::new());
    theme::with_test_theme(cleared, || {
        let lines = format_message_content_lines(&message, &state, 200);
        let mention = lines[0]
            .spans()
            .into_iter()
            .find(|span| span.content.as_ref() == "@moderators")
            .expect("colored role mention span");
        assert_eq!(mention.style.fg, Some(Color::Rgb(0x12, 0x34, 0x56)));
        assert_eq!(mention.style.bg, None);
    });

    let uncolored = state_with_role(10, "moderators", None);
    let lines = format_message_content_lines(&message, &uncolored, 200);
    let mention = lines[0]
        .spans()
        .into_iter()
        .find(|span| span.content.as_ref() == "@moderators")
        .expect("resolved role mention should have its own span");
    assert_eq!(
        mention.style.fg,
        text_highlight_style(TextHighlightKind::OtherMention).fg
    );
    assert_eq!(mention.style.bg, Some(Color::Rgb(40, 50, 92)));
}

#[test]
fn message_content_highlights_current_user_role_mentions_as_self_mentions() {
    let role_id = Id::new(10);
    let mut message = message_with_content(Some("hello <@&10>".to_owned()));
    message.mention_roles = vec![role_id];
    let mut state = DashboardState::new();
    state.push_event(AppEvent::Ready {
        user: "neo".to_owned(),
        user_id: Some(Id::new(99)),
    });
    state.push_event(guild_create_event(GuildCreateFixture {
        members: vec![MemberInfo {
            role_ids: vec![role_id],
            ..MemberInfo::test(Id::new(99), "neo")
        }],
        roles: vec![RoleInfo {
            position: 1,
            color: Some(0x12_34_56),
            ..RoleInfo::test(role_id, "moderators")
        }],
        ..GuildCreateFixture::new(Id::new(1))
    }));

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(lines[1].spans[2].content.as_ref(), "@moderators");
    assert_eq!(
        lines[1].spans[2].style.fg,
        Some(Color::Rgb(0x12, 0x34, 0x56))
    );
    assert_eq!(lines[1].spans[2].style.bg, Some(Color::Rgb(92, 76, 35)));
}

#[test]
fn message_content_keeps_role_mentions_raw_without_guild_context() {
    let mut message = message_with_content(Some("hello <@&10>".to_owned()));
    message.guild_id = None;
    let state = state_with_role(10, "moderators", None);

    let lines = format_message_content_lines(&message, &state, 200);

    assert_eq!(line_texts(&lines), vec!["hello <@&10>"]);
}

#[test]
fn mention_like_display_name_does_not_duplicate_highlight_spans() {
    let mut message = message_with_content(Some("hello <@10>".to_owned()));
    message.mentions = vec![mention_info(10, "everyone")];
    let mut state = DashboardState::new();
    state.push_event(AppEvent::Ready {
        user: "everyone".to_owned(),
        user_id: Some(Id::new(10)),
    });

    let lines = message_item_lines(
        message.author.clone(),
        message_author_style(None),
        "00:00".to_owned(),
        format_message_content_lines(&message, &state, 200),
        40,
        0,
        None,
        0,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["  oooo  neo 00:00", "  oooo  hello @everyone", ""]
    );
    assert_eq!(lines[1].spans.len(), 3);
    assert_eq!(lines[1].spans[2].content.as_ref(), "@everyone");
    assert_eq!(
        lines[1].spans[2].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg
    );
}

#[test]
fn message_content_does_not_split_grapheme_clusters() {
    let lines = wrap_text_lines("👨‍👩‍👧‍👦", 7);

    assert_eq!(lines, vec!["👨‍👩‍👧‍👦".to_owned()]);
}

#[test]
fn thread_created_message_uses_shared_thread_card_layout() {
    let mut message = message_with_content(Some("release notes".to_owned()));
    message.message_kind = MessageKind::new(18);
    message.id =
        test_message_id_for_unix_millis(current_unix_millis().saturating_sub(10 * 60 * 1000));
    let latest_thread_message_id =
        test_message_id_for_unix_millis(current_unix_millis().saturating_sub(2 * 60 * 1000));
    let mut state = DashboardState::new();
    state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
        guild_id: Some(Id::new(1)),
        parent_id: Some(message.channel_id),
        last_message_id: Some(latest_thread_message_id),
        name: "release notes".to_owned(),
        message_count: Some(12),
        total_message_sent: Some(14),
        thread_metadata: Some(crate::discord::ThreadMetadataInfo::test(false, false)),
        ..ChannelInfo::test(Id::new(10), "thread")
    }));

    // The card portion of a thread-created message must match exactly what the
    // forum-post card renderer produces for the same thread item.
    let item = state
        .thread_card_item_for_message(&message)
        .expect("kind-18 message yields a thread card item");
    let card_width = crate::tui::ui::thread_card::thread_card_width_in_message(200);
    let expected_card = line_texts_from_ratatui(&crate::tui::ui::thread_card::thread_card_lines(
        &item, false, card_width, &state,
    ));

    let lines = format_message_content_lines(&message, &state, 200);
    let texts: Vec<String> = line_texts(&lines).into_iter().map(str::to_owned).collect();

    assert_eq!(texts[0], "neo started release notes thread.");
    assert_eq!(&texts[1..1 + expected_card.len()], expected_card.as_slice());
    assert!(texts[1].starts_with("  ╭"));
    assert!(texts[2].starts_with("  │ release notes"));
    assert!(texts[3].trim().trim_matches('│').trim().is_empty());
    assert!(texts[4].starts_with("  │ Preview unavailable"));
    // The thread has no tags, so the tags row is omitted: metadata follows the
    // preview directly.
    assert!(texts[5].contains("12 comments"));
    assert!(texts[5].contains("2 minutes ago"));
    assert!(texts[6].starts_with("  ╰"));
    assert_eq!(lines[0].style, Style::default());
}

#[test]
fn thread_created_message_uses_cached_thread_message_when_last_id_missing() {
    let now = current_unix_millis();
    let mut message = message_with_content(Some("release notes".to_owned()));
    message.message_kind = MessageKind::new(18);
    message.id = test_message_id_for_unix_millis(now.saturating_sub(10 * 60 * 1000));
    let latest_thread_message_id =
        test_message_id_for_unix_millis(now.saturating_sub(2 * 60 * 1000));
    let mut state = DashboardState::new();
    state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
        guild_id: Some(Id::new(1)),
        parent_id: Some(message.channel_id),
        name: "release notes".to_owned(),
        message_count: Some(12),
        total_message_sent: Some(14),
        thread_metadata: Some(crate::discord::ThreadMetadataInfo::test(false, false)),
        ..ChannelInfo::test(Id::new(10), "thread")
    }));
    state.push_event(message_create_event(MessageCreateFixture {
        channel_id: Id::new(10),
        message_id: latest_thread_message_id,
        content: Some("latest reply".to_owned()),
        ..guild_message_create_fixture()
    }));

    let lines = format_message_content_lines(&message, &state, 200);
    let texts = line_texts(&lines);

    assert!(texts[4].starts_with("  │ neo: latest reply"));
    assert!(texts[5].contains("13 comments"));
    assert!(texts[5].contains("2 minutes ago"));
}

#[test]
fn thread_created_message_shows_archived_and_locked_after_the_title() {
    let mut message = message_with_content(Some("release notes".to_owned()));
    message.message_kind = MessageKind::new(18);
    message.id =
        test_message_id_for_unix_millis(current_unix_millis().saturating_sub(2 * 60 * 1000));
    let mut state = DashboardState::new();
    state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
        guild_id: Some(Id::new(1)),
        parent_id: Some(message.channel_id),
        name: "release notes".to_owned(),
        message_count: Some(12),
        total_message_sent: Some(14),
        thread_metadata: Some(crate::discord::ThreadMetadataInfo::test(true, true)),
        ..ChannelInfo::test(Id::new(10), "thread")
    }));

    let lines = format_message_content_lines(&message, &state, 200);

    assert!(
        line_texts(&lines)
            .iter()
            .any(|line| line.contains("release notes (archived) (locked)"))
    );
}

#[test]
fn thread_starter_message_uses_referenced_message_card() {
    let mut message = message_with_content(Some(String::new()));
    message.message_kind = MessageKind::new(21);
    message.reply = Some(ReplyInfo {
        content: Some("original topic".to_owned()),
        ..ReplyInfo::test("alice")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(
        line_texts(&lines),
        vec!["Thread starter message", "╭─ alice : original topic"]
    );
}

#[test]
fn reply_preview_renders_known_user_mentions() {
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.reply = Some(ReplyInfo {
        content: Some("hello <@10>".to_owned()),
        ..ReplyInfo::test("neo")
    });
    let state = state_with_member(10, "alice");

    let lines = format_message_content_lines(&message, &state, 200);

    assert_eq!(line_texts(&lines), vec!["╭─ neo : hello @alice", "asdf"]);
}

#[test]
fn reply_preview_renders_mentions_from_reply_metadata() {
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.reply = Some(ReplyInfo {
        content: Some("hello <@10>".to_owned()),
        mentions: vec![mention_info(10, "alice")],
        ..ReplyInfo::test("neo")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["╭─ neo : hello @alice", "asdf"]);
}

#[test]
fn reply_preview_marks_author_for_matching_mention() {
    // Discord lists the referenced author in the reply's own mentions when
    // the reply pings them, even if the body carries no mention tag.
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.mentions = vec![mention_info(20, "neo")];
    message.reply = Some(ReplyInfo {
        author_id: Some(Id::new(20)),
        content: Some("hello <@20>".to_owned()),
        mentions: vec![mention_info(20, "neo")],
        ..ReplyInfo::test("neo")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["╭─ @neo : hello @neo", "asdf"]);
}

#[test]
fn reply_preview_leaves_author_unmarked_for_unrelated_mention() {
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.mentions = vec![mention_info(99, "bob")];
    message.reply = Some(ReplyInfo {
        author_id: Some(Id::new(20)),
        content: Some("hello <@20>".to_owned()),
        mentions: vec![mention_info(20, "neo")],
        ..ReplyInfo::test("neo")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["╭─ neo : hello @neo", "asdf"]);
}

#[test]
fn reply_preview_leaves_author_unmarked_for_empty_mention_list() {
    // The quoted text mentions the author, but only the reply's own mention
    // list can turn on the @ marker.
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.reply = Some(ReplyInfo {
        author_id: Some(Id::new(20)),
        content: Some("hello <@20>".to_owned()),
        mentions: vec![mention_info(20, "neo")],
        ..ReplyInfo::test("neo")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["╭─ neo : hello @neo", "asdf"]);
}

#[test]
fn reply_preview_leaves_author_unmarked_without_author_id() {
    let mut message = message_with_content(Some("asdf".to_owned()));
    message.message_kind = MessageKind::new(19);
    message.mentions = vec![mention_info(20, "neo")];
    message.reply = Some(ReplyInfo {
        content: Some("hello <@20>".to_owned()),
        mentions: vec![mention_info(20, "neo")],
        ..ReplyInfo::test("neo")
    });

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["╭─ neo : hello @neo", "asdf"]);
}

#[test]
fn poll_message_body_highlights_mentions_inside_box() {
    let mut message = message_with_content(Some("<@10> please vote".to_owned()));
    message.mentions = vec![mention_info(10, "server alias")];
    message.poll = Some(poll_info(false));
    let mut state = state_with_member(10, "server alias");
    state.push_event(AppEvent::Ready {
        user: "server alias".to_owned(),
        user_id: Some(Id::new(10)),
    });

    let lines = format_message_content_lines(&message, &state, 40);
    let spans = lines[2].spans();

    assert_eq!(spans[0].content.as_ref(), "│ ");
    assert_eq!(spans[1].content.as_ref(), "@server alias");
    assert_eq!(
        spans[1].style.fg,
        text_highlight_style(TextHighlightKind::SelfMention).fg
    );
}

#[test]
fn message_content_renders_reaction_chips_below_message() {
    let mut message = message_with_content(Some("hello".to_owned()));
    message.reactions = vec![ReactionInfo {
        count: 3,
        me: true,
        ..ReactionInfo::test(ReactionEmoji::Unicode("👍".to_owned()))
    }];

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(line_texts(&lines), vec!["hello", "[👍 3]"]);
    let spans = lines[1].spans();
    assert_eq!(spans[0].content.as_ref(), "[👍 3]");
    assert_eq!(spans[0].style, Style::default().fg(Color::Yellow));
}

#[test]
fn forwarded_snapshot_without_source_channel_keeps_raw_mentions() {
    let message =
        message_with_forwarded_snapshot(forwarded_snapshot(Some("hello <@10>"), Vec::new()));
    let state = state_with_member(10, "alice");

    let lines = format_message_content_lines(&message, &state, 200);

    assert_eq!(
        line_texts(&lines),
        vec!["\u{f0496} Forwarded", "│ hello <@10>"]
    );
}

#[test]
fn forwarded_snapshot_content_uses_source_channel_guild_for_mentions() {
    let mut snapshot = forwarded_snapshot(Some("hello <@10>"), Vec::new());
    snapshot.source_channel_id = Some(Id::new(9));
    let message = message_with_forwarded_snapshot(snapshot);
    let mut state = state_with_member(10, "outer");
    state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
        guild_id: Some(Id::new(2)),
        name: "source".to_owned(),
        ..ChannelInfo::test(Id::new(9), "GuildText")
    }));
    state.push_event(AppEvent::GuildMemberUpsert {
        guild_id: Id::new(2),
        member: member_info(10, "source"),
    });

    let lines = format_message_content_lines(&message, &state, 200);

    assert_eq!(
        line_texts(&lines),
        vec!["\u{f0496} Forwarded", "│ hello @source", "│ #source"]
    );
}

#[test]
fn forwarded_snapshot_content_renders_mentions_from_snapshot_metadata() {
    let mut snapshot = forwarded_snapshot(Some("hello <@10>"), Vec::new());
    snapshot.mentions = vec![mention_info(10, "alice")];
    let message = message_with_forwarded_snapshot(snapshot);

    let lines = format_message_content_lines(&message, &DashboardState::new(), 200);

    assert_eq!(
        line_texts(&lines),
        vec!["\u{f0496} Forwarded", "│ hello @alice"]
    );
}

#[test]
fn message_viewport_lines_group_consecutive_messages_by_author() {
    let mut state = state_with_message();
    push_message(&mut state, 2, "follow-up");
    state.jump_top();
    let messages = state.messages();

    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::default_message_viewport_layout(),
        &[],
    );
    let texts = line_texts_from_ratatui(&lines);

    assert_eq!(texts.iter().filter(|text| text.contains("neo")).count(), 1);
    assert_eq!(texts[2], "  oooo  hello");
    assert_eq!(texts[3], "        follow-up");
}

#[test]
fn message_viewport_lines_match_discord_webhook_author_grouping() {
    let cases = [
        ("different username", "Persona Two", "avatar-two", 2),
        ("avatar only", "Persona One", "avatar-two", 1),
    ];

    for (label, second_author, second_avatar, expected_header_count) in cases {
        let webhook_id = Id::new(40);
        let author_id = Id::new(30);
        let mut state = seed_channel_message_fixture(
            DashboardState::new(),
            MessageCreateFixture {
                message_id: Id::new(1),
                webhook_id: Some(webhook_id),
                author_id,
                author: "Persona One".to_owned(),
                author_avatar_url: Some("avatar-one".to_owned()),
                author_is_bot: true,
                content: Some("first line".to_owned()),
                ..guild_message_create_fixture()
            },
        );
        state.push_event(message_create_event(MessageCreateFixture {
            message_id: Id::new(2),
            webhook_id: Some(webhook_id),
            author_id,
            author: second_author.to_owned(),
            author_avatar_url: Some(second_avatar.to_owned()),
            author_is_bot: true,
            content: Some("second line".to_owned()),
            ..guild_message_create_fixture()
        }));
        state.jump_top();
        let messages = state.messages();

        let lines = message_viewport_lines(
            &messages,
            None,
            &state,
            super::default_message_viewport_layout(),
            &[],
        );
        let texts = line_texts_from_ratatui(&lines);

        assert_eq!(
            texts.iter().filter(|text| text.contains("[bot]")).count(),
            expected_header_count,
            "{label}"
        );
        assert!(
            texts.iter().any(|text| text.contains("first line")),
            "{label}"
        );
        assert!(
            texts.iter().any(|text| text.contains("second line")),
            "{label}"
        );
    }
}

#[test]
fn message_viewport_lines_dim_pending_message_content() {
    let mut state = state_with_message();
    state.insert_pending_message_for_test(MessageState {
        id: Id::new(2),
        nonce: Some(Id::new(2)),
        guild_id: Some(Id::new(1)),
        channel_id: Id::new(2),
        author_id: Id::new(99),
        author: "neo".to_owned(),
        content: Some("sending".to_owned()),
        ..MessageState::default()
    });
    let messages = state.messages();

    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::default_message_viewport_layout(),
        &[],
    );
    let confirmed_content = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .find(|span| span.content.contains("hello"))
        .expect("confirmed content span");
    let pending_content = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .find(|span| span.content.contains("sending"))
        .expect("pending content span");

    assert!(!confirmed_content.style.add_modifier.contains(Modifier::DIM));
    assert!(
        pending_content.style.add_modifier.contains(Modifier::DIM),
        "pending content should use the muted style"
    );
}

#[test]
fn message_viewport_lines_start_new_author_group_after_time_gap() {
    let base = 1_743_465_600_000;
    let mut state = state_with_message_id(test_message_id_for_unix_millis(base), "hello");
    push_message_with_id(
        &mut state,
        test_message_id_for_unix_millis(base + 7 * 60 * 1000),
        "later follow-up",
    );
    state.jump_top();
    let messages = state.messages();

    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::default_message_viewport_layout(),
        &[],
    );
    let texts = line_texts_from_ratatui(&lines);

    assert_eq!(texts.iter().filter(|text| text.contains("neo")).count(), 2);
    assert!(state.message_starts_author_group_at(1));
}

#[test]
fn message_viewport_lines_keep_reactions_below_reacted_grouped_message() {
    let mut state = state_with_message();
    state.push_event(message_reaction_add_event(MessageReactionAddFixture {
        guild_id: Some(Id::new(1)),
        channel_id: Id::new(2),
        message_id: Id::new(1),
        user_id: Id::new(100),
        emoji: ReactionEmoji::Unicode("👍".to_owned()),
    }));
    push_message(&mut state, 2, "follow-up");
    state.jump_top();
    let messages = state.messages();

    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::default_message_viewport_layout(),
        &[],
    );
    let texts = line_texts_from_ratatui(&lines);

    assert_eq!(texts[2], "  oooo  hello");
    assert_eq!(texts[3], "        [👍 1]");
    assert_eq!(texts[4], "        follow-up");
}

#[test]
fn translated_message_is_rendered_below_the_original_with_branch_anchor() {
    let mut state = state_with_message();
    state.apply_translation_options(TranslationOptions {
        provider: Some(TranslationProviderKind::LibreTranslate),
        message_target_language: Some("ko".to_owned()),
        ..Default::default()
    });
    let command = state
        .activate_message_action_kind(MessageActionKind::Translate)
        .expect("configured translation should emit a command");
    let (request_id, message_id) = match command {
        crate::discord::AppCommand::Translate {
            request_id,
            target: crate::discord::TranslationTarget::Message(message_id),
            ..
        } => (request_id, message_id),
        command => panic!("unexpected command: {command:?}"),
    };
    state.push_event(AppEvent::TranslationCompleted {
        request_id,
        target: crate::discord::TranslationTarget::Message(message_id),
        translated_text: "숫자 123 https://example.com <#2> **굵게**".to_owned(),
    });
    let translated_lines = format_message_translation_lines(
        state
            .selected_message_state()
            .expect("translated message should remain selected"),
        &state,
        80,
    );
    let translated_spans = translated_lines
        .first()
        .expect("translation should fit on one line")
        .spans();
    let translated_text = translated_spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>();

    assert_eq!(
        translated_text,
        "╰─ 숫자 123 https://example.com #general 굵게"
    );
    let number_span = translated_spans
        .iter()
        .find(|span| span.content.contains("숫자 123"))
        .expect("plain translated text should remain visible");
    assert_eq!(
        number_span.style,
        theme::current().style(theme::HighlightGroup::MessageBody)
    );
    let url_span = translated_spans
        .iter()
        .find(|span| span.content.contains("https://example.com"))
        .expect("translated URL should remain visible");
    assert!(url_span.style.add_modifier.contains(Modifier::UNDERLINED));
    let bold_span = translated_spans
        .iter()
        .find(|span| span.content.contains("굵게"))
        .expect("translated Markdown should remain visible");
    assert!(bold_span.style.add_modifier.contains(Modifier::BOLD));
    let messages = state.messages();

    let lines = message_viewport_lines(
        &messages,
        None,
        &state,
        super::default_message_viewport_layout(),
        &[],
    );
    let texts = line_texts_from_ratatui(&lines);
    let original = texts
        .iter()
        .position(|line| line.contains("hello"))
        .expect("original message line");
    let translation = texts
        .iter()
        .position(|line| line.contains("╰─ 숫자 123"))
        .expect("translated message line");

    assert_eq!(translation, original + 1);
}

#[test]
fn message_viewport_lines_reserve_bounded_rows_for_image_albums() {
    for (attachment_count, expected_lines, overflow_text) in [
        (2, 8, None),
        (3, 9, None),
        (4, 10, None),
        (5, 12, Some("        +1 more images")),
    ] {
        let mut message = message_with_attachment(Some("look".to_owned()), image_attachment());
        message.attachments = image_attachments(attachment_count);
        let messages = [&message];

        let lines = message_viewport_lines(
            &messages,
            None,
            &DashboardState::new(),
            super::default_message_viewport_layout(),
            &[],
        );

        assert_eq!(lines.len(), expected_lines);
        if let Some(overflow_text) = overflow_text {
            assert!(line_texts_from_ratatui(&lines).contains(&overflow_text.to_owned()));
        }
    }
}

#[test]
fn message_item_lines_can_start_after_line_offset() {
    let lines = message_item_lines(
        "neo".to_owned(),
        message_author_style(None),
        "00:00".to_owned(),
        vec![
            MessageContentLine::plain("first".to_owned()),
            MessageContentLine::plain("second".to_owned()),
            MessageContentLine::plain("third".to_owned()),
        ],
        14,
        0,
        None,
        2,
    );

    assert_eq!(
        line_texts_from_ratatui(&lines),
        vec!["        second", "        third", ""]
    );
}

#[test]
fn message_item_header_uses_display_width_for_wide_author() {
    let ascii = message_item_lines(
        "alice".to_owned(),
        message_author_style(None),
        "00:00".to_owned(),
        vec![MessageContentLine::plain("plain text".to_owned())],
        14,
        0,
        None,
        0,
    );
    let wide = message_item_lines(
        "漢字名".to_owned(),
        message_author_style(None),
        "00:00".to_owned(),
        vec![MessageContentLine::plain("plain text".to_owned())],
        14,
        0,
        None,
        0,
    );

    assert_eq!(line_texts_from_ratatui(&ascii)[0], "  oooo  alice 00:00");
    assert_eq!(line_texts_from_ratatui(&wide)[0], "  oooo  漢字名 00:00");
}

#[test]
fn date_separator_appears_when_local_date_changes() {
    // 24h apart at noon UTC guarantees different local dates regardless of
    // the test runner's timezone.
    let day_one = test_message_id_for_unix_millis(1_743_465_600_000); // 2026-04-01 00:00:00 UTC + 12h ≈ noon
    let day_two = test_message_id_for_unix_millis(1_743_465_600_000 + 24 * 60 * 60 * 1000);

    assert!(message_starts_new_day(day_one, None));
    assert!(!message_starts_new_day(day_one, Some(day_one)));
    assert!(message_starts_new_day(day_two, Some(day_one)));
}

#[test]
fn date_separator_line_centers_label_within_full_width() {
    let id = test_message_id_for_unix_millis(1_743_508_800_000); // arbitrary timestamp
    let line = date_separator_line(id, 30);
    let text = line
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>();
    assert_eq!(text.width(), 30);
    assert!(text.contains(' '));
    assert!(text.starts_with('─'));
    assert!(text.ends_with('─'));
    // The label is "YYYY-MM-DD" wrapped in spaces, so 12 chars.
    let label_chars = text.matches(char::is_numeric).count();
    assert_eq!(label_chars, 8);
}

#[test]
fn new_messages_notice_line_centers_count_within_full_width() {
    let line = new_messages_notice_line(3, 30);
    let text = line
        .spans
        .iter()
        .map(|span| span.content.as_ref())
        .collect::<String>();

    assert_eq!(text.width(), 30);
    assert!(text.contains("\u{f0045} 3 new messages"));
    assert_eq!(
        line.spans[0].style.fg,
        theme::current()
            .style(theme::HighlightGroup::UnreadNotice)
            .fg
    );
    assert_eq!(line.spans[0].style.bg, None);
    assert!(line.spans[0].style.add_modifier.contains(Modifier::BOLD));
}

#[test]
fn render_messages_shows_new_messages_notice_at_bottom_of_message_pane() {
    let mut state = state_with_message();
    push_message(&mut state, 2, "older second");
    push_message(&mut state, 3, "older third");
    push_message(&mut state, 4, "older fourth");
    state.focus_pane(FocusPane::Messages);
    state.jump_top();
    push_message(&mut state, 5, "first unread");
    push_message(&mut state, 6, "second unread");

    let dump = render_dashboard_dump(100, 24, &mut state);

    assert_notice_floats_at_list_bottom_above_composer(&dump, "2 new messages");
}

#[test]
fn render_messages_shows_new_messages_notice_after_viewport_scrolls_up() {
    let mut state = state_with_message();
    for id in 2..=10 {
        push_message(&mut state, id, &format!("older {id}"));
    }
    state.focus_pane(FocusPane::Messages);
    state.set_message_view_height(5);
    state.clamp_message_viewport_for_image_previews(80, 16, 3);

    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    push_message(&mut state, 11, "new after viewport scroll");

    let dump = render_dashboard_dump(100, 24, &mut state);

    assert_notice_floats_at_list_bottom_above_composer(&dump, "1 new messages");
}

#[test]
fn new_messages_notice_does_not_reserve_message_list_height() {
    let area = Rect::new(0, 0, 100, 24);
    let mut state = state_with_message();
    for id in 2..=30 {
        push_message(&mut state, id, &format!("older {id}"));
    }
    state.focus_pane(FocusPane::Messages);
    sync_view_heights(area, &mut state);
    state.clamp_message_viewport_for_image_previews(80, 16, 3);
    let height_without_notice = state.message_view_height();

    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    state.scroll_message_viewport_up();
    push_message(&mut state, 31, "first unread");
    sync_view_heights(area, &mut state);

    assert_eq!(state.new_messages_count(), 1);
    assert_eq!(state.message_view_height(), height_without_notice);
}

#[test]
fn message_viewport_lines_keep_rows_from_tall_following_message() {
    let mut selected = message_with_attachment(Some("selected".to_owned()), image_attachment());
    selected.attachments.clear();
    let mut tall_following = message_with_attachment(
        Some("abcdefghijklmnopqrstuvwx".to_owned()),
        image_attachment(),
    );
    tall_following.attachments.clear();
    let messages = [&selected, &tall_following];

    let visible_rows = message_viewport_lines(
        &messages,
        Some(0),
        &DashboardState::new(),
        super::narrow_message_viewport_layout(5),
        &[],
    )
    .into_iter()
    .take(5)
    .collect::<Vec<_>>();
    let visible_text = line_texts_from_ratatui(&visible_rows);
    let sent_time = format_message_local_time(Id::new(1), true);

    assert!(visible_text[0].starts_with("╭─oooo  "));
    assert!(visible_text[0].contains(&sent_time));
    assert!(visible_text[1].starts_with("│ oooo  selected"));
    assert!(visible_text[2].starts_with("╰"));
    assert!(visible_text[3].starts_with("  oooo  "));
    assert!(visible_text[3].ends_with(&sent_time));
    assert!(visible_text[4].ends_with("abcdefgh"));
}

#[test]
fn message_viewport_lines_render_overflow_marker_as_text_fallback() {
    let mut message = message_with_attachment(Some("look".to_owned()), image_attachment());
    message.attachments = image_attachments(6);
    let messages = [&message];

    let lines = message_viewport_lines(
        &messages,
        None,
        &DashboardState::new(),
        super::default_message_viewport_layout(),
        &[],
    );

    assert!(line_texts_from_ratatui(&lines).contains(&"        +2 more images".to_owned()));
    let overflow = lines
        .iter()
        .flat_map(|line| line.spans.iter())
        .find(|span| span.content == "+2 more images")
        .expect("image overflow label should be present");
    assert_eq!(
        overflow.style.fg,
        theme::current()
            .style(theme::HighlightGroup::ImageOverflow)
            .fg
    );
    assert_eq!(
        overflow.style.bg,
        Some(theme::current().background(theme::HighlightGroup::Normal))
    );
}

#[test]
fn message_content_lines_wrap_and_preserve_by_terminal_width() {
    let cases = [
        ("hello\nworld", 200, vec!["hello", "world"]),
        ("one\n\nthree", 200, vec!["one", "", "three"]),
        ("abcdefghijkl", 5, vec!["abcde", "fghij", "kl"]),
        ("漢字仮名交じ", 10, vec!["漢字仮名交", "じ"]),
    ];

    for (content, width, expected) in cases {
        let message = message_with_content(Some(content.to_owned()));
        let lines = format_message_content_lines(&message, &DashboardState::new(), width);
        assert_eq!(line_texts(&lines), expected, "{content}");
    }
}

#[test]
fn embed_descriptions_keep_link_targets_and_escaped_markers() {
    let cases = [
        (
            "See [docs](https://example.com/docs)",
            "  ▎ See docs (https://example.com/docs)",
        ),
        (
            "\\*\\*literal\\*\\* and **bold**",
            "  ▎ **literal** and bold",
        ),
    ];

    for (description, expected) in cases {
        let mut message = message_with_content(Some("read this".to_owned()));
        let mut embed = youtube_embed();
        embed.description = Some(description.to_owned());
        message.embeds = vec![embed];

        let lines = format_message_content_lines(&message, &DashboardState::new(), 120);
        assert!(line_texts(&lines).contains(&expected), "{description}");
    }
}
