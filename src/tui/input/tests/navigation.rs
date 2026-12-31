use super::*;
use crate::discord::test_builders::guild_create_event;

#[test]
fn enter_toggles_selected_folder_and_focuses_channels_after_server_selection() {
    let mut state = state_with_folder();
    state.focus_pane(FocusPane::Guilds);

    handle_key(&mut state, key(KeyCode::Enter));
    assert_selected_folder_collapsed(&state, true);

    handle_key(&mut state, char_key(' '));
    assert!(state.is_leader_active());
    assert_selected_folder_collapsed(&state, true);

    let mut state = DashboardState::new();
    state.focus_pane(FocusPane::Guilds);
    handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(state.focus(), FocusPane::Channels);
}

#[test]
fn channel_filter_opens_child_inside_collapsed_category() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Enter));
    assert_selected_channel_category_collapsed(&state, true);

    handle_key(&mut state, char_key('/'));
    for value in "random".chars() {
        handle_key(&mut state, char_key(value));
    }
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(command, None);
    assert_eq!(state.selected_channel_id(), None);
    assert_eq!(state.selected_channel(), 0);
    assert_eq!(state.channel_pane_filter_query(), Some("random"));
    assert_selected_channel_category_collapsed(&state, true);

    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(
        command,
        Some(AppCommand::SubscribeGuildChannel {
            guild_id: Id::new(1),
            channel_id: Id::new(12),
        })
    );
    assert_eq!(state.selected_channel_id(), Some(Id::new(12)));
    assert_eq!(state.selected_channel(), 0);
    assert_eq!(state.channel_pane_filter_query(), Some("random"));
    assert_eq!(state.focus(), FocusPane::Messages);
    assert_selected_channel_category_collapsed(&state, true);

    handle_key(&mut state, key(KeyCode::Esc));
    assert_eq!(state.channel_pane_filter_query(), None);
}

#[test]
fn delete_removes_next_pane_filter_char() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, char_key('/'));
    for value in "Xrandom".chars() {
        handle_key(&mut state, char_key(value));
    }

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, key(KeyCode::Delete));

    assert_eq!(state.channel_pane_filter_query(), Some("random"));
}

#[test]
fn guild_filter_opens_child_inside_collapsed_folder() {
    let mut state = state_with_folder();
    state.focus_pane(FocusPane::Guilds);
    handle_key(&mut state, key(KeyCode::Enter));
    assert_selected_folder_collapsed(&state, true);

    handle_key(&mut state, char_key('/'));
    for value in "second".chars() {
        handle_key(&mut state, char_key(value));
    }
    handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(state.selected_guild_id(), None);
    assert_eq!(state.selected_guild(), 0);
    assert_eq!(state.guild_pane_filter_query(), Some("second"));
    assert_selected_folder_collapsed(&state, true);

    handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(state.selected_guild_id(), Some(Id::new(2)));
    assert_eq!(state.selected_guild(), 0);
    assert_eq!(state.guild_pane_filter_query(), Some("second"));
    assert_eq!(state.focus(), FocusPane::Channels);
    assert_selected_folder_collapsed(&state, true);

    handle_key(&mut state, key(KeyCode::Esc));
    assert_eq!(state.guild_pane_filter_query(), None);
}

#[test]
fn movement_waits_for_enter_to_activate_channel() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);

    assert_eq!(state.selected_channel_id(), None);

    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.selected_channel_id(), None);

    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(
        command,
        Some(AppCommand::SubscribeGuildChannel {
            guild_id: Id::new(1),
            channel_id: Id::new(11),
        })
    );
    assert_eq!(state.selected_channel_id(), Some(Id::new(11)));
    assert_eq!(state.focus(), FocusPane::Messages);

    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(
        command,
        Some(AppCommand::SubscribeGuildChannel {
            guild_id: Id::new(1),
            channel_id: Id::new(12),
        })
    );
    assert_eq!(state.selected_channel_id(), Some(Id::new(12)));
    assert_eq!(state.focus(), FocusPane::Messages);
}

#[test]
fn number_keys_focus_top_level_panes() {
    let mut state = DashboardState::new();

    handle_key(&mut state, char_key('2'));
    assert_eq!(state.focus(), FocusPane::Channels);

    handle_key(&mut state, char_key('3'));
    assert_eq!(state.focus(), FocusPane::Messages);

    handle_key(&mut state, char_key('4'));
    assert_eq!(state.focus(), FocusPane::Members);

    handle_key(&mut state, char_key('1'));
    assert_eq!(state.focus(), FocusPane::Guilds);
}

#[test]
fn number_keys_show_hidden_panes_before_focusing() {
    let mut state = DashboardState::new();
    state.toggle_pane_visibility(FocusPane::Guilds);
    state.toggle_pane_visibility(FocusPane::Channels);
    state.toggle_pane_visibility(FocusPane::Members);
    state.take_ui_state_save_request();

    handle_key(&mut state, char_key('1'));
    assert!(state.is_pane_visible(FocusPane::Guilds));
    assert_eq!(state.focus(), FocusPane::Guilds);
    assert!(state.take_ui_state_save_request().is_some());

    handle_key(&mut state, char_key('2'));
    assert!(state.is_pane_visible(FocusPane::Channels));
    assert_eq!(state.focus(), FocusPane::Channels);

    handle_key(&mut state, char_key('4'));
    assert!(state.is_pane_visible(FocusPane::Members));
    assert_eq!(state.focus(), FocusPane::Members);
}

#[test]
fn alt_arrows_and_alt_h_l_adjust_focused_side_pane_width() {
    let mut state = DashboardState::new();

    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, alt_key(KeyCode::Char('l')));
    assert_eq!(state.pane_width(FocusPane::Channels), 25);
    handle_key(&mut state, alt_key(KeyCode::Char('h')));
    assert_eq!(state.pane_width(FocusPane::Channels), 24);
    let _ = state.take_ui_state_save_request();

    handle_key(&mut state, alt_key(KeyCode::Right));
    assert_eq!(state.pane_width(FocusPane::Channels), 25);

    handle_key(&mut state, alt_key(KeyCode::Left));
    assert_eq!(state.pane_width(FocusPane::Channels), 24);
    assert_eq!(state.take_options_save_request(), None);
    let ui_state = state
        .take_ui_state_save_request()
        .expect("pane resize should request a UI state save");
    assert_eq!(ui_state.channel_list_width, 24);

    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, alt_key(KeyCode::Right));
    assert_eq!(state.pane_width(FocusPane::Channels), 24);
    assert_eq!(state.take_options_save_request(), None);
    assert_eq!(state.take_ui_state_save_request(), None);
}

#[test]
fn tab_cycles_skip_hidden_panes() {
    let mut state = DashboardState::new();
    state.toggle_pane_visibility(FocusPane::Channels);

    handle_key(&mut state, key(KeyCode::Tab));
    assert_eq!(state.focus(), FocusPane::Messages);

    state.toggle_pane_visibility(FocusPane::Members);
    handle_key(&mut state, key(KeyCode::Tab));
    assert_eq!(state.focus(), FocusPane::Guilds);
}

#[test]
fn tab_and_shift_tab_cycle_focus() {
    let mut state = DashboardState::new();
    let shift_tab = KeyEvent::new(KeyCode::Tab, KeyModifiers::SHIFT);

    handle_key(&mut state, key(KeyCode::Tab));
    assert_eq!(state.focus(), FocusPane::Channels);

    handle_key(&mut state, key(KeyCode::Tab));
    assert_eq!(state.focus(), FocusPane::Messages);

    handle_key(&mut state, shift_tab);
    assert_eq!(state.focus(), FocusPane::Channels);

    handle_key(&mut state, shift_tab);
    assert_eq!(state.focus(), FocusPane::Guilds);

    handle_key(&mut state, shift_tab);
    assert_eq!(state.focus(), FocusPane::Members);
}

#[test]
fn pane_filters_keep_text_editing_separate_from_navigation() {
    let mut guild_state = state_with_folder();
    guild_state.focus_pane(FocusPane::Guilds);
    handle_key(&mut guild_state, char_key('/'));

    handle_key(&mut guild_state, char_key('j'));
    handle_key(&mut guild_state, char_key('k'));

    assert_eq!(guild_state.guild_pane_filter_query(), Some("jk"));
    for (code, cursor) in [(KeyCode::Home, 0), (KeyCode::End, 2)] {
        handle_key(&mut guild_state, key(code));
        assert_eq!(guild_state.guild_pane_filter_cursor(), Some(cursor));
        assert_eq!(guild_state.guild_pane_filter_query(), Some("jk"));
    }

    let mut guild_state = state_with_folder();
    guild_state.focus_pane(FocusPane::Guilds);
    handle_key(&mut guild_state, char_key('/'));
    handle_key(&mut guild_state, char_key('s'));
    handle_key(&mut guild_state, key(KeyCode::Enter));

    assert_eq!(guild_state.guild_pane_filter_query(), Some("s"));
    assert_eq!(guild_state.selected_guild(), 0);

    handle_key(&mut guild_state, char_key('j'));
    assert_eq!(guild_state.guild_pane_filter_query(), Some("s"));
    assert_eq!(guild_state.selected_guild(), 1);

    handle_key(&mut guild_state, char_key('k'));
    assert_eq!(guild_state.guild_pane_filter_query(), Some("s"));
    assert_eq!(guild_state.selected_guild(), 0);

    let mut channel_state = state_with_channel_tree();
    channel_state.focus_pane(FocusPane::Channels);
    handle_key(&mut channel_state, char_key('/'));

    handle_key(&mut channel_state, char_key('j'));
    handle_key(&mut channel_state, char_key('k'));

    assert_eq!(channel_state.channel_pane_filter_query(), Some("jk"));
    for (code, cursor) in [(KeyCode::Home, 0), (KeyCode::End, 2)] {
        handle_key(&mut channel_state, key(code));
        assert_eq!(channel_state.channel_pane_filter_cursor(), Some(cursor));
        assert_eq!(channel_state.channel_pane_filter_query(), Some("jk"));
    }

    let mut channel_state = state_with_channel_tree();
    channel_state.focus_pane(FocusPane::Channels);
    handle_key(&mut channel_state, char_key('/'));
    handle_key(&mut channel_state, char_key('a'));
    handle_key(&mut channel_state, key(KeyCode::Enter));

    assert_eq!(channel_state.channel_pane_filter_query(), Some("a"));
    assert_eq!(channel_state.selected_channel(), 0);

    handle_key(&mut channel_state, char_key('j'));
    assert_eq!(channel_state.channel_pane_filter_query(), Some("a"));
    assert_eq!(channel_state.selected_channel(), 1);

    handle_key(&mut channel_state, char_key('k'));
    assert_eq!(channel_state.channel_pane_filter_query(), Some("a"));
    assert_eq!(channel_state.selected_channel(), 0);

    let mut channel_state = state_with_channel_tree();
    channel_state.focus_pane(FocusPane::Channels);
    handle_key(&mut channel_state, char_key('/'));
    handle_key(&mut channel_state, key(KeyCode::Enter));

    assert_eq!(channel_state.channel_pane_filter_query(), Some(""));
    assert_eq!(channel_state.selected_channel(), 0);

    handle_key(&mut channel_state, char_key('j'));
    assert_eq!(channel_state.channel_pane_filter_query(), Some(""));
    assert_eq!(channel_state.selected_channel(), 1);
}

#[test]
fn navigation_selection_ignores_modified_j_and_k() {
    let mut state = state_with_messages(1);
    state.open_options_popup();

    handle_key(&mut state, ctrl_key('j'));
    assert_eq!(state.selected_option_index(), Some(0));

    handle_key(&mut state, char_key('j'));
    assert_eq!(state.selected_option_index(), Some(1));

    handle_key(&mut state, ctrl_key('k'));
    assert_eq!(state.selected_option_index(), Some(1));

    handle_key(&mut state, char_key('k'));
    assert_eq!(state.selected_option_index(), Some(0));
}

#[test]
fn navigation_selection_uses_configured_row_movement_keys() {
    let mut state = state_with_messages_from_state(
        state_with_keymap(KeymapOptions {
            mappings: [
                ("SelectNext".to_owned(), KeymapBinding::one("n")),
                ("SelectPrevious".to_owned(), KeymapBinding::one("p")),
                ("HalfPageDown".to_owned(), KeymapBinding::one("down")),
                ("HalfPageUp".to_owned(), KeymapBinding::one("up")),
                ("JumpTop".to_owned(), KeymapBinding::one("z z")),
                ("JumpBottom".to_owned(), KeymapBinding::one("Z")),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        }),
        2,
    );
    state.focus_pane(FocusPane::Messages);

    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.selected_message(), 1);
    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.selected_message(), 0);

    state.open_options_popup();

    handle_key(&mut state, char_key('j'));
    assert_eq!(state.selected_option_index(), Some(0));

    handle_key(&mut state, char_key('n'));
    assert_eq!(state.selected_option_index(), Some(1));

    handle_key(&mut state, char_key('p'));
    assert_eq!(state.selected_option_index(), Some(0));

    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.selected_option_index(), Some(1));

    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.selected_option_index(), Some(0));

    handle_key(&mut state, ctrl_key('n'));
    assert_eq!(state.selected_option_index(), Some(1));

    handle_key(&mut state, ctrl_key('p'));
    assert_eq!(state.selected_option_index(), Some(0));

    let last = state.display_option_items().len().saturating_sub(1);
    handle_key(&mut state, char_key('Z'));
    assert_eq!(state.selected_option_index(), Some(last));

    handle_key(&mut state, char_key('z'));
    assert_eq!(state.selected_option_index(), Some(last));
    handle_key(&mut state, char_key('z'));
    assert_eq!(state.selected_option_index(), Some(0));
}

#[test]
fn modified_arrows_use_configured_navigation_actions() {
    let mut state = state_with_keymap(KeymapOptions {
        mappings: [
            ("HalfPageDown", "<S-down>"),
            ("HalfPageUp", "<S-up>"),
            ("ScrollViewportDown", "<C-down>"),
            ("ScrollViewportUp", "<C-up>"),
        ]
        .into_iter()
        .map(|(action, key)| (action.to_owned(), KeymapBinding::one(key)))
        .collect(),
        ..Default::default()
    });
    for id in 1..=8 {
        state.push_event(guild_create_event(GuildCreateFixture {
            name: format!("guild {id}"),
            ..GuildCreateFixture::new(Id::new(id))
        }));
    }
    state.focus_pane(FocusPane::Guilds);
    state.set_guild_view_height(4);
    assert!(state.select_visible_pane_row(FocusPane::Guilds, 0));

    for (code, modifiers, selected, scroll) in [
        (KeyCode::Down, KeyModifiers::SHIFT, 2, 0),
        (KeyCode::Up, KeyModifiers::SHIFT, 0, 0),
        (KeyCode::Down, KeyModifiers::CONTROL, 0, 1),
        (KeyCode::Up, KeyModifiers::CONTROL, 0, 0),
    ] {
        handle_key(&mut state, KeyEvent::new(code, modifiers));
        assert_eq!(
            (state.selected_guild(), state.guild_scroll()),
            (selected, scroll),
            "{modifiers:?} + {code:?} should use the configured action"
        );
    }
}

#[test]
fn uppercase_h_l_scroll_focused_side_panes_horizontally() {
    let mut state = state_with_messages(1);

    handle_key(&mut state, char_key('L'));
    assert_eq!(state.guild_horizontal_scroll(), 1);

    handle_key(&mut state, char_key('H'));
    handle_key(&mut state, char_key('H'));
    assert_eq!(state.guild_horizontal_scroll(), 0);

    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, char_key('L'));
    assert_eq!(state.channel_horizontal_scroll(), 1);

    let mut state = state_with_members(1);
    state.focus_pane(FocusPane::Members);
    handle_key(&mut state, char_key('L'));
    assert_eq!(state.member_horizontal_scroll(), 1);

    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, char_key('L'));
    assert_eq!(state.member_horizontal_scroll(), 1);
}

#[test]
fn uppercase_j_k_scroll_focused_pane_viewport_without_moving_selection() {
    let mut guild_state = DashboardState::new();
    for id in 1..=8 {
        guild_state.push_event(guild_create_event(GuildCreateFixture {
            name: format!("guild {id}"),
            ..GuildCreateFixture::new(Id::new(id))
        }));
    }
    guild_state.focus_pane(FocusPane::Guilds);
    guild_state.set_guild_view_height(3);
    let selected_guild = guild_state.selected_guild();

    handle_key(&mut guild_state, char_key('J'));
    assert_eq!(guild_state.selected_guild(), selected_guild);
    assert_eq!(guild_state.guild_scroll(), 1);
    handle_key(&mut guild_state, char_key('K'));
    assert_eq!(guild_state.guild_scroll(), 0);

    let mut channel_state = DashboardState::new();
    channel_state.push_event(guild_create_event(GuildCreateFixture {
        channels: (1..=8)
            .map(|id| ChannelInfo {
                guild_id: Some(Id::new(1)),
                position: Some(id as i32),
                name: format!("c{id}"),
                ..ChannelInfo::test(Id::new(10 + id), "GuildText")
            })
            .collect(),
        ..GuildCreateFixture::new(Id::new(1))
    }));
    channel_state.confirm_selected_guild();
    channel_state.focus_pane(FocusPane::Channels);
    channel_state.set_channel_view_height(3);
    let selected_channel = channel_state.selected_channel();

    handle_key(&mut channel_state, char_key('J'));
    assert_eq!(channel_state.selected_channel(), selected_channel);
    assert_eq!(channel_state.channel_scroll(), 1);

    let mut member_state = state_with_members(8);
    member_state.focus_pane(FocusPane::Members);
    member_state.set_member_view_height(3);
    let selected_member = member_state.selected_member();

    handle_key(&mut member_state, char_key('J'));
    assert_eq!(member_state.selected_member(), selected_member);
    assert_eq!(member_state.member_scroll(), 1);
}

#[test]
fn viewport_scroll_uses_configured_keys_in_side_panes() {
    let mut state = state_with_keymap(KeymapOptions {
        mappings: [
            ("ScrollViewportDown".to_owned(), KeymapBinding::one("N")),
            ("ScrollViewportUp".to_owned(), KeymapBinding::one("P")),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    });
    state.push_event(guild_create_event(GuildCreateFixture {
        channels: (0..8)
            .map(|index| ChannelInfo {
                guild_id: Some(Id::new(1)),
                position: Some(index as i32),
                name: format!("c{index}"),
                ..ChannelInfo::test(Id::new(10 + index), "GuildText")
            })
            .collect(),
        ..GuildCreateFixture::new(Id::new(1))
    }));
    state.confirm_selected_guild();
    state.focus_pane(FocusPane::Channels);
    state.set_channel_view_height(3);

    handle_key(&mut state, char_key('J'));
    assert_eq!(state.channel_scroll(), 0);
    handle_key(&mut state, char_key('N'));
    assert_eq!(state.channel_scroll(), 1);
    handle_key(&mut state, char_key('P'));
    assert_eq!(state.channel_scroll(), 0);
}

#[test]
fn enter_opens_member_actions_from_member_pane() {
    let mut state = state_with_members(1);
    state.focus_pane(FocusPane::Members);

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(command, None);
    assert!(state.is_member_action_menu_active());
    assert!(!state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::UserProfile));
}

#[test]
fn h_l_and_left_right_move_focus_without_toggling_tree_nodes() {
    let mut guild_state = state_with_folder();
    guild_state.focus_pane(FocusPane::Guilds);

    handle_key(&mut guild_state, char_key('h'));
    assert_eq!(guild_state.focus(), FocusPane::Members);
    assert_selected_folder_collapsed(&guild_state, false);

    handle_key(&mut guild_state, char_key('l'));
    assert_eq!(guild_state.focus(), FocusPane::Guilds);
    assert_selected_folder_collapsed(&guild_state, false);

    handle_key(&mut guild_state, key(KeyCode::Left));
    assert_eq!(guild_state.focus(), FocusPane::Members);
    assert_selected_folder_collapsed(&guild_state, false);

    handle_key(&mut guild_state, key(KeyCode::Right));
    assert_eq!(guild_state.focus(), FocusPane::Guilds);
    assert_selected_folder_collapsed(&guild_state, false);

    let mut channel_state = state_with_channel_tree();
    channel_state.focus_pane(FocusPane::Channels);

    handle_key(&mut channel_state, char_key('l'));
    assert_eq!(channel_state.focus(), FocusPane::Messages);
    assert_selected_channel_category_collapsed(&channel_state, false);

    handle_key(&mut channel_state, char_key('h'));
    assert_eq!(channel_state.focus(), FocusPane::Channels);
    assert_selected_channel_category_collapsed(&channel_state, false);

    handle_key(&mut channel_state, key(KeyCode::Left));
    assert_eq!(channel_state.focus(), FocusPane::Guilds);
    assert_selected_channel_category_collapsed(&channel_state, false);

    handle_key(&mut channel_state, key(KeyCode::Right));
    assert_eq!(channel_state.focus(), FocusPane::Channels);
    assert_selected_channel_category_collapsed(&channel_state, false);
}

fn push_second_test_guild(state: &mut DashboardState) {
    let guild_id = Id::new(2);
    state.push_event(guild_create_event(message_test_guild_fixture(
        guild_id,
        Id::new(20),
        vec![ChannelInfo {
            guild_id: Some(guild_id),
            position: Some(0),
            name: "lobby".to_owned(),
            last_message_id: Some(Id::new(1)),
            message_count: Some(1),
            ..ChannelInfo::test(Id::new(31), "text")
        }],
        MESSAGE_TEST_PERMISSIONS,
    )));
}

fn open_test_guild_with_enter(
    state: &mut DashboardState,
    guild_id: Id<GuildMarker>,
) -> Option<AppCommand> {
    let row = state
        .guild_pane_entries()
        .iter()
        .position(
            |entry| matches!(entry, GuildPaneEntry::Guild { state, .. } if state.id == guild_id),
        )
        .expect("fixture guild is visible");
    state.focus_pane(FocusPane::Guilds);
    crate::tui::ui::sync_view_heights(dashboard_area(), state);
    assert!(state.select_visible_pane_row(FocusPane::Guilds, row));
    handle_key(state, key(KeyCode::Enter))
}

#[test]
fn switching_servers_reopens_the_last_channel_opened_there() {
    let mut state = state_with_channel_tree();
    push_second_test_guild(&mut state);
    select_test_channel(&mut state, Id::new(12));

    let command = open_test_guild_with_enter(&mut state, Id::new(2));
    assert_eq!(command, None);
    assert_eq!(state.selected_channel_id(), None);
    select_test_channel(&mut state, Id::new(31));

    let command = open_test_guild_with_enter(&mut state, Id::new(1));
    assert_eq!(state.selected_channel_id(), Some(Id::new(12)));
    assert_eq!(state.focus(), FocusPane::Channels);
    let random_row = state
        .channel_pane_entries()
        .iter()
        .position(|entry| entry.channel_id() == Some(Id::new(12)));
    assert_eq!(Some(state.selected_channel()), random_row);
    assert_eq!(
        command,
        Some(AppCommand::SubscribeGuildChannel {
            guild_id: Id::new(1),
            channel_id: Id::new(12),
        })
    );

    let command = open_test_guild_with_enter(&mut state, Id::new(2));
    assert_eq!(state.selected_channel_id(), Some(Id::new(31)));
    assert_eq!(
        command,
        Some(AppCommand::SubscribeGuildChannel {
            guild_id: Id::new(2),
            channel_id: Id::new(31),
        })
    );
}

#[test]
fn last_opened_channels_are_saved_and_restored_on_the_next_start() {
    let mut state = state_with_channel_tree();
    push_second_test_guild(&mut state);
    select_test_channel(&mut state, Id::new(12));
    open_test_guild_with_enter(&mut state, Id::new(2));
    select_test_channel(&mut state, Id::new(31));

    let saved = state
        .take_ui_state_save_request()
        .expect("opening a channel requests a ui state save");
    assert_eq!(saved.last_opened_channels, vec![Id::new(31), Id::new(12)]);

    // Reopening the same channel keeps one entry per server.
    select_test_channel(&mut state, Id::new(31));
    assert_eq!(state.take_ui_state_save_request(), None);

    let restarted = DashboardState::new_with_options(
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        saved,
    );
    let mut restarted = state_with_channel_tree_from_state(restarted);
    push_second_test_guild(&mut restarted);
    let command = open_test_guild_with_enter(&mut restarted, Id::new(1));
    assert_eq!(restarted.selected_channel_id(), Some(Id::new(12)));
    assert!(command.is_some());
}

fn restart_with_saved_ui_state(state: &mut DashboardState) -> DashboardState {
    let saved = state
        .take_ui_state_save_request()
        .expect("opening a server requests a ui state save");
    let mut restarted = DashboardState::new_with_options(
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        Default::default(),
        saved,
    );
    push_test_ready(&mut restarted, Id::new(20));
    restarted
}

#[test]
fn launch_reopens_the_last_server_and_channel() {
    let mut state = state_with_channel_tree();
    push_second_test_guild(&mut state);
    open_test_guild_with_enter(&mut state, Id::new(2));
    select_test_channel(&mut state, Id::new(31));

    let mut restarted = restart_with_saved_ui_state(&mut state);
    restarted.push_event(guild_create_event(message_test_guild_fixture(
        Id::new(1),
        Id::new(20),
        Vec::new(),
        MESSAGE_TEST_PERMISSIONS,
    )));
    push_second_test_guild(&mut restarted);
    restarted.push_event(AppEvent::ReadySnapshotComplete {
        snapshot: Default::default(),
    });

    assert_eq!(restarted.selected_guild_id(), Some(Id::new(2)));
    assert_eq!(restarted.selected_guild_cursor_id(), Some(Id::new(2)));
    assert_eq!(restarted.selected_channel_id(), Some(Id::new(31)));
    assert_eq!(restarted.focus(), FocusPane::Channels);
    assert!(
        restarted
            .drain_pending_commands()
            .contains(&AppCommand::SubscribeGuildChannel {
                guild_id: Id::new(2),
                channel_id: Id::new(31),
            })
    );
}

#[test]
fn launch_reopens_a_last_dm_that_arrives_after_ready() {
    let mut state = state_with_direct_message("dm");
    select_test_channel(&mut state, Id::new(20));

    let mut restarted = restart_with_saved_ui_state(&mut state);
    restarted.push_event(AppEvent::ReadySnapshotComplete {
        snapshot: Default::default(),
    });
    restarted.push_event(AppEvent::ChannelUpsert(ChannelInfo::test(
        Id::new(20),
        "dm",
    )));
    restarted.push_event(AppEvent::ReadySupplementalComplete {
        private_channel_ids: vec![Id::new(20)],
    });

    assert_eq!(restarted.selected_channel_id(), Some(Id::new(20)));
    assert!(
        restarted
            .drain_pending_commands()
            .contains(&AppCommand::SubscribeDirectMessage {
                channel_id: Id::new(20),
            })
    );
}

#[test]
fn selection_keys_wrap_in_server_channel_and_member_panes() {
    let mut state = state_with_members(3);
    let last_guild = state.guild_pane_filtered_entries().len() - 1;
    state.focus_pane(FocusPane::Guilds);
    handle_key(&mut state, char_key('g'));
    handle_key(&mut state, char_key('g'));
    handle_key(&mut state, char_key('k'));
    assert_eq!(state.selected_guild(), last_guild);
    handle_key(&mut state, char_key('j'));
    assert_eq!(state.selected_guild(), 0);

    state.focus_pane(FocusPane::Members);
    handle_key(&mut state, char_key('k'));
    assert_eq!(state.selected_member(), 2);
    handle_key(&mut state, char_key('j'));
    assert_eq!(state.selected_member(), 0);

    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, char_key('k'));
    assert_eq!(state.selected_channel(), 2);
    handle_key(&mut state, char_key('j'));
    assert_eq!(state.selected_channel(), 0);
}

#[test]
fn selection_keys_stop_at_the_ends_when_wrapping_is_off() {
    let no_wrap_state = || {
        DashboardState::new_with_display_options(DisplayOptions {
            wrap_selection: false,
            ..DisplayOptions::default()
        })
    };
    let hold = |state: &mut DashboardState, value: char| {
        for _ in 0..30 {
            handle_key(state, char_key(value));
        }
    };

    let mut state = state_with_members_from_state(no_wrap_state(), 3);
    let last_guild = state.guild_pane_filtered_entries().len() - 1;
    state.focus_pane(FocusPane::Guilds);
    hold(&mut state, 'j');
    assert_eq!(state.selected_guild(), last_guild);
    hold(&mut state, 'k');
    assert_eq!(state.selected_guild(), 0);

    state.focus_pane(FocusPane::Members);
    hold(&mut state, 'j');
    assert_eq!(state.selected_member(), 2);
    hold(&mut state, 'k');
    assert_eq!(state.selected_member(), 0);

    state.open_options_popup();
    hold(&mut state, 'j');
    assert!(state.selected_option_index() > Some(1));
    hold(&mut state, 'k');
    assert_eq!(state.selected_option_index(), Some(0));

    let mut state = state_with_channel_tree_from_state(no_wrap_state());
    state.focus_pane(FocusPane::Channels);
    hold(&mut state, 'j');
    assert_eq!(state.selected_channel(), 2);
    hold(&mut state, 'k');
    assert_eq!(state.selected_channel(), 0);
}
