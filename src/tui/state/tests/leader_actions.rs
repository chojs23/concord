use super::*;
use crate::discord::AppCommand;

#[test]
fn leader_message_action_copy_closes_action_popup() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    state.open_focused_pane_actions();

    assert!(state.is_message_action_menu_active());

    let command = state.activate_message_action_kind(MessageActionKind::CopyContent);

    assert_eq!(command, None);
    assert!(!state.is_leader_active());
    assert!(!state.is_message_action_menu_active());
    assert_eq!(
        state.take_copy_text_request(),
        Some(("msg 1".to_owned(), "Message copied"))
    );
}

#[test]
fn mark_as_read_action_enablement_is_scoped_to_action_channel() {
    let guild_id: Id<GuildMarker> = Id::new(1);
    let unread_channel: Id<ChannelMarker> = Id::new(2);
    let read_channel: Id<ChannelMarker> = Id::new(3);
    let mut state = DashboardState::new();

    state.push_event(guild_create_event(
        guild_id,
        "guild",
        vec![
            ChannelInfo {
                position: Some(0),
                last_message_id: Some(Id::new(20)),
                ..text_channel_info(guild_id, unread_channel, "unread")
            },
            ChannelInfo {
                position: Some(1),
                last_message_id: Some(Id::new(30)),
                ..text_channel_info(guild_id, read_channel, "read")
            },
        ],
    ));
    state.push_event(AppEvent::ReadStateInit {
        entries: vec![
            read_state_info(unread_channel, Some(Id::new(10)), 0),
            read_state_info(read_channel, Some(Id::new(30)), 0),
        ],
    });
    state.activate_guild(super::ActiveGuildScope::Guild(guild_id));
    state.activate_channel(unread_channel);
    assert_eq!(state.unread_divider_last_acked_id(), Some(Id::new(10)));

    state.focus_pane(FocusPane::Channels);
    state.move_down();
    state.open_selected_channel_actions();

    let actions = state.selected_channel_action_items();
    let mark_as_read = actions
        .iter()
        .find(|action| action.kind == ChannelActionKind::MarkAsRead)
        .expect("channel actions include Mark as read");
    assert!(!mark_as_read.is_enabled());
}

#[test]
fn guild_action_menu_lists_disabled_mark_server_read_when_guild_is_read() {
    let mut state = state_with_many_guilds(1);
    state.focus_pane(FocusPane::Guilds);
    state.open_selected_guild_actions();

    assert!(state.is_guild_action_menu_active());
    let actions = state.selected_guild_action_items();
    assert_eq!(actions.len(), 4);
    assert_eq!(actions[0].kind, GuildActionKind::MarkAsRead);
    assert_eq!(actions[0].label, "Mark server as read");
    assert!(!actions[0].is_enabled());
    assert_eq!(actions[0].disabled_reason(), Some("no unread messages"));
    assert_eq!(actions[1].kind, GuildActionKind::ToggleMute);
    assert_eq!(actions[1].label, "Mute server");
    assert_eq!(actions[2].kind, GuildActionKind::ToggleMentionsOnly);
    assert_eq!(actions[2].label, "Notify only on mentions");
    assert_eq!(actions[3].kind, GuildActionKind::LeaveServer);
    assert_eq!(actions[3].label, "Leave server");
    assert_eq!(state.activate_selected_guild_action(), None);
}

#[test]
fn mentions_only_shortcut_saves_the_highlighted_server() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let mut state = state_with_two_guilds();
    state.activate_guild(ActiveGuildScope::Guild(Id::new(1)));
    state.focus_pane(FocusPane::Guilds);
    state.navigation.guilds.list.selected = 2;
    state.open_focused_pane_actions();
    let key = KeyEvent::new(KeyCode::Char('n'), KeyModifiers::NONE);
    assert_eq!(crate::tui::input::handle_key(&mut state, key), None);
    assert!(!state.is_guild_action_menu_active());
    assert_eq!(state.selected_guild_id(), Some(Id::new(1)));
    let saved = state.take_options_save_request().expect("save toggle");
    assert_eq!(
        saved.notifications.mentions_only_guilds,
        [Id::new(2)].into()
    );

    state.open_focused_pane_actions();
    assert_eq!(
        state.selected_guild_action_items()[2].label,
        "Use Discord notification settings"
    );
    assert_eq!(crate::tui::input::handle_key(&mut state, key), None);
    let saved = state.take_options_save_request().expect("save reset");
    assert!(saved.notifications.mentions_only_guilds.is_empty());
}

#[test]
fn folder_leader_action_opens_settings() {
    let mut state = state_with_folder(Some(42));
    state.focus_pane(FocusPane::Guilds);
    state.open_selected_guild_actions();

    let actions = state.selected_guild_action_items();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].kind, GuildActionKind::FolderSettings);
    assert_eq!(actions[0].label, "Folder settings");
    assert!(actions[0].is_enabled());

    assert_eq!(state.activate_selected_guild_action(), None);
    assert!(state.is_folder_settings_open());
    assert_eq!(state.folder_settings_name_value(), Some("folder"));
    assert_eq!(state.folder_settings_color_value(), Some(""));
}

#[test]
fn channel_action_menu_closes_the_highlighted_dm() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    for (kind, use_shortcut) in [("dm", true), ("Private", false)] {
        let active_channel_id = Id::new(10);
        let highlighted_channel_id = Id::new(20);
        let mut state = DashboardState::new();
        for channel_id in [active_channel_id, highlighted_channel_id] {
            state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
                kind: kind.to_owned(),
                ..dm_channel_info(channel_id, format!("user-{channel_id}"))
            }));
        }
        state.activate_guild(super::ActiveGuildScope::DirectMessages);
        state.activate_channel(active_channel_id);
        state.focus_pane(FocusPane::Channels);
        state.move_up();
        state.open_selected_channel_actions();

        let actions = state.selected_channel_action_items();
        let close_index = actions
            .iter()
            .position(|action| action.kind == ChannelActionKind::CloseDm)
            .expect("DM menu has a close action");
        assert_eq!(actions[close_index].label, "Close DM");
        assert!(actions[close_index].is_enabled());
        assert_eq!(actions[close_index - 1].kind, ChannelActionKind::MarkAsRead);
        assert_eq!(actions[close_index + 1].kind, ChannelActionKind::ToggleMute);

        let command = if use_shortcut {
            crate::tui::input::handle_key(
                &mut state,
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
            )
        } else {
            assert!(state.select_channel_action_row(close_index));
            state.activate_selected_channel_action()
        };
        assert_eq!(
            command,
            Some(AppCommand::CloseDm {
                channel_id: highlighted_channel_id,
            })
        );
        assert!(!state.is_channel_action_menu_active());
        assert_eq!(state.selected_channel_id(), Some(active_channel_id));
        assert_eq!(state.channels().len(), 2);
    }
}

#[test]
fn channel_action_menu_confirms_leaving_the_highlighted_group() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    use crate::tui::input::handle_key;
    use crate::tui::state::ConfirmationButton;

    for (kind, modifiers) in [
        ("group-dm", KeyModifiers::NONE),
        ("Group", KeyModifiers::SHIFT),
    ] {
        let active_channel_id = Id::new(10);
        let group_channel_id = Id::new(20);
        let mut state = DashboardState::new();
        state.push_event(AppEvent::ChannelUpsert(dm_channel_info(
            active_channel_id,
            "alice",
        )));
        state.push_event(AppEvent::ChannelUpsert(ChannelInfo {
            kind: kind.to_owned(),
            ..dm_channel_info(group_channel_id, "Weekend plans")
        }));
        state.activate_guild(super::ActiveGuildScope::DirectMessages);
        state.activate_channel(active_channel_id);
        state.focus_pane(FocusPane::Channels);
        state.move_up();
        state.open_selected_channel_actions();

        let actions = state.selected_channel_action_items();
        let leave_index = actions
            .iter()
            .position(|action| action.kind == ChannelActionKind::LeaveGroup)
            .expect("group DM menu has a leave action");
        assert_eq!(actions[leave_index].label, "Leave group");
        assert!(actions[leave_index].is_enabled());
        assert_eq!(actions[leave_index - 1].kind, ChannelActionKind::MarkAsRead);
        assert_eq!(actions[leave_index + 1].kind, ChannelActionKind::ToggleMute);

        assert_eq!(
            handle_key(&mut state, KeyEvent::new(KeyCode::Char('L'), modifiers)),
            None
        );
        assert!(state.is_active_modal_popup(ActiveModalPopupKind::GroupLeaveConfirmation));
        assert_eq!(
            state.group_leave_confirmation_name().as_deref(),
            Some("Weekend plans")
        );
        assert_eq!(
            state.active_confirmation_button(),
            ConfirmationButton::Cancel
        );

        assert_eq!(
            handle_key(
                &mut state,
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE)
            ),
            None
        );
        assert_eq!(state.active_modal_popup_kind(), None);
        assert_eq!(state.channels().len(), 2);

        state.open_selected_channel_actions();
        assert!(state.select_channel_action_row(leave_index));
        assert_eq!(state.activate_selected_channel_action(), None);
        let command = if modifiers.is_empty() {
            handle_key(&mut state, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
            handle_key(
                &mut state,
                KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE),
            )
        } else {
            handle_key(
                &mut state,
                KeyEvent::new(KeyCode::Char('y'), KeyModifiers::NONE),
            )
        };
        assert_eq!(
            command,
            Some(AppCommand::LeaveGroup {
                channel_id: group_channel_id
            })
        );
        assert_eq!(state.active_modal_popup_kind(), None);
        assert_eq!(state.selected_channel_id(), Some(active_channel_id));
        assert_eq!(state.channels().len(), 2);
    }
}

#[test]
fn channel_action_menu_toggle_mute_opens_duration_then_dispatches_command() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    state.move_down();
    state.open_selected_channel_actions();
    state.select_channel_action_row(6);

    assert_eq!(state.activate_selected_channel_action(), None);
    assert!(state.is_channel_action_mute_duration_phase());

    let command = state.activate_selected_channel_action();

    assert_eq!(
        command,
        Some(AppCommand::SetChannelMuted {
            guild_id: Some(Id::new(1)),
            channel_id: Id::new(11),
            muted: true,
            duration: Some(crate::discord::MuteDuration::Minutes(15)),
            label: "#general".to_owned(),
        })
    );
    assert!(!state.is_channel_action_menu_active());
}

#[test]
fn category_leader_action_lists_disabled_rows_and_dispatches_mute_command() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    state.move_up();
    state.open_selected_channel_actions();

    assert!(state.is_channel_action_menu_active());
    let actions = state.selected_channel_action_items();
    assert_eq!(actions.len(), 7);
    assert_eq!(actions[0].kind, ChannelActionKind::JoinVoice);
    assert!(!actions[0].is_enabled());
    assert_eq!(actions[1].kind, ChannelActionKind::LeaveVoice);
    assert!(!actions[1].is_enabled());
    assert_eq!(actions[2].kind, ChannelActionKind::ToggleStream);
    assert!(!actions[2].is_enabled());
    assert_eq!(actions[3].kind, ChannelActionKind::ShowPinnedMessages);
    assert!(!actions[3].is_enabled());
    assert_eq!(actions[4].kind, ChannelActionKind::ShowThreads);
    assert!(!actions[4].is_enabled());
    assert_eq!(actions[5].kind, ChannelActionKind::MarkAsRead);
    assert!(!actions[5].is_enabled());
    assert_eq!(actions[6].kind, ChannelActionKind::ToggleMute);
    assert_eq!(actions[6].label, "Mute category");
    assert!(actions[6].is_enabled());

    assert_eq!(state.activate_selected_channel_action(), None);
    assert!(state.is_channel_action_menu_active());
    state.select_channel_action_row(6);
    assert_eq!(state.activate_selected_channel_action(), None);
    assert!(state.is_channel_action_mute_duration_phase());

    let command = state.activate_selected_channel_action();

    assert_eq!(
        command,
        Some(AppCommand::SetChannelMuted {
            guild_id: Some(Id::new(1)),
            channel_id: Id::new(10),
            muted: true,
            duration: Some(crate::discord::MuteDuration::Minutes(15)),
            label: "Text Channels".to_owned(),
        })
    );
    assert!(!state.is_channel_action_menu_active());
}

#[test]
fn guild_action_menu_toggle_mute_opens_duration_then_dispatches_command() {
    let mut state = state_with_many_guilds(1);
    state.focus_pane(FocusPane::Guilds);
    state.open_selected_guild_actions();
    state.select_guild_action_row(1);

    assert_eq!(state.activate_selected_guild_action(), None);
    assert!(state.is_guild_action_mute_duration_phase());

    let command = state.activate_selected_guild_action();

    assert_eq!(
        command,
        Some(AppCommand::SetGuildMuted {
            guild_id: Id::new(1),
            muted: true,
            duration: Some(crate::discord::MuteDuration::Minutes(15)),
            label: "guild 1".to_owned(),
        })
    );
    assert!(!state.is_guild_action_menu_active());
}

#[test]
fn guild_leave_confirmation_targets_the_active_guild_or_the_cursor() {
    let mut active = state_with_many_guilds(1);
    active.activate_guild(super::ActiveGuildScope::Guild(Id::new(1)));

    active.open_current_guild_leave_confirmation();

    assert!(
        active
            .is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::GuildLeaveConfirmation)
    );
    assert_eq!(
        active.guild_leave_confirmation_name(),
        Some("guild 1".to_owned())
    );
    assert_eq!(
        active.confirm_guild_leave(),
        Some(AppCommand::LeaveGuild {
            guild_id: Id::new(1),
            label: "guild 1".to_owned(),
        })
    );
    assert!(
        !active
            .is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::GuildLeaveConfirmation)
    );

    // Nothing is open yet: the highlighted guild in the pane is enough.
    let mut cursor_only = state_with_many_guilds(1);
    cursor_only.focus_pane(FocusPane::Guilds);
    cursor_only.move_down();

    cursor_only.open_current_guild_leave_confirmation();

    assert!(
        cursor_only
            .is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::GuildLeaveConfirmation)
    );
    assert_eq!(
        cursor_only.confirm_guild_leave(),
        Some(AppCommand::LeaveGuild {
            guild_id: Id::new(1),
            label: "guild 1".to_owned(),
        })
    );
}

#[test]
fn guild_action_menu_leave_server_opens_confirmation() {
    let mut state = state_with_many_guilds(1);
    state.focus_pane(FocusPane::Guilds);
    state.move_down();
    state.open_selected_guild_actions();
    state.select_guild_action_row(3);

    assert_eq!(state.activate_selected_guild_action(), None);

    assert!(!state.is_guild_action_menu_active());
    assert!(
        state
            .is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::GuildLeaveConfirmation)
    );
    assert_eq!(
        state.confirm_guild_leave(),
        Some(AppCommand::LeaveGuild {
            guild_id: Id::new(1),
            label: "guild 1".to_owned(),
        })
    );
}

#[test]
fn direct_messages_do_not_open_guild_leave_confirmation() {
    let mut state = state_with_many_guilds(1);
    state.activate_guild(super::ActiveGuildScope::DirectMessages);
    state.focus_pane(FocusPane::Messages);

    state.open_current_guild_leave_confirmation();

    assert!(
        !state
            .is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::GuildLeaveConfirmation)
    );
}

#[test]
fn guild_action_menu_marks_unread_server_channels_as_read() {
    let guild_id: Id<GuildMarker> = Id::new(1);
    let mut state = DashboardState::new();
    state.push_event(guild_create_event(
        guild_id,
        "guild",
        vec![
            ChannelInfo {
                position: Some(0),
                last_message_id: Some(Id::new(20)),
                ..text_channel_info(guild_id, Id::new(2), "unread-a")
            },
            ChannelInfo {
                position: Some(1),
                last_message_id: Some(Id::new(30)),
                ..text_channel_info(guild_id, Id::new(3), "read")
            },
            ChannelInfo {
                position: Some(2),
                last_message_id: Some(Id::new(40)),
                ..text_channel_info(guild_id, Id::new(4), "unread-b")
            },
        ],
    ));
    state.push_event(AppEvent::ReadStateInit {
        entries: vec![
            read_state_info(Id::new(2), Some(Id::new(10)), 0),
            read_state_info(Id::new(3), Some(Id::new(30)), 0),
            read_state_info(Id::new(4), Some(Id::new(35)), 0),
        ],
    });
    state.focus_pane(FocusPane::Guilds);
    state.open_selected_guild_actions();

    let actions = state.selected_guild_action_items();
    assert_eq!(actions[0].kind, GuildActionKind::MarkAsRead);
    assert!(actions[0].is_enabled());

    let command = state.activate_selected_guild_action();
    let ack_commands = command.clone().into_iter().collect::<Vec<_>>();
    apply_optimistic_ack_commands(&mut state, &ack_commands);

    assert_eq!(
        state.sidebar_guild_unread(guild_id),
        ChannelUnreadState::Seen
    );
    assert!(!state.is_guild_action_menu_active());
    let Some(AppCommand::AckChannels { mut targets }) = command else {
        panic!("expected bulk channel ack command");
    };
    targets.sort_by_key(|(channel_id, _)| channel_id.get());
    assert_eq!(
        targets,
        vec![(Id::new(2), Id::new(20)), (Id::new(4), Id::new(40))]
    );
}

#[test]
fn guild_action_menu_skips_hidden_channels_when_marking_server_read() {
    let mut state = state_with_hidden_and_visible_channels();
    state.push_event(AppEvent::ReadStateInit {
        entries: vec![
            read_state_info(Id::new(2), Some(Id::new(10)), 0),
            read_state_info(Id::new(3), Some(Id::new(10)), 0),
        ],
    });
    state.push_event(notification_message_event(Id::new(2), "hidden"));
    state.push_event(notification_message_event(Id::new(3), "visible"));
    state.focus_pane(FocusPane::Guilds);
    state.move_down();
    state.open_selected_guild_actions();
    let command = state.activate_selected_guild_action();
    let ack_commands = command.clone().into_iter().collect::<Vec<_>>();
    apply_optimistic_ack_commands(&mut state, &ack_commands);

    let Some(AppCommand::AckChannels { targets }) = command else {
        panic!("expected bulk channel ack command");
    };
    assert_eq!(targets, vec![(Id::new(3), Id::new(50))]);
    assert_ne!(state.channel_unread(Id::new(2)), ChannelUnreadState::Seen);
    assert_eq!(state.channel_unread(Id::new(3)), ChannelUnreadState::Seen);
}

#[test]
fn direct_messages_keep_placeholder_guild_action() {
    let mut state = DashboardState::new();
    state.focus_pane(FocusPane::Guilds);
    state.move_up();
    state.open_selected_guild_actions();

    let actions = state.selected_guild_action_items();
    assert_eq!(actions.len(), 1);
    assert_eq!(actions[0].kind, GuildActionKind::NoActionsYet);
    assert_eq!(actions[0].label, "No server actions yet");
    assert!(!actions[0].is_enabled());
}
