use super::*;

#[test]
fn composer_requires_selected_channel() {
    let mut state = DashboardState::new();

    handle_key(&mut state, char_key('i'));
    assert!(!state.is_composing());

    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));

    handle_key(&mut state, char_key('i'));
    assert!(state.is_composing());
    assert_eq!(state.focus(), FocusPane::Messages);
}

#[test]
fn ctrl_t_translates_and_toggles_the_active_composer_input() {
    let mut state = state_with_channel_permissions(PERM_VIEW_CHANNEL | PERM_SEND_MESSAGES);
    state.apply_translation_options(TranslationOptions {
        provider: Some(TranslationProviderKind::LibreTranslate),
        composer_target_language: Some("en".to_owned()),
        ..Default::default()
    });
    state.start_composer();
    state.insert_composer_text_at_cursor("안녕하세요");

    let command = handle_key(&mut state, ctrl_key('t'));

    assert_eq!(
        command,
        Some(AppCommand::Translate {
            request_id: 1,
            target: crate::discord::TranslationTarget::Composer,
            target_language: "en".to_owned(),
            content: "안녕하세요".to_owned(),
        })
    );

    state.push_event(AppEvent::TranslationCompleted {
        request_id: 1,
        target: crate::discord::TranslationTarget::Composer,
        translated_text: "hello".to_owned(),
    });
    assert_eq!(state.composer_input(), "hello");

    assert_eq!(handle_key(&mut state, ctrl_key('t')), None);
    assert_eq!(state.composer_input(), "안녕하세요");
    assert_eq!(handle_key(&mut state, ctrl_key('t')), None);
    assert_eq!(state.composer_input(), "hello");
}

#[test]
fn enter_confirms_long_message_file_upload() {
    let permissions = PERM_VIEW_CHANNEL | PERM_SEND_MESSAGES | PERM_ATTACH_FILES;
    let draft = "x".repeat(2_001);

    let mut send = state_with_channel_permissions(permissions);
    send.start_composer();
    send.insert_composer_text_at_cursor(&draft);
    assert_eq!(handle_key(&mut send, key(KeyCode::Enter)), None);
    assert!(
        send.is_active_modal_popup(
            crate::tui::state::ActiveModalPopupKind::LongMessageConfirmation
        )
    );

    assert!(matches!(
        handle_key(&mut send, key(KeyCode::Enter)),
        Some(AppCommand::SendMessage { attachments, .. })
            if attachments.first().is_some_and(|file| file.filename == "message.txt")
    ));
    assert!(
        !send.is_active_modal_popup(
            crate::tui::state::ActiveModalPopupKind::LongMessageConfirmation
        )
    );
}

#[test]
fn thread_edit_shortcuts_cycle_selectors_submit_and_cancel() {
    let mut state = state_with_forum_channel_posts();
    state.open_thread_edit(Id::new(31));

    // Fixed arrow keys move the field selection even though the form can scroll.
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Down));

    let initial = state
        .thread_edit_view()
        .expect("edit view")
        .auto_archive_label;

    // `l` cycles the value forward and `h` back, matching the arrow keys.
    handle_key(&mut state, char_key('l'));
    let forward = state
        .thread_edit_view()
        .expect("edit view")
        .auto_archive_label;
    assert_ne!(initial, forward);

    handle_key(&mut state, char_key('h'));
    let back = state
        .thread_edit_view()
        .expect("edit view")
        .auto_archive_label;
    assert_eq!(initial, back);

    assert!(matches!(
        handle_key(&mut state, char_key('s')),
        Some(AppCommand::EditThread { channel_id, .. }) if channel_id == Id::new(31)
    ));
    assert!(!state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::ThreadEdit));

    let mut state = state_with_forum_channel_posts();
    state.open_thread_edit(Id::new(31));
    handle_key(&mut state, char_key('c'));

    assert!(!state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::ThreadEdit));
}

#[test]
fn page_keys_move_nested_tag_pickers_with_the_shared_list_viewport() {
    {
        let mut state = state_with_forum_channel_posts();
        handle_key(&mut state, char_key('i'));
        for _ in 0..3 {
            handle_key(&mut state, key(KeyCode::Down));
        }
        handle_key(&mut state, key(KeyCode::Enter));
        crate::tui::ui::sync_view_heights(dashboard_area(), &mut state);

        handle_key(&mut state, ctrl_key('d'));
        handle_key(&mut state, ctrl_key('d'));
        let view = state.forum_post_composer_view().expect("forum tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(10));
        assert!(view.tag_scroll > 0);

        handle_key(&mut state, ctrl_key('u'));
        handle_key(&mut state, ctrl_key('u'));
        let view = state.forum_post_composer_view().expect("forum tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(0));

        handle_key(&mut state, char_key('G'));
        let view = state.forum_post_composer_view().expect("forum tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(11));
        handle_key(&mut state, char_key('g'));
        handle_key(&mut state, char_key('g'));
        let view = state.forum_post_composer_view().expect("forum tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(0));
    }

    {
        let mut state = state_with_forum_channel_posts();
        state.open_thread_edit(Id::new(31));
        handle_key(&mut state, key(KeyCode::Down));
        handle_key(&mut state, key(KeyCode::Enter));
        crate::tui::ui::sync_view_heights(dashboard_area(), &mut state);

        handle_key(&mut state, ctrl_key('d'));
        handle_key(&mut state, ctrl_key('d'));
        let view = state.thread_edit_view().expect("thread tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(10));
        assert!(view.tag_scroll > 0);

        handle_key(&mut state, ctrl_key('u'));
        handle_key(&mut state, ctrl_key('u'));
        let view = state.thread_edit_view().expect("thread tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(0));

        handle_key(&mut state, char_key('G'));
        let view = state.thread_edit_view().expect("thread tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(11));
        handle_key(&mut state, char_key('g'));
        handle_key(&mut state, char_key('g'));
        let view = state.thread_edit_view().expect("thread tag picker");
        assert_eq!(view.tags.iter().position(|tag| tag.active), Some(0));
    }
}

#[test]
fn forum_parent_composer_key_opens_post_overlay() {
    let mut state = state_with_forum_channel_posts();

    handle_key(&mut state, char_key('i'));

    assert!(!state.is_composing());
    assert!(
        state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::ForumPostComposer)
    );
    assert_eq!(
        state
            .forum_post_composer_view()
            .map(|view| view.channel_label),
        Some("#announcements".to_owned())
    );
}

#[test]
fn forum_post_overlay_requires_enter_before_text_editing() {
    let mut state = state_with_forum_channel_posts();
    handle_key(&mut state, char_key('i'));

    handle_key(&mut state, char_key('x'));

    assert_eq!(
        state.forum_post_composer_view().map(|view| view.title),
        Some(String::new())
    );

    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('x'));
    handle_key(&mut state, key(KeyCode::Esc));

    let view = state
        .forum_post_composer_view()
        .expect("forum post modal should still be open after canceling edit");
    assert_eq!(view.title, "x");
    assert_eq!(view.editing_field, None);
}

#[test]
fn forum_post_overlay_shortcuts_submit_and_cancel() {
    let attachment = temp_upload_file("forum post.txt", b"attachment body");
    let mut state = state_with_forum_channel_posts();
    handle_key(&mut state, char_key('i'));

    handle_key(&mut state, key(KeyCode::Enter));
    for value in "Need help".chars() {
        handle_key(&mut state, char_key(value));
    }
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, key(KeyCode::Tab));
    handle_key(&mut state, key(KeyCode::Enter));
    for value in "The client crashes".chars() {
        handle_key(&mut state, char_key(value));
    }
    assert!(handle_paste(
        &mut state,
        attachment.to_str().expect("temp path is valid unicode"),
    ));
    handle_key(&mut state, key(KeyCode::Enter));

    let Some(AppCommand::CreateForumPost { post }) = handle_key(&mut state, char_key('s')) else {
        panic!("forum post overlay should submit create command with its submit shortcut");
    };

    assert_eq!(post.channel_id, Id::new(20));
    assert_eq!(post.title, "Need help");
    assert_eq!(post.content, "The client crashes");
    assert_eq!(post.attachments.len(), 1);
    assert_eq!(post.attachments[0].filename, "forum post.txt");
    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::ForumPostComposer)
    );
    remove_temp_upload_file(&attachment);

    let mut state = state_with_forum_channel_posts();
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('c'));

    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::ForumPostComposer)
    );
}

#[test]
fn composer_treats_shortcut_characters_as_text() {
    for (case, input, debug_stays_closed) in [
        ("number_keys_type_digits_while_composing", "4", false),
        ("composer_treats_vim_keys_as_text", "jk", false),
        ("backtick_types_while_composing", "`", true),
    ] {
        let mut state = state_with_channel_tree();
        state.focus_pane(FocusPane::Channels);
        handle_key(&mut state, key(KeyCode::Down));
        handle_key(&mut state, key(KeyCode::Enter));
        handle_key(&mut state, char_key('i'));

        for value in input.chars() {
            handle_key(&mut state, char_key(value));
        }

        assert_eq!(state.focus(), FocusPane::Messages, "{case}");
        assert!(state.is_composing(), "{case}");
        assert_eq!(state.composer_input(), input, "{case}");
        if debug_stays_closed {
            assert!(
                !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::DebugLog),
                "{case}"
            );
        }
    }
}

#[test]
fn esc_closes_composer_without_clearing_draft() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for value in "draft".chars() {
        handle_key(&mut state, char_key(value));
    }

    handle_key(&mut state, key(KeyCode::Esc));

    assert!(!state.is_composing());
    assert_eq!(state.composer_input(), "draft");
    assert!(!state.should_quit());

    handle_key(&mut state, char_key('i'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "draft");
    assert_eq!(state.composer_cursor_byte_index(), "draft".len());
}

#[test]
fn ctrl_c_clears_composer_without_quitting() {
    let attachment = temp_upload_file("clear attachment.txt", b"attached");
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for value in "draft".chars() {
        handle_key(&mut state, char_key(value));
    }
    assert!(handle_paste(
        &mut state,
        attachment.to_str().expect("temp path is valid unicode"),
    ));

    handle_key(&mut state, ctrl_key('c'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
    assert_eq!(state.composer_cursor_byte_index(), 0);
    assert!(state.pending_composer_attachments().is_empty());
    assert!(!state.should_quit());
    remove_temp_upload_file(&attachment);
}

#[test]
fn plus_colon_in_composer_opens_reaction_picker_for_selected_message() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, char_key('i'));

    handle_key(&mut state, char_key('+'));
    handle_key(&mut state, char_key(':'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
    assert!(
        state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
    assert_eq!(state.emoji_reaction_filter(), None);
    assert!(!state.is_editing_emoji_reaction_filter());

    let command = handle_key(&mut state, char_key('2'));

    assert_eq!(
        command,
        Some(AppCommand::AddReaction {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            emoji: ReactionEmoji::Unicode("❤️".to_owned()),
        })
    );
    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
}

#[test]
fn plus_colon_without_selected_message_stays_composer_text() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    handle_key(&mut state, char_key('+'));
    handle_key(&mut state, char_key(':'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "+:");
    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
}

#[test]
fn composer_ignores_unhandled_control_characters() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    handle_key(&mut state, ctrl_key('a'));
    handle_key(&mut state, ctrl_key('l'));
    handle_key(&mut state, ctrl_key('k'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
}

#[test]
fn modified_enter_and_ctrl_j_insert_newline_while_composing() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('h'));
    handle_key(&mut state, shift_enter());
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, ctrl_enter());
    handle_key(&mut state, char_key('j'));
    handle_key(&mut state, alt_enter());
    handle_key(&mut state, char_key('k'));
    handle_key(&mut state, ctrl_key('j'));
    handle_key(&mut state, char_key('l'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "h\ni\nj\nk\nl");

    let mut completion_state = state_with_channel_tree();
    completion_state.focus_pane(FocusPane::Channels);
    handle_key(&mut completion_state, key(KeyCode::Down));
    handle_key(&mut completion_state, key(KeyCode::Enter));
    handle_key(&mut completion_state, char_key('i'));
    for ch in ":heart".chars() {
        handle_key(&mut completion_state, char_key(ch));
    }

    handle_key(&mut completion_state, shift_enter());
    handle_key(&mut completion_state, char_key('x'));

    assert!(completion_state.is_composing());
    assert_eq!(completion_state.composer_input(), ":heart\nx");
}

#[test]
fn composer_cursor_edits_in_middle() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for value in "abcd".chars() {
        handle_key(&mut state, char_key(value));
    }

    handle_key(&mut state, key(KeyCode::Left));
    handle_key(&mut state, key(KeyCode::Left));
    handle_key(&mut state, char_key('X'));
    assert_eq!(state.composer_input(), "abXcd");
    assert_eq!(state.composer_cursor_byte_index(), 3);

    handle_key(&mut state, key(KeyCode::Backspace));
    assert_eq!(state.composer_input(), "abcd");
    assert_eq!(state.composer_cursor_byte_index(), 2);

    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(state.composer_input(), "abd");
    assert_eq!(state.composer_cursor_byte_index(), 2);

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, char_key('>'));
    handle_key(&mut state, key(KeyCode::End));
    handle_key(&mut state, char_key('!'));

    assert_eq!(state.composer_input(), ">abd!");
    assert_eq!(
        state.composer_cursor_byte_index(),
        state.composer_input().len()
    );
}

#[test]
fn modified_backspace_and_ctrl_w_delete_previous_composer_word() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    assert!(handle_paste(&mut state, "hello brave world"));
    handle_key(
        &mut state,
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::CONTROL),
    );

    assert_eq!(state.composer_input(), "hello brave ");
    assert_eq!(state.composer_cursor_byte_index(), "hello brave ".len());

    handle_key(&mut state, ctrl_key('w'));

    assert_eq!(state.composer_input(), "hello ");
    assert_eq!(state.composer_cursor_byte_index(), "hello ".len());

    assert!(handle_paste(&mut state, "brave world"));
    handle_key(
        &mut state,
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::ALT),
    );

    assert_eq!(state.composer_input(), "hello brave ");
    assert_eq!(state.composer_cursor_byte_index(), "hello brave ".len());
}

#[test]
fn modified_delete_removes_next_composer_word() {
    for modifiers in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
        let mut state = state_with_channel_tree();
        state.focus_pane(FocusPane::Channels);
        handle_key(&mut state, key(KeyCode::Down));
        handle_key(&mut state, key(KeyCode::Enter));
        handle_key(&mut state, char_key('i'));

        assert!(handle_paste(&mut state, "hello brave world"));
        handle_key(&mut state, key(KeyCode::Home));
        handle_key(&mut state, KeyEvent::new(KeyCode::Delete, modifiers));

        assert_eq!(state.composer_input(), "brave world");
        assert_eq!(state.composer_cursor_byte_index(), 0);
    }
}

#[test]
fn ctrl_u_and_ctrl_k_delete_to_composer_line_boundaries() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    assert!(handle_paste(&mut state, "alpha\nbrave world\nomega"));
    for _ in 0.."world\nomega".chars().count() {
        handle_key(&mut state, key(KeyCode::Left));
    }

    handle_key(&mut state, ctrl_key('k'));

    assert_eq!(state.composer_input(), "alpha\nbrave \nomega");
    assert_eq!(state.composer_cursor_byte_index(), "alpha\nbrave ".len());

    handle_key(&mut state, ctrl_key('u'));

    assert_eq!(state.composer_input(), "alpha\n\nomega");
    assert_eq!(state.composer_cursor_byte_index(), "alpha\n".len());
}

#[test]
fn composer_keymap_can_remap_editor_and_delete_word() {
    let state = state_with_keymap(KeymapOptions {
        composer: [
            ("OpenEditor".to_owned(), KeymapBinding::one("<C-o>")),
            (
                "DeletePreviousWord".to_owned(),
                KeymapBinding::one("<A-backspace>"),
            ),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    });
    let mut state = state_with_messages_from_state(state, 1);
    state.start_composer();
    assert!(state.is_composing());
    for value in "hello brave world".chars() {
        state.push_composer_char(value);
    }

    handle_key(
        &mut state,
        KeyEvent::new(KeyCode::Char('e'), KeyModifiers::CONTROL),
    );
    assert!(!state.take_open_composer_in_editor_request());

    handle_key(
        &mut state,
        KeyEvent::new(KeyCode::Char('o'), KeyModifiers::CONTROL),
    );
    assert!(state.take_open_composer_in_editor_request());

    handle_key(&mut state, ctrl_key('w'));
    assert_eq!(state.composer_input(), "hello brave world");

    handle_key(
        &mut state,
        KeyEvent::new(KeyCode::Backspace, KeyModifiers::ALT),
    );
    assert_eq!(state.composer_input(), "hello brave ");
}

#[test]
fn composer_up_down_moves_cursor_between_lines() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    assert!(handle_paste(&mut state, "abc\nde\nfghi"));

    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.composer_cursor_byte_index(), "abc\nde".len());

    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.composer_cursor_byte_index(), "ab".len());

    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.composer_cursor_byte_index(), "abc\nde".len());

    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.composer_cursor_byte_index(), "abc\nde\nfg".len());

    state.clear_composer_input();
    assert!(handle_paste(&mut state, "가나\nabc"));

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, key(KeyCode::Right));
    handle_key(&mut state, key(KeyCode::Down));

    assert_eq!(state.composer_cursor_byte_index(), "가나\nab".len());
    assert!(
        state
            .composer_input()
            .is_char_boundary(state.composer_cursor_byte_index())
    );
}

#[test]
fn paste_inserts_text_while_composing() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    assert!(handle_paste(&mut state, "hello\r\nworld"));

    assert_eq!(state.composer_input(), "hello\nworld");
}

#[test]
fn paste_inserts_text_at_composer_cursor() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for value in "helloworld".chars() {
        handle_key(&mut state, char_key(value));
    }
    for _ in 0..5 {
        handle_key(&mut state, key(KeyCode::Left));
    }

    assert!(handle_paste(&mut state, " "));

    assert_eq!(state.composer_input(), "hello world");
    assert_eq!(state.composer_cursor_byte_index(), "hello ".len());
}

#[test]
fn paste_file_path_respects_attach_permission() {
    let path = temp_upload_file("paste path.txt", b"hello");
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    assert!(handle_paste(
        &mut state,
        path.to_str().expect("temp path is valid unicode")
    ));

    assert_eq!(state.composer_input(), "");
    assert_eq!(state.pending_composer_attachments().len(), 1);
    assert_eq!(
        state.pending_composer_attachments()[0]
            .path()
            .expect("upload is file backed"),
        path
    );
    assert_eq!(
        state.pending_composer_attachments()[0].filename,
        "paste path.txt"
    );
    assert_eq!(state.pending_composer_attachments()[0].size_bytes, 5);
    remove_temp_upload_file(&path);

    let path = temp_upload_file("denied attachment.txt", b"blocked");
    let mut state = state_with_channel_permissions(PERM_VIEW_CHANNEL | PERM_SEND_MESSAGES);
    assert!(
        state.can_send_in_selected_channel(),
        "fixture should be writable: {:?}",
        state.composer_lock()
    );
    state.start_composer();
    assert!(state.is_composing());

    assert!(handle_paste(
        &mut state,
        path.to_str().expect("temp path is valid unicode")
    ));

    assert!(state.pending_composer_attachments().is_empty());
    assert_eq!(state.composer_input(), "");
    assert_eq!(
        state.toast_message().map(|toast| toast.text),
        Some("Attach Files permission is required in this channel")
    );
    remove_temp_upload_file(&path);
}

#[test]
fn paste_escaped_file_path_adds_pending_attachment() {
    for (name, filename, quote) in [
        (
            "single quoted",
            "quoted path.txt",
            (|path: &str| format!("'{path}'")) as fn(&str) -> String,
        ),
        (
            "backslash escaped",
            "escaped path.txt",
            (|path: &str| path.replace(' ', "\\ ")) as fn(&str) -> String,
        ),
    ] {
        let path = temp_upload_file(filename, b"payload");
        let mut state = state_with_channel_tree();
        state.focus_pane(FocusPane::Channels);
        handle_key(&mut state, key(KeyCode::Down));
        handle_key(&mut state, key(KeyCode::Enter));
        handle_key(&mut state, char_key('i'));
        let pasted = quote(path.to_str().expect("temp path is valid unicode"));

        assert!(handle_paste(&mut state, &pasted), "{name}");

        assert_eq!(state.composer_input(), "", "{name}");
        assert_eq!(state.pending_composer_attachments().len(), 1, "{name}");
        assert_eq!(
            state.pending_composer_attachments()[0]
                .path()
                .expect("upload is file backed"),
            path,
            "{name}"
        );
        assert_eq!(
            state.pending_composer_attachments()[0].filename,
            filename,
            "{name}"
        );
        remove_temp_upload_file(&path);
    }
}

#[test]
fn paste_file_uri_list_can_submit_attachment_only_message() {
    let path = temp_upload_file("uri path.txt", b"upload");
    let uri = format!(
        "x-special/gnome-copied-files\ncopy\nfile://{}",
        path.to_string_lossy().replace(' ', "%20")
    );
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));

    assert!(handle_paste(&mut state, &uri));
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(state.pending_composer_attachments(), &[]);
    assert_send_message_eq!(
        command,
        Some(AppCommand::SendMessage {
            channel_id: Id::new(11),
            nonce: Id::new(1),
            content: String::new(),
            reply_to: None,
            attachments: vec![crate::discord::MessageAttachmentUpload::from_path(
                path.clone(),
                "uri path.txt".to_owned(),
                6,
            )],
        })
    );
    remove_temp_upload_file(&path);
}

#[test]
fn delete_removes_last_pending_attachment() {
    let first = temp_upload_file("first.txt", b"first");
    let second = temp_upload_file("second.txt", b"second");
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('x'));
    let pasted = format!(
        "{}\n{}",
        first.to_str().expect("temp path is valid unicode"),
        second.to_str().expect("temp path is valid unicode")
    );

    assert!(handle_paste(&mut state, &pasted));
    handle_key(&mut state, key(KeyCode::Delete));

    assert_eq!(state.composer_input(), "x");
    assert_eq!(state.pending_composer_attachments().len(), 1);
    assert_eq!(
        state.pending_composer_attachments()[0]
            .path()
            .expect("upload is file backed"),
        first
    );
    remove_temp_upload_file(&first);
    remove_temp_upload_file(&second);
}

#[test]
fn delete_keeps_attachments_while_text_follows_the_cursor() {
    let path = temp_upload_file("kept.txt", b"kept");
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('x'));
    assert!(handle_paste(
        &mut state,
        path.to_str().expect("temp path is valid unicode"),
    ));

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(state.composer_input(), "");
    assert_eq!(state.pending_composer_attachments().len(), 1);

    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(state.pending_composer_attachments().len(), 0);
    remove_temp_upload_file(&path);
}

#[test]
fn ctrl_x_removes_last_attachment_while_text_follows_the_cursor() {
    let path = temp_upload_file("ctrl-x.txt", b"ctrl-x");
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('x'));
    assert!(handle_paste(
        &mut state,
        path.to_str().expect("temp path is valid unicode"),
    ));

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, ctrl_key('x'));

    assert_eq!(state.composer_input(), "x");
    assert_eq!(state.pending_composer_attachments().len(), 0);
    remove_temp_upload_file(&path);
}

fn forum_attachment_count(state: &DashboardState) -> usize {
    state
        .forum_post_composer_view()
        .expect("forum post modal")
        .attachments
        .len()
}

#[test]
fn delete_in_forum_post_overlay_edits_text_before_removing_attachments() {
    let path = temp_upload_file("forum.txt", b"forum");
    let path_text = path.to_str().expect("temp path is valid unicode");
    let mut state = state_with_forum_channel_posts();
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, key(KeyCode::Tab));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('x'));
    assert!(handle_paste(&mut state, path_text));
    assert!(handle_paste(&mut state, path_text));
    assert_eq!(forum_attachment_count(&state), 2);

    handle_key(&mut state, key(KeyCode::Home));
    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(forum_attachment_count(&state), 2);

    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(forum_attachment_count(&state), 1);

    handle_key(&mut state, key(KeyCode::Enter));
    let view = state.forum_post_composer_view().expect("forum post modal");
    assert_eq!(view.editing_field, None);
    assert_eq!(view.body, "");

    handle_key(&mut state, key(KeyCode::Delete));
    assert_eq!(forum_attachment_count(&state), 0);
    remove_temp_upload_file(&path);
}

#[test]
fn paste_file_path_while_editing_inserts_text_instead_of_attachment() {
    let path = temp_upload_file("edit paste.txt", b"no attach");
    let mut state = state_with_own_message();
    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, char_key('e'));

    assert!(handle_paste(
        &mut state,
        path.to_str().expect("temp path is valid unicode")
    ));

    assert!(state.pending_composer_attachments().is_empty());
    assert!(
        state
            .composer_input()
            .contains(path.to_str().expect("temp path is valid unicode"))
    );
    remove_temp_upload_file(&path);
}

#[test]
fn paste_is_ignored_when_not_composing() {
    let mut state = state_with_channel_tree();

    assert!(!handle_paste(&mut state, "hello"));

    assert_eq!(state.composer_input(), "");
}

#[test]
fn enter_submits_multiline_composer() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('h'));
    handle_key(&mut state, shift_enter());
    handle_key(&mut state, char_key('i'));

    let command = handle_key(&mut state, key(KeyCode::Enter));

    // Composer stays open after submit so the user can keep typing
    // back-to-back messages.
    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
    assert_send_message_eq!(
        command,
        Some(AppCommand::SendMessage {
            channel_id: Id::new(11),
            nonce: Id::new(1),
            content: "h\ni".to_owned(),
            reply_to: None,
            attachments: Vec::new(),
        })
    );
}

#[test]
fn enter_confirms_emoji_picker_before_submit() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for ch in ":heart".chars() {
        handle_key(&mut state, char_key(ch));
    }

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(command, None);
    assert_eq!(state.composer_input(), "❤️ ");
    assert!(state.is_composing());
}

#[test]
fn ctrl_f_pins_the_selected_composer_emoji_candidate() {
    for shortcode in ["heart", "hearts"] {
        let mut state = state_with_channel_tree();
        let initial_pin = ReactionEmoji::Unicode("🔥".to_owned());
        state.toggle_pinned_emoji(&initial_pin);
        state.focus_pane(FocusPane::Channels);
        handle_key(&mut state, key(KeyCode::Down));
        handle_key(&mut state, key(KeyCode::Enter));
        handle_key(&mut state, char_key('i'));
        for ch in ":heart".chars() {
            handle_key(&mut state, char_key(ch));
        }
        let candidates = state.composer_emoji_candidates();
        let index = candidates
            .iter()
            .position(|entry| entry.shortcode == shortcode)
            .expect("heart shortcode should be suggested");
        let selected = candidates[index].clone();
        for _ in 0..index {
            handle_key(&mut state, key(KeyCode::Down));
        }

        assert_eq!(handle_key(&mut state, ctrl_key('f')), None);
        assert_eq!(
            state.pinned_emojis(),
            &[initial_pin.clone(), selected.identity.clone()]
        );
        let candidates = state.composer_emoji_candidates();
        let highlighted = &candidates[state.composer_emoji_selected()];
        assert_eq!(highlighted.shortcode, shortcode);
        assert!(highlighted.pinned);
        assert!(state.composer_has_active_picker());

        handle_key(&mut state, ctrl_key('f'));
        assert_eq!(state.pinned_emojis(), &[initial_pin]);
        let candidates = state.composer_emoji_candidates();
        assert_eq!(
            candidates[state.composer_emoji_selected()].shortcode,
            shortcode
        );

        handle_key(&mut state, key(KeyCode::Enter));
        assert_eq!(state.composer_input(), format!("{} ", selected.emoji));
    }
}

#[test]
fn enter_submits_no_match_emoji_query_without_hidden_picker() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for ch in ":qq".chars() {
        handle_key(&mut state, char_key(ch));
    }

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_send_message_eq!(
        command,
        Some(AppCommand::SendMessage {
            channel_id: Id::new(11),
            nonce: Id::new(1),
            content: ":qq".to_owned(),
            reply_to: None,
            attachments: Vec::new(),
        })
    );
}

#[test]
fn enter_submits_complete_slash_command_when_optional_options_are_suggested() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    state.push_event(AppEvent::ApplicationCommandsLoaded {
        guild_id: Some(Id::new(1)),
        commands: vec![
            ApplicationCommandInfo {
                application_id: Id::new(200),
                version: "1".to_owned(),
                application_name: Some("WrongBot".to_owned()),
                description: "first achievements command".to_owned(),
                raw: serde_json::json!({
                    "id": "100",
                    "application_id": "200",
                    "version": "1",
                    "name": "achievements",
                }),
                ..ApplicationCommandInfo::test(Id::new(100), "achievements")
            },
            ApplicationCommandInfo {
                application_id: Id::new(201),
                version: "2".to_owned(),
                application_name: Some("TestBot".to_owned()),
                description: "selected achievements command".to_owned(),
                options: vec![ApplicationCommandOptionInfo {
                    description: "member option".to_owned(),
                    ..ApplicationCommandOptionInfo::test(6, "member")
                }],
                raw: serde_json::json!({
                    "id": "101",
                    "application_id": "201",
                    "version": "2",
                    "name": "achievements",
                }),
                ..ApplicationCommandInfo::test(Id::new(101), "achievements")
            },
        ],
    });
    handle_key(&mut state, char_key('i'));
    for ch in "/ach".chars() {
        handle_key(&mut state, char_key(ch));
    }
    assert_eq!(state.composer_command_query(), Some("/ach"));

    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(state.composer_input(), "/achievements ");
    assert_eq!(state.composer_command_query(), Some(""));

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert!(matches!(
        command,
        Some(AppCommand::RunApplicationCommand { ref invocation })
            if invocation.command_name == "achievements"
                && invocation.content == "/achievements"
                && invocation.command_identity.map(|identity| (identity.id, identity.application_id))
                    == Some((Id::new(101), Id::new(201)))
    ));
}

#[test]
fn emoji_picker_escape_returns_to_composer_text() {
    let mut state = state_with_channel_tree();
    state.focus_pane(FocusPane::Channels);
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, char_key('i'));
    for ch in ":he".chars() {
        handle_key(&mut state, char_key(ch));
    }

    handle_key(&mut state, key(KeyCode::Esc));

    assert_eq!(state.composer_input(), ":he");
    assert!(state.is_composing());
}

#[test]
fn direct_reply_shortcut_opens_composer() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);

    let command = handle_key(&mut state, char_key('R'));

    assert_eq!(command, None);
    assert!(!state.is_message_action_menu_active());
    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");

    handle_key(&mut state, char_key('h'));
    handle_key(&mut state, char_key('i'));
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_send_message_eq!(
        command,
        Some(AppCommand::SendMessage {
            channel_id: Id::new(2),
            nonce: Id::new(1),
            content: "hi".to_owned(),
            reply_to: Some(crate::discord::ReplyReference {
                message_id: Id::new(1),
                mention_author: true,
            }),
            attachments: Vec::new(),
        })
    );
}

#[test]
fn starting_reply_preserves_existing_composer_draft() {
    let mut state = state_with_messages(1);
    state.start_composer();
    for ch in "draft".chars() {
        handle_key(&mut state, char_key(ch));
    }
    state.close_composer();
    state.focus_pane(FocusPane::Messages);

    handle_key(&mut state, char_key('R'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "draft");
    assert!(state.reply_target_message_state().is_some());
}

#[test]
fn starting_reply_preserves_existing_composer_attachments() {
    let attachment = temp_upload_file("reply draft.png", &[1, 2, 3]);
    let mut state = state_with_messages(1);
    state.start_composer();
    assert!(handle_paste(
        &mut state,
        attachment.to_str().expect("temp path is valid unicode"),
    ));
    assert_eq!(state.pending_composer_attachments().len(), 1);
    assert_eq!(state.pending_composer_preview_attachment_count(), 1);
    state.close_composer();
    state.focus_pane(FocusPane::Messages);

    handle_key(&mut state, char_key('R'));

    assert!(state.is_composing());
    assert_eq!(state.pending_composer_attachments().len(), 1);
    assert_eq!(
        state.pending_composer_attachments()[0].filename,
        "reply draft.png"
    );
    assert_eq!(state.pending_composer_preview_attachment_count(), 1);
    remove_temp_upload_file(&attachment);
}

#[test]
fn canceling_reply_composer_preserves_draft_and_clears_reply_target() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, char_key('R'));
    handle_key(&mut state, char_key('x'));
    handle_key(&mut state, key(KeyCode::Esc));

    assert_eq!(state.composer_input(), "x");
    assert!(state.reply_target_message_state().is_none());

    handle_key(&mut state, char_key('i'));
    handle_key(&mut state, char_key('n'));
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_send_message_eq!(
        command,
        Some(AppCommand::SendMessage {
            channel_id: Id::new(2),
            nonce: Id::new(1),
            content: "xn".to_owned(),
            reply_to: None,
            attachments: Vec::new(),
        })
    );
}

#[test]
fn canceling_edit_composer_clears_edit_draft() {
    let mut state = state_with_own_message();
    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, char_key('e'));
    handle_key(&mut state, char_key('!'));

    handle_key(&mut state, key(KeyCode::Esc));

    assert!(!state.is_composing());
    assert_eq!(state.composer_input(), "");

    handle_key(&mut state, char_key('i'));

    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "");
}

#[test]
fn direct_reaction_shortcut_opens_emoji_picker() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);

    let command = handle_key(&mut state, char_key('r'));

    assert_eq!(command, None);
    assert!(!state.is_message_action_menu_active());
    assert!(
        state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("👍".to_owned()))
    );
}

#[test]
fn emoji_picker_selection_returns_reaction_command() {
    for (name, keys, emoji) in [
        (
            "arrow navigation then enter",
            vec![
                key(KeyCode::Down),
                key(KeyCode::Down),
                key(KeyCode::Down),
                key(KeyCode::Enter),
            ],
            "🎉",
        ),
        ("number shortcut", vec![char_key('2')], "❤️"),
    ] {
        let mut state = state_with_messages(1);
        state.focus_pane(FocusPane::Messages);
        open_emoji_picker(&mut state);

        let mut command = None;
        for pressed in keys {
            command = handle_key(&mut state, pressed);
        }

        assert_eq!(
            command,
            Some(AppCommand::AddReaction {
                channel_id: Id::new(2),
                message_id: Id::new(1),
                emoji: ReactionEmoji::Unicode(emoji.to_owned()),
            }),
            "{name}"
        );
        assert!(
            !state.is_active_modal_popup(
                crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker
            ),
            "{name}"
        );
    }
}

#[test]
fn emoji_picker_selection_removes_existing_own_reaction() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    state.push_event(current_user_reaction_add_event(
        CurrentUserReactionAddFixture {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            emoji: ReactionEmoji::Unicode("👍".to_owned()),
        },
    ));
    open_emoji_picker(&mut state);

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(
        command,
        Some(AppCommand::RemoveReaction {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            emoji: ReactionEmoji::Unicode("👍".to_owned()),
        })
    );
    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
}

#[test]
fn ctrl_f_toggles_pinned_emoji_in_reaction_picker_without_closing_it() {
    for initial_pins in [Vec::new(), vec![ReactionEmoji::Unicode("🔥".to_owned())]] {
        let mut state = state_with_messages(1);
        for pin in &initial_pins {
            state.toggle_pinned_emoji(pin);
        }
        state.focus_pane(FocusPane::Messages);
        open_emoji_picker(&mut state);
        handle_key(&mut state, key(KeyCode::Down));
        let selected = state
            .selected_emoji_reaction()
            .expect("selected reaction")
            .emoji;

        assert_eq!(handle_key(&mut state, ctrl_key('f')), None);
        let mut expected_pins = initial_pins.clone();
        expected_pins.push(selected.clone());
        assert_eq!(state.pinned_emojis(), expected_pins);
        assert!(
            state.is_active_modal_popup(
                crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker
            )
        );
        assert_eq!(
            state.selected_emoji_reaction().map(|item| item.emoji),
            Some(selected.clone())
        );

        handle_key(&mut state, ctrl_key('f'));
        assert_eq!(state.pinned_emojis(), initial_pins);
        assert_eq!(
            state.selected_emoji_reaction().map(|item| item.emoji),
            Some(selected.clone())
        );
        assert_eq!(
            handle_key(&mut state, key(KeyCode::Enter)),
            Some(AppCommand::AddReaction {
                channel_id: Id::new(2),
                message_id: Id::new(1),
                emoji: selected
            })
        );
    }
}

#[test]
fn emoji_picker_slash_filter_matches_name_and_implementation_case_insensitively() {
    let mut state = state_with_custom_emoji_message();
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    handle_key(&mut state, char_key('/'));
    handle_key(&mut state, char_key('T'));
    handle_key(&mut state, char_key('s'));

    assert_eq!(state.emoji_reaction_filter(), Some("Ts"));
    assert!(state.is_editing_emoji_reaction_filter());
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Custom {
            id: Id::new(51),
            name: Some("this".to_owned()),
            animated: false,
        })
    );

    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(command, None);
    assert_eq!(state.emoji_reaction_filter(), Some("Ts"));
    assert!(!state.is_editing_emoji_reaction_filter());

    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(
        command,
        Some(AppCommand::AddReaction {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            emoji: ReactionEmoji::Custom {
                id: Id::new(51),
                name: Some("this".to_owned()),
                animated: false,
            },
        })
    );
}

#[test]
fn emoji_picker_filter_treats_vim_keys_as_text() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    handle_key(&mut state, char_key('/'));
    handle_key(&mut state, char_key('j'));
    handle_key(&mut state, char_key('k'));

    assert_eq!(state.emoji_reaction_filter(), Some("jk"));
    assert!(state.is_editing_emoji_reaction_filter());
    assert_ne!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("❤️".to_owned()))
    );
}

#[test]
fn emoji_picker_filter_matches_remaining_unicode_emojis() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    handle_key(&mut state, char_key('/'));
    for value in "rocket".chars() {
        handle_key(&mut state, char_key(value));
    }

    assert_eq!(state.emoji_reaction_filter(), Some("rocket"));
    assert!(state.is_editing_emoji_reaction_filter());
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("🚀".to_owned()))
    );
}

#[test]
fn emoji_picker_selection_returns_custom_reaction_command() {
    let mut state = state_with_custom_emoji_message();
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    for _ in 0..8 {
        handle_key(&mut state, key(KeyCode::Down));
    }
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(
        command,
        Some(AppCommand::AddReaction {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            emoji: ReactionEmoji::Custom {
                id: Id::new(50),
                name: Some("party".to_owned()),
                animated: false,
            },
        })
    );
}

#[test]
fn emoji_picker_vim_and_arrow_keys_move_selection() {
    let mut state = state_with_messages(1);
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    handle_key(&mut state, char_key('j'));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("❤️".to_owned()))
    );

    handle_key(&mut state, char_key('j'));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("😂".to_owned()))
    );

    handle_key(&mut state, char_key('k'));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("❤️".to_owned()))
    );

    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("👍".to_owned()))
    );

    handle_key(&mut state, ctrl_key('n'));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("❤️".to_owned()))
    );

    handle_key(&mut state, ctrl_key('p'));
    assert_eq!(
        state.selected_emoji_reaction().map(|item| item.emoji),
        Some(ReactionEmoji::Unicode("👍".to_owned()))
    );
}

#[test]
fn escape_closes_emoji_picker_without_reacting() {
    let mut state = state_with_messages(2);
    state.focus_pane(FocusPane::Messages);
    open_emoji_picker(&mut state);

    handle_key(&mut state, key(KeyCode::Down));
    let command = handle_key(&mut state, key(KeyCode::Esc));

    assert_eq!(command, None);
    assert!(
        !state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::EmojiReactionPicker)
    );
    assert_eq!(state.selected_message(), 1);
}

#[test]
fn multiselect_poll_picker_toggles_and_submits_selected_answers() {
    let mut state = state_with_multiselect_poll();
    state.focus_pane(FocusPane::Messages);
    handle_key(&mut state, key(KeyCode::Enter));
    let poll_row = state
        .selected_message_action_items()
        .iter()
        .position(|action| action.kind == MessageActionKind::OpenPollVotePicker)
        .expect("poll action should exist");
    for _ in 0..poll_row {
        handle_key(&mut state, key(KeyCode::Down));
    }

    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert_eq!(command, None);
    assert!(state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::PollVotePicker));

    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, char_key(' '));
    let command = handle_key(&mut state, key(KeyCode::Enter));

    assert_eq!(
        command,
        Some(AppCommand::VotePoll {
            channel_id: Id::new(2),
            message_id: Id::new(1),
            answer_ids: vec![1, 2],
        })
    );
    assert!(!state.is_active_modal_popup(crate::tui::state::ActiveModalPopupKind::PollVotePicker));
}

fn klipy_composer() -> DashboardState {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let mut state = state_with_channel_permissions(PERM_VIEW_CHANNEL | PERM_SEND_MESSAGES);
    state.apply_klipy_options(crate::config::KlipyOptions {
        api_key: Some("test-key".to_owned()),
        api_key_env: Some("CONCORD_KLIPY_TEST_UNSET_KEY".to_owned()),
    });
    state.start_composer();
    state
}

fn klipy_page() -> crate::klipy::GifPage {
    serde_json::from_value(serde_json::json!({"has_next": true, "data": [
        {"slug":"first", "title":"First", "file":{"hd":{"gif":{"url":"https://static.klipy.com/first.gif?a=1&b=2"}}}},
        {"slug":"second", "title":"Second", "file":{"hd":{"gif":{"url":"https://static.klipy.com/second.gif"}}}}
    ]})).unwrap()
}

#[test]
fn klipy_selection_keeps_draft_until_normal_composer_send() {
    let mut state = klipy_composer();
    state.insert_composer_text_at_cursor("hello");
    handle_key(&mut state, ctrl_key('g'));
    let generation = state.gif_picker().unwrap().generation;
    assert!(state.store_gif_results(generation, Ok(klipy_page())));
    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(0));
    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(1));
    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(handle_key(&mut state, key(KeyCode::Enter)), None);
    assert!(state.gif_picker().is_none());
    assert_eq!(
        state.composer_input(),
        "hello\nhttps://static.klipy.com/first.gif?a=1&b=2"
    );
    assert!(state.take_klipy_shares().is_empty());
    let command = handle_key(&mut state, key(KeyCode::Enter));
    assert!(
        matches!(command, Some(AppCommand::SendMessage { content, .. }) if content == "hello\nhttps://static.klipy.com/first.gif?a=1&b=2")
    );
    assert_eq!(
        state.take_klipy_shares(),
        [("first".to_owned(), String::new())]
    );
    assert!(state.take_klipy_shares().is_empty());
}

#[test]
fn klipy_query_paste_pagination_and_late_results_are_isolated() {
    let mut state = klipy_composer();
    state.insert_composer_text_at_cursor("draft");
    handle_key(&mut state, ctrl_key('g'));
    let old = state.gif_picker().unwrap().generation;
    assert!(handle_paste(&mut state, "cat 🐈 & dog\n"));
    assert_eq!(state.gif_picker().unwrap().query.value(), "");
    handle_key(&mut state, key(KeyCode::Enter));
    assert!(state.is_gif_query_editing());
    assert!(handle_paste(&mut state, "cat 🐈 & dog\n"));
    let generation = state.gif_picker().unwrap().generation;
    assert_eq!(state.gif_picker().unwrap().query.value(), "cat 🐈 & dog");
    assert!(!state.store_gif_results(old, Ok(klipy_page())));
    handle_key(&mut state, key(KeyCode::Enter));
    assert!(!state.is_gif_query_editing());
    assert!(state.gif_picker().is_some());
    state.store_gif_results(generation, Ok(klipy_page()));
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Down));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(1));
    let preview_generation = state.gif_picker().unwrap().preview_generation;
    assert!(handle_mouse(
        &mut state,
        mouse(MouseEventKind::ScrollDown, 60, 10),
        dashboard_area(),
    ));
    assert_eq!(state.gif_picker().unwrap().page, 2);
    assert_eq!(
        state.gif_picker().unwrap().preview_generation,
        preview_generation
    );
    let page_two = state.gif_picker().unwrap().generation;
    assert!(!state.store_gif_results(generation, Ok(klipy_page())));
    state.store_gif_results(page_two, Ok(klipy_page()));
    assert_eq!(state.gif_picker().unwrap().results.len(), 4);
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(2));
    handle_key(&mut state, key(KeyCode::Up));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(1));
    handle_key(&mut state, key(KeyCode::Esc));
    assert!(state.is_composing());
    assert_eq!(state.composer_input(), "draft");
    handle_key(&mut state, ctrl_key('g'));
    assert!(!state.store_gif_results(page_two, Ok(klipy_page())));
}

#[test]
fn klipy_paging_error_keeps_results_and_retries_the_failed_page() {
    let mut state = klipy_composer();
    handle_key(&mut state, ctrl_key('g'));
    let first = state.gif_picker().unwrap().generation;
    state.store_gif_results(first, Ok(klipy_page()));
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Down));
    let failed = state.gif_picker().unwrap().generation;
    assert_eq!(state.gif_picker().unwrap().page, 2);
    state.store_gif_results(failed, Err("KLIPY rate limit reached".to_owned()));
    assert_eq!(state.gif_picker().unwrap().results.len(), 2);

    handle_key(&mut state, key(KeyCode::Down));
    let retry = state.gif_picker().unwrap();
    assert_eq!(retry.page, 2);
    assert!(retry.loading);
    assert_ne!(retry.generation, failed);
    let retry_generation = retry.generation;
    state.store_gif_results(retry_generation, Ok(klipy_page()));
    assert_eq!(state.gif_picker().unwrap().results.len(), 4);
}

#[test]
fn klipy_empty_error_retry_and_cancel_do_not_change_draft() {
    let mut state = klipy_composer();
    state.insert_composer_text_at_cursor("draft");
    handle_key(&mut state, ctrl_key('g'));
    let generation = state.gif_picker().unwrap().generation;
    state.store_gif_results(generation, Err("KLIPY rate limit reached".to_owned()));
    handle_key(&mut state, char_key('r'));
    let retry = state.gif_picker().unwrap().generation;
    assert_ne!(retry, generation);
    assert!(state.gif_picker().unwrap().loading);
    state.store_gif_results(
        retry,
        Ok(crate::klipy::GifPage {
            data: vec![],
            has_next: false,
        }),
    );
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    assert!(state.is_gif_query_editing());
    assert_eq!(state.gif_picker().unwrap().page, 1);
    handle_key(&mut state, key(KeyCode::Esc));
    assert!(!state.is_gif_query_editing());
    assert!(state.gif_picker().is_some());
    handle_key(&mut state, key(KeyCode::Esc));
    assert_eq!(state.composer_input(), "draft");
    assert!(state.take_klipy_shares().is_empty());
}

#[test]
fn klipy_clear_draft_does_not_register_a_share() {
    let mut state = klipy_composer();
    handle_key(&mut state, ctrl_key('g'));
    let generation = state.gif_picker().unwrap().generation;
    state.store_gif_results(generation, Ok(klipy_page()));
    handle_key(&mut state, key(KeyCode::Down));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, ctrl_key('c'));
    state.insert_composer_text_at_cursor("something else");
    assert!(handle_key(&mut state, key(KeyCode::Enter)).is_some());
    assert!(state.take_klipy_shares().is_empty());
}

#[test]
fn klipy_without_key_explains_setup_and_retains_composer() {
    let mut state = klipy_composer();
    state.apply_klipy_options(crate::config::KlipyOptions {
        api_key_env: Some("CONCORD_KLIPY_TEST_UNSET_KEY".to_owned()),
        ..Default::default()
    });
    state.insert_composer_text_at_cursor("draft");
    handle_key(&mut state, ctrl_key('g'));
    assert!(state.gif_picker().is_none());
    assert_eq!(state.composer_input(), "draft");
    assert!(
        state
            .toast_message()
            .unwrap()
            .text
            .contains("[klipy].api_key")
    );
}

#[test]
fn klipy_clipboard_read_cannot_escape_to_another_editor() {
    let mut state = klipy_composer();
    handle_key(&mut state, ctrl_key('g'));
    handle_key(&mut state, key(KeyCode::Enter));
    handle_key(&mut state, ctrl_key('v'));
    let request_id = state.take_paste_clipboard_request().unwrap();
    assert!(state.start_clipboard_paste(request_id));
    handle_key(&mut state, key(KeyCode::Esc));
    assert!(state.gif_picker().is_some());
    assert!(state.finish_clipboard_paste(request_id));
    assert_eq!(state.gif_picker().unwrap().query.value(), "");
    handle_key(&mut state, key(KeyCode::Esc));
    assert!(state.gif_picker().is_none());
    assert_eq!(state.composer_input(), "");
}

#[test]
fn klipy_search_focus_and_result_selection_follow_popup_keys() {
    let keymap = KeymapOptions {
        mappings: [
            ("SelectNext".to_owned(), KeymapBinding::one("n")),
            ("SelectPrevious".to_owned(), KeymapBinding::one("p")),
        ]
        .into_iter()
        .collect(),
        ..Default::default()
    };
    let mut state = state_with_channel_permissions_from_state(
        state_with_keymap(keymap),
        PERM_VIEW_CHANNEL | PERM_SEND_MESSAGES,
    );
    state.apply_klipy_options(crate::config::KlipyOptions {
        api_key: Some("test-key".to_owned()),
        api_key_env: Some("CONCORD_KLIPY_TEST_UNSET_KEY".to_owned()),
    });
    state.start_composer();
    handle_key(&mut state, ctrl_key('g'));
    let generation = state.gif_picker().unwrap().generation;
    state.store_gif_results(generation, Ok(klipy_page()));

    assert!(state.gif_picker().unwrap().query_selected);
    handle_key(&mut state, char_key('j'));
    assert!(state.gif_picker().unwrap().query_selected);
    handle_key(&mut state, char_key('n'));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(0));
    handle_key(&mut state, char_key('n'));
    assert_eq!(state.gif_picker().unwrap().selected_result_index(), Some(1));
    handle_key(&mut state, char_key('p'));
    handle_key(&mut state, char_key('p'));
    assert!(state.gif_picker().unwrap().query_selected);
    assert!(!state.is_gif_query_editing());
    handle_key(&mut state, key(KeyCode::Enter));
    assert!(state.is_gif_query_editing());
    handle_key(&mut state, char_key('n'));
    assert_eq!(state.gif_picker().unwrap().query.value(), "n");
    handle_key(&mut state, key(KeyCode::Esc));
    assert!(state.gif_picker().is_some());
    assert!(!state.is_gif_query_editing());

    handle_key(&mut state, char_key('n'));
    let search = crate::tui::ui::gif_picker_search_area(dashboard_area());
    assert!(handle_mouse(
        &mut state,
        mouse(MouseEventKind::Down(MouseButton::Left), search.x, search.y),
        dashboard_area(),
    ));
    assert!(state.is_gif_query_editing());
}
