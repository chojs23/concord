use super::super::composer::expand_emoji_shortcodes;
use super::super::local_upload_preview::{
    local_upload_preview_view, store_local_upload_preview_result, sync_local_upload_previews,
    take_pending_local_upload_preview,
};
use super::super::{
    DashboardState, FocusPane, ForumPostComposerAttachmentView, ForumPostComposerField,
    ForumPostComposerTagView, ForumPostComposerView, LocalUploadPreviewView,
};
use super::SelectablePopupTarget;
use super::{ActiveModalPopupKind, ForumPostComposerState, ModalPopup, PopupFormStatus};
use crate::AppError;
use crate::discord::ids::{
    Id,
    marker::{ChannelMarker, ForumTagMarker},
};
use crate::discord::{
    ActionBlockReason, AppCommand, ForumPostCreate, MAX_UPLOAD_ATTACHMENT_COUNT,
    MessageAttachmentUpload, validate_message_payload,
};
use crate::tui::keybindings::{ScrollAction, SelectionAction};
use crate::tui::text_input::{TextEditAction, TextInputState};

/// Discord allows at most five tags applied to a single forum post.
const MAX_FORUM_POST_TAGS: usize = 5;

impl DashboardState {
    pub fn open_forum_post_composer(&mut self, channel_id: Id<ChannelMarker>) {
        let can_create = self
            .discord
            .cache
            .channel(channel_id)
            .is_some_and(|channel| {
                channel.is_forum()
                    && self.discord.cache.can_send_in_channel(channel)
                    && self
                        .discord
                        .cache
                        .guild_participation_block(channel)
                        .is_none()
                    && self.slow_mode_remaining_seconds(channel.id).is_none()
            });
        if !can_create {
            return;
        }

        self.cancel_clipboard_paste();
        self.cancel_composer();
        self.popups
            .set_modal(ModalPopup::ForumPostComposer(ForumPostComposerState::new(
                channel_id,
            )));
        self.navigation.focus = FocusPane::Messages;
    }

    pub fn close_forum_post_composer(&mut self) {
        if self.is_active_modal_popup(ActiveModalPopupKind::ForumPostComposer) {
            self.popups.clear_modal();
            self.cancel_clipboard_paste();
        }
    }

    pub fn is_forum_post_composer_active(&self) -> bool {
        self.is_active_modal_popup(ActiveModalPopupKind::ForumPostComposer)
    }

    /// Ask the runtime loop to open `$EDITOR` for the post body. Only honored
    /// while the body field is being edited so the title and other fields keep
    /// their inline editing.
    pub fn request_open_forum_post_body_in_editor(&mut self) {
        if self
            .popups
            .forum_post_composer()
            .is_some_and(|popup| popup.editing == Some(ForumPostComposerField::Body))
        {
            self.runtime.open_forum_post_body_in_editor_requested = true;
        }
    }

    pub fn take_open_forum_post_body_in_editor_request(&mut self) -> bool {
        std::mem::take(&mut self.runtime.open_forum_post_body_in_editor_requested)
    }

    /// Current body text to seed the external editor with, or `None` when the
    /// body is not being edited. The body lives in `edit_input` while editing.
    pub fn forum_post_body_for_editor(&self) -> Option<String> {
        self.popups
            .forum_post_composer()
            .filter(|popup| popup.editing == Some(ForumPostComposerField::Body))
            .map(|popup| popup.edit_input.value().to_owned())
    }

    /// Apply the text returned by the external editor back into the body edit
    /// buffer, keeping the user in body editing mode.
    pub fn replace_forum_post_body_from_editor(&mut self, content: String) {
        if let Some(popup) = self.popups.forum_post_composer_mut()
            && popup.editing == Some(ForumPostComposerField::Body)
        {
            popup.edit_input.set_value(content);
            popup.status = None;
        }
    }

    /// Top-of-viewport row for the scrolling composer body. Used by the renderer.
    pub fn forum_post_composer_scroll(&self) -> usize {
        self.popups
            .forum_post_composer()
            .map(|popup| popup.scroll.scroll())
            .unwrap_or(0)
    }

    pub fn scroll_forum_post_composer(&mut self, action: ScrollAction) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            match action {
                ScrollAction::Down => popup.scroll.scroll_down(),
                ScrollAction::Up => popup.scroll.scroll_up(),
            }
        }
    }

    /// Ask the next render to scroll the focused field or text cursor back into
    /// view. Called after any focus/edit change, but not after a manual scroll.
    pub fn request_forum_post_scroll_reveal(&mut self) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            popup.pending_scroll_reveal = true;
        }
    }

    /// Renderer hook: stash the viewport height and laid-out content height so
    /// scroll clamping stays in sync with what is actually drawn.
    pub fn set_forum_post_composer_metrics(&mut self, view_height: usize, total_lines: usize) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            popup.scroll.set_view_height(view_height);
            popup.scroll.set_total_lines(total_lines);
        }
    }

    /// Renderer hook: when a reveal is pending, scroll just enough to show rows
    /// `[start, end)` (the focused field or cursor), then clear the request.
    pub fn reveal_forum_post_composer_rows(&mut self, start: usize, end: usize) {
        if let Some(popup) = self.popups.forum_post_composer_mut()
            && popup.pending_scroll_reveal
        {
            popup.scroll.reveal(start, end);
            popup.pending_scroll_reveal = false;
        }
    }

    /// Synchronize the bounded body viewport with its wrapped rows. Reusing the
    /// shared reveal behavior keeps the offset still while the cursor remains
    /// visible and only scrolls when it crosses a viewport edge.
    pub(in crate::tui) fn sync_forum_post_body_scroll(
        &mut self,
        view_height: usize,
        total_lines: usize,
        cursor_row: usize,
    ) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            popup.body_scroll.set_view_height(view_height);
            popup.body_scroll.set_total_lines(total_lines);
            popup
                .body_scroll
                .reveal(cursor_row, cursor_row.saturating_add(1));
        }
    }

    pub fn forum_post_composer_view(&self) -> Option<ForumPostComposerView> {
        let popup = self.popups.forum_post_composer()?;
        let channel = self.discord.cache.channel(popup.channel_id)?;
        let editing_tags = popup.editing == Some(ForumPostComposerField::Tags);
        // While the picker is open we render the snapshot order captured on
        // entry so toggling a tag does not reshuffle the list under the cursor.
        // Otherwise (collapsed summary) we sort selected tags to the top live.
        let display_ids: Vec<Id<ForumTagMarker>> = if editing_tags && !popup.tag_order.is_empty() {
            popup.tag_order.clone()
        } else {
            channel
                .available_tags
                .iter()
                .map(|tag| tag.id)
                .filter(|id| popup.selected_tag_ids.contains(id))
                .chain(
                    channel
                        .available_tags
                        .iter()
                        .map(|tag| tag.id)
                        .filter(|id| !popup.selected_tag_ids.contains(id)),
                )
                .collect()
        };
        // Once the cap is hit only the already-selected tags stay toggleable.
        // The rest are reported as not selectable so the picker can dim them.
        let cap_reached = popup.selected_tag_ids.len() >= MAX_FORUM_POST_TAGS;
        let can_use_moderated_tags = self.discord.cache.can_manage_threads_in_channel(channel);
        let guild_id = channel.guild_id;
        let tags = display_ids
            .iter()
            .enumerate()
            .filter_map(|(index, id)| {
                let tag = channel.available_tags.iter().find(|tag| tag.id == *id)?;
                let selected = popup.selected_tag_ids.contains(&tag.id);
                let emoji = self.forum_tag_emoji_fields(tag, guild_id);
                Some(ForumPostComposerTagView {
                    name: tag.name.clone(),
                    unicode_emoji: emoji.unicode_emoji,
                    custom_emoji_url: emoji.custom_emoji_url,
                    custom_emoji_label: emoji.custom_emoji_label,
                    selected,
                    active: editing_tags && index == popup.tag_selection.selected(),
                    selectable: (selected || !cap_reached)
                        && (!tag.moderated || can_use_moderated_tags),
                })
            })
            .collect();
        let attachments = popup
            .attachments
            .iter()
            .map(|attachment| ForumPostComposerAttachmentView {
                filename: attachment.filename.clone(),
                size_bytes: attachment.size_bytes,
            })
            .collect();
        let body = forum_post_text_field_value(popup, ForumPostComposerField::Body).to_owned();
        let body_character_count = expand_emoji_shortcodes(&body).trim().chars().count();
        let body_character_limit = self
            .discord
            .cache
            .message_send_limits(popup.channel_id)
            .max_content_chars;
        Some(ForumPostComposerView {
            channel_label: format!("#{}", channel.name),
            active_field: popup.active_field,
            editing_field: popup.editing,
            title: forum_post_text_field_value(popup, ForumPostComposerField::Title).to_owned(),
            title_cursor: forum_post_text_field_cursor(popup, ForumPostComposerField::Title),
            body,
            body_cursor: forum_post_text_field_cursor(popup, ForumPostComposerField::Body),
            body_scroll: popup.body_scroll.scroll(),
            body_character_count,
            body_character_limit,
            attachments,
            tags,
            tag_scroll: popup.tag_selection.scroll(),
            requires_tag: channel.requires_forum_tag(),
            paste_pending: self.runtime.clipboard_paste_pending,
            status: popup.status.as_ref().map(|status| status.message.clone()),
            status_field: popup.status.as_ref().and_then(|status| status.field),
        })
    }

    pub fn cycle_forum_post_field_next(&mut self) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            if popup.editing.is_some() {
                return;
            }
            popup.active_field = match popup.active_field {
                ForumPostComposerField::Title => ForumPostComposerField::Body,
                ForumPostComposerField::Body => ForumPostComposerField::Attachments,
                ForumPostComposerField::Attachments => ForumPostComposerField::Tags,
                ForumPostComposerField::Tags => ForumPostComposerField::Submit,
                ForumPostComposerField::Submit => ForumPostComposerField::Cancel,
                // Selection stops at the last field instead of wrapping around.
                ForumPostComposerField::Cancel => ForumPostComposerField::Cancel,
            };
        }
    }

    pub fn cycle_forum_post_field_previous(&mut self) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            if popup.editing.is_some() {
                return;
            }
            popup.active_field = match popup.active_field {
                // Selection stops at the first field instead of wrapping around.
                ForumPostComposerField::Title => ForumPostComposerField::Title,
                ForumPostComposerField::Body => ForumPostComposerField::Title,
                ForumPostComposerField::Attachments => ForumPostComposerField::Body,
                ForumPostComposerField::Tags => ForumPostComposerField::Attachments,
                ForumPostComposerField::Submit => ForumPostComposerField::Tags,
                ForumPostComposerField::Cancel => ForumPostComposerField::Submit,
            };
        }
    }

    pub(in crate::tui) fn select_forum_post_field(
        &mut self,
        field: ForumPostComposerField,
    ) -> bool {
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return false;
        };
        if popup.editing.is_some_and(|editing| editing != field) {
            return false;
        }
        popup.active_field = field;
        popup.pending_scroll_reveal = true;
        true
    }

    pub fn push_forum_post_char(&mut self, value: char) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            match popup.editing {
                Some(ForumPostComposerField::Title) if value != '\n' => {
                    popup.edit_input.insert_char(value);
                    popup.status = None;
                }
                Some(ForumPostComposerField::Body) => {
                    popup.edit_input.insert_char(value);
                    popup.status = None;
                }
                Some(ForumPostComposerField::Title)
                | Some(ForumPostComposerField::Attachments)
                | Some(ForumPostComposerField::Tags)
                | Some(ForumPostComposerField::Submit)
                | Some(ForumPostComposerField::Cancel)
                | None => {}
            }
        }
    }

    pub fn insert_forum_post_text(&mut self, value: &str) -> bool {
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return false;
        };
        let pasted: String = value.chars().filter(|value| *value != '\r').collect();
        if pasted.is_empty() {
            return false;
        }
        match popup.editing {
            Some(ForumPostComposerField::Title) => {
                let single_line = pasted.lines().next().unwrap_or_default();
                if single_line.is_empty() {
                    return false;
                }
                popup.edit_input.insert_str(single_line);
            }
            Some(ForumPostComposerField::Body) => popup.edit_input.insert_str(&pasted),
            Some(ForumPostComposerField::Attachments)
            | Some(ForumPostComposerField::Tags)
            | Some(ForumPostComposerField::Submit)
            | Some(ForumPostComposerField::Cancel)
            | None => {
                return false;
            }
        }
        popup.status = None;
        true
    }

    pub fn edit_forum_post_active_text_input(&mut self, action: TextEditAction) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            let changed = match popup.editing {
                Some(ForumPostComposerField::Title | ForumPostComposerField::Body) => {
                    popup.edit_input.apply_edit_action(action)
                }
                Some(
                    ForumPostComposerField::Attachments
                    | ForumPostComposerField::Tags
                    | ForumPostComposerField::Submit
                    | ForumPostComposerField::Cancel,
                )
                | None => false,
            };
            if changed {
                popup.status = None;
            } else if action == TextEditAction::DeleteNextChar {
                // Delete removes an attachment when there is no text to delete.
                self.pop_pending_forum_post_attachment();
            }
        }
    }

    pub fn move_forum_post_selection_down(&mut self) {
        let Some((editing, tag_count)) = self
            .popups
            .forum_post_composer()
            .map(|popup| (popup.editing, popup.tag_order.len()))
        else {
            return;
        };
        match editing {
            Some(ForumPostComposerField::Tags) if tag_count > 0 => {
                self.move_selectable_popup(
                    SelectablePopupTarget::ForumPostTags,
                    SelectionAction::Next,
                );
            }
            Some(_) => {}
            None => self.cycle_forum_post_field_next(),
        }
    }

    pub fn move_forum_post_selection_up(&mut self) {
        match self
            .popups
            .forum_post_composer()
            .and_then(|popup| popup.editing)
        {
            Some(ForumPostComposerField::Tags) => {
                self.move_selectable_popup(
                    SelectablePopupTarget::ForumPostTags,
                    SelectionAction::Previous,
                );
            }
            Some(_) => {}
            None => self.cycle_forum_post_field_previous(),
        }
    }

    pub fn toggle_selected_forum_post_tag(&mut self) {
        let Some((channel_id, tag_id)) = self.popups.forum_post_composer().and_then(|popup| {
            popup
                .tag_order
                .get(popup.tag_selection.selected_for_len(popup.tag_order.len()))
                .copied()
                .map(|tag_id| (popup.channel_id, tag_id))
        }) else {
            return;
        };
        let moderated_tag_denied = self
            .discord
            .cache
            .channel(channel_id)
            .is_some_and(|channel| {
                channel
                    .available_tags
                    .iter()
                    .any(|tag| tag.id == tag_id && tag.moderated)
                    && !self.discord.cache.can_manage_threads_in_channel(channel)
            });
        if moderated_tag_denied {
            if let Some(popup) = self.popups.forum_post_composer_mut() {
                popup.status = Some(PopupFormStatus::for_field(
                    ForumPostComposerField::Tags,
                    "Manage Threads permission is required for moderated tags",
                ));
            }
            return;
        }
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            if let Some(position) = popup.selected_tag_ids.iter().position(|id| *id == tag_id) {
                popup.selected_tag_ids.remove(position);
                popup.status = None;
            } else if popup.selected_tag_ids.len() < MAX_FORUM_POST_TAGS {
                // Discord caps applied tags at five, so extra selections are ignored.
                popup.selected_tag_ids.push(tag_id);
                popup.status = None;
            }
        }
    }

    pub fn forum_post_composer_accepts_attachments(&self) -> bool {
        let Some(popup) = self.popups.forum_post_composer() else {
            return false;
        };
        self.discord
            .cache
            .channel(popup.channel_id)
            .is_some_and(|channel| {
                channel.is_forum() && self.discord.cache.can_attach_in_channel(channel)
            })
    }

    pub fn forum_post_composer_is_editing_body(&self) -> bool {
        self.popups
            .forum_post_composer()
            .is_some_and(|popup| popup.editing == Some(ForumPostComposerField::Body))
    }

    pub fn add_pending_forum_post_attachments(
        &mut self,
        attachments: Vec<MessageAttachmentUpload>,
    ) {
        if attachments.is_empty() {
            return;
        }
        if !self.forum_post_composer_accepts_attachments() {
            self.show_error_toast(
                "Attach Files permission is required in this channel",
                std::time::Instant::now(),
            );
            return;
        }
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            let available = MAX_UPLOAD_ATTACHMENT_COUNT.saturating_sub(popup.attachments.len());
            popup
                .attachments
                .extend(attachments.into_iter().take(available));
            popup.status = None;
        }
        self.refresh_forum_post_attachment_previews();
    }

    pub fn pop_pending_forum_post_attachment(&mut self) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            if popup.attachments.pop().is_none() {
                return;
            }
            popup.status = None;
        }
        self.refresh_forum_post_attachment_previews();
    }

    pub fn clear_forum_post_active_field(&mut self) {
        if let Some(popup) = self.popups.forum_post_composer_mut() {
            if popup.editing.is_some() {
                popup.edit_input.clear();
                popup.status = None;
                return;
            }
            match popup.active_field {
                ForumPostComposerField::Title => popup.title.clear(),
                ForumPostComposerField::Body => popup.body.clear(),
                ForumPostComposerField::Tags => popup.selected_tag_ids.clear(),
                ForumPostComposerField::Attachments => {
                    popup.attachments.clear();
                    popup.attachment_previews.clear();
                }
                ForumPostComposerField::Submit | ForumPostComposerField::Cancel => {}
            }
            popup.status = None;
        }
    }

    pub fn activate_forum_post_composer(&mut self) -> Option<AppCommand> {
        let (active_field, editing) = self
            .popups
            .forum_post_composer()
            .map(|popup| (popup.active_field, popup.editing))?;
        if editing == Some(ForumPostComposerField::Tags)
            && active_field == ForumPostComposerField::Tags
        {
            self.toggle_selected_forum_post_tag();
            return None;
        }
        if matches!(
            editing,
            Some(ForumPostComposerField::Title | ForumPostComposerField::Body)
        ) && editing == Some(active_field)
        {
            self.commit_forum_post_edit();
            return None;
        }
        match active_field {
            ForumPostComposerField::Title | ForumPostComposerField::Body => {
                self.start_forum_post_edit(active_field);
            }
            ForumPostComposerField::Tags => self.start_forum_post_tag_selection(),
            ForumPostComposerField::Submit => return self.save_forum_post_composer(),
            ForumPostComposerField::Cancel => self.close_forum_post_composer(),
            // The attachments cell only displays previews; uploads come from
            // pasting into the body, like the main composer.
            ForumPostComposerField::Attachments => {}
        }
        None
    }

    pub fn close_or_cancel_forum_post_composer(&mut self) {
        match self
            .popups
            .forum_post_composer()
            .and_then(|popup| popup.editing)
        {
            Some(ForumPostComposerField::Title | ForumPostComposerField::Body) => {
                self.commit_forum_post_edit();
                return;
            }
            Some(
                ForumPostComposerField::Attachments
                | ForumPostComposerField::Tags
                | ForumPostComposerField::Submit
                | ForumPostComposerField::Cancel,
            ) => {
                if let Some(popup) = self.popups.forum_post_composer_mut() {
                    popup.editing = None;
                    popup.edit_input.clear();
                    popup.status = None;
                }
                return;
            }
            None => {}
        }
        self.close_forum_post_composer();
    }

    pub fn is_forum_post_composer_editing(&self) -> bool {
        self.popups
            .forum_post_composer()
            .is_some_and(|popup| popup.editing.is_some())
    }

    pub fn forum_post_attachment_previews(&self) -> Vec<LocalUploadPreviewView<'_>> {
        self.popups
            .forum_post_composer()
            .map(|popup| {
                popup
                    .attachment_previews
                    .iter()
                    .map(local_upload_preview_view)
                    .collect()
            })
            .unwrap_or_default()
    }

    pub(in crate::tui) fn take_pending_forum_post_attachment_preview(
        &mut self,
    ) -> Option<(usize, u64, String, MessageAttachmentUpload)> {
        if !self.show_images() {
            return None;
        }
        let popup = self.popups.forum_post_composer_mut()?;
        take_pending_local_upload_preview(&mut popup.attachment_previews, &popup.attachments)
    }

    pub(in crate::tui) fn store_forum_post_attachment_preview_result(
        &mut self,
        attachment_index: usize,
        generation: u64,
        filename: String,
        result: std::result::Result<ratatui_image::protocol::Protocol, String>,
    ) {
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return;
        };
        store_local_upload_preview_result(
            &mut popup.attachment_previews,
            attachment_index,
            generation,
            filename,
            result,
        );
    }

    pub fn is_forum_post_tag_picker_active(&self) -> bool {
        self.popups
            .forum_post_composer()
            .is_some_and(|popup| popup.editing == Some(ForumPostComposerField::Tags))
    }

    pub fn save_forum_post_composer(&mut self) -> Option<AppCommand> {
        if let Some(popup) = self.popups.forum_post_composer_mut()
            && let Some(editing) = popup.editing
        {
            let message = if editing == ForumPostComposerField::Tags {
                "Press Esc to finish selecting tags first"
            } else {
                "Press Enter to finish editing first"
            };
            popup.status = Some(PopupFormStatus::general(message));
            return None;
        }
        self.submit_forum_post_composer()
    }

    fn start_forum_post_edit(&mut self, field: ForumPostComposerField) {
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return;
        };
        let value = match field {
            ForumPostComposerField::Title => popup.title.value().to_owned(),
            ForumPostComposerField::Body => popup.body.value().to_owned(),
            ForumPostComposerField::Attachments
            | ForumPostComposerField::Tags
            | ForumPostComposerField::Submit
            | ForumPostComposerField::Cancel => return,
        };
        popup.editing = Some(field);
        popup.edit_input.set_value(value);
        popup.status = None;
    }

    fn start_forum_post_tag_selection(&mut self) {
        let Some(channel_id) = self
            .popups
            .forum_post_composer()
            .map(|popup| popup.channel_id)
        else {
            return;
        };
        // Snapshot the display order once on entry: selected tags first (in the
        // channel's tag order), then the rest. Keeping this fixed while the
        // picker is open stops the cursor from jumping as tags are toggled.
        let selected_ids = self
            .popups
            .forum_post_composer()
            .map(|popup| popup.selected_tag_ids.clone())
            .unwrap_or_default();
        let ordered: Vec<Id<ForumTagMarker>> = self
            .discord
            .cache
            .channel(channel_id)
            .map(|channel| {
                channel
                    .available_tags
                    .iter()
                    .map(|tag| tag.id)
                    .filter(|id| selected_ids.contains(id))
                    .chain(
                        channel
                            .available_tags
                            .iter()
                            .map(|tag| tag.id)
                            .filter(|id| !selected_ids.contains(id)),
                    )
                    .collect()
            })
            .unwrap_or_default();
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return;
        };
        if ordered.is_empty() {
            popup.status = Some(PopupFormStatus::for_field(
                ForumPostComposerField::Tags,
                "no tags available",
            ));
            return;
        }
        popup.tag_order = ordered;
        popup.tag_selection = Default::default();
        popup.editing = Some(ForumPostComposerField::Tags);
        popup.edit_input.clear();
        popup.status = None;
    }

    fn refresh_forum_post_attachment_previews(&mut self) {
        let show_images = self.show_images();
        let mut generation = self.popups.forum_attachment_preview_generation;
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return;
        };
        sync_local_upload_previews(
            &popup.attachments,
            &mut popup.attachment_previews,
            &mut generation,
            show_images,
        );
        self.popups.forum_attachment_preview_generation = generation;
    }

    fn commit_forum_post_edit(&mut self) {
        let Some(popup) = self.popups.forum_post_composer_mut() else {
            return;
        };
        let Some(field) = popup.editing else {
            return;
        };
        let value = popup.edit_input.value().to_owned();
        match field {
            ForumPostComposerField::Title => popup.title.set_value(value),
            ForumPostComposerField::Body => popup.body.set_value(value),
            ForumPostComposerField::Attachments
            | ForumPostComposerField::Tags
            | ForumPostComposerField::Submit
            | ForumPostComposerField::Cancel => {}
        }
        popup.editing = None;
        popup.edit_input.clear();
        popup.status = None;
    }

    pub fn submit_forum_post_composer(&mut self) -> Option<AppCommand> {
        let result = self.build_forum_post_create();
        match result {
            Ok(post) => {
                self.close_forum_post_composer();
                Some(AppCommand::CreateForumPost { post })
            }
            Err(error) => {
                if let Some(popup) = self.popups.forum_post_composer_mut() {
                    let field = error.field;
                    popup.status = Some(error);
                    popup.active_field = field.unwrap_or(ForumPostComposerField::Submit);
                    popup.pending_scroll_reveal = true;
                }
                None
            }
        }
    }

    fn build_forum_post_create(
        &mut self,
    ) -> Result<ForumPostCreate, PopupFormStatus<ForumPostComposerField>> {
        let Some(popup) = self.popups.forum_post_composer() else {
            return Err(PopupFormStatus::general("forum post composer is not open"));
        };
        let channel_id = popup.channel_id;
        let title = popup.title.value().trim().to_owned();
        // Forum bodies have no mentions or commands, so only `:shortcode:` emoji
        // are expanded on submit.
        let content = expand_emoji_shortcodes(popup.body.value())
            .trim()
            .to_owned();
        let applied_tags = popup.selected_tag_ids.clone();

        if title.is_empty() {
            return Err(PopupFormStatus::for_field(
                ForumPostComposerField::Title,
                "title is required",
            ));
        }
        if title.chars().count() > 100 {
            return Err(PopupFormStatus::for_field(
                ForumPostComposerField::Title,
                "title must be 100 characters or fewer",
            ));
        }
        if content.is_empty() {
            return Err(PopupFormStatus::for_field(
                ForumPostComposerField::Body,
                "body is required",
            ));
        }
        let Some(channel) = self.discord.cache.channel(channel_id) else {
            return Err(PopupFormStatus::general(
                "forum channel is no longer available",
            ));
        };
        if !channel.is_forum() {
            return Err(PopupFormStatus::general(
                "cannot create posts in this channel",
            ));
        }
        if let Some(reason) = self
            .discord
            .cache
            .forum_post_decision(channel, !popup.attachments.is_empty())
            .block_reason()
        {
            return Err(PopupFormStatus::general(forum_post_block_message(reason)));
        }
        if let Some(remaining_seconds) = self.slow_mode_remaining_seconds(channel.id) {
            return Err(PopupFormStatus::general(format!(
                "Slow mode is active. Try again in {remaining_seconds}s"
            )));
        }
        if channel.requires_forum_tag() && applied_tags.is_empty() {
            return Err(PopupFormStatus::for_field(
                ForumPostComposerField::Tags,
                "at least one tag is required",
            ));
        }
        if applied_tags.iter().any(|tag_id| {
            channel
                .available_tags
                .iter()
                .any(|tag| tag.id == *tag_id && tag.moderated)
        }) && !self.discord.cache.can_manage_threads_in_channel(channel)
        {
            return Err(PopupFormStatus::for_field(
                ForumPostComposerField::Tags,
                "Manage Threads permission is required for moderated tags",
            ));
        }
        let limits = self.discord.cache.message_send_limits(channel_id);
        validate_message_payload(&content, &popup.attachments, limits)
            .map_err(forum_post_payload_error)?;

        let attachments = self
            .popups
            .forum_post_composer_mut()
            .map(|popup| std::mem::take(&mut popup.attachments))
            .unwrap_or_default();
        Ok(ForumPostCreate {
            channel_id,
            title,
            content,
            applied_tags,
            attachments,
        })
    }
}

fn forum_post_block_message(reason: ActionBlockReason) -> String {
    match reason {
        ActionBlockReason::PermissionDenied(permission) => {
            format!("{permission} permission is required in this channel")
        }
        ActionBlockReason::PermissionDataUnavailable(_) => {
            "Channel permissions are still loading. The post was kept.".to_owned()
        }
        ActionBlockReason::ParticipationRestricted(restriction) => restriction.to_string(),
        ActionBlockReason::MemberNotInVoice => ActionBlockReason::MemberNotInVoice.to_string(),
        ActionBlockReason::ParticipationDataUnavailable(_) => {
            "Server verification status is still loading. The post was kept.".to_owned()
        }
        ActionBlockReason::ChannelDataUnavailable => {
            "The forum channel is no longer available. The post was kept.".to_owned()
        }
        ActionBlockReason::ThreadStateUnavailable | ActionBlockReason::ThreadArchived => {
            "This forum is not ready for a new post. The post was kept.".to_owned()
        }
    }
}

fn forum_post_payload_error(error: AppError) -> PopupFormStatus<ForumPostComposerField> {
    match error {
        AppError::MessageTooLong { len, limit } => {
            let excess = len.saturating_sub(limit);
            PopupFormStatus::for_field(
                ForumPostComposerField::Body,
                format!(
                    "Remove {excess} character{} before creating this post.",
                    if excess == 1 { "" } else { "s" }
                ),
            )
        }
        AppError::AttachmentTooLarge {
            filename,
            size,
            limit,
        } => PopupFormStatus::for_field(
            ForumPostComposerField::Attachments,
            format!("{filename} is too large ({size} bytes). Upload limit: {limit} bytes."),
        ),
        AppError::TooManyAttachments { count } => PopupFormStatus::for_field(
            ForumPostComposerField::Attachments,
            format!("Post has too many attachments ({count})."),
        ),
        error => PopupFormStatus::general(error.to_string()),
    }
}

fn forum_post_text_field_value(
    popup: &ForumPostComposerState,
    field: ForumPostComposerField,
) -> &str {
    forum_post_text_field(popup, field).map_or("", TextInputState::value)
}

fn forum_post_text_field_cursor(
    popup: &ForumPostComposerState,
    field: ForumPostComposerField,
) -> usize {
    forum_post_text_field(popup, field).map_or(0, TextInputState::cursor_byte_index)
}

fn forum_post_text_field(
    popup: &ForumPostComposerState,
    field: ForumPostComposerField,
) -> Option<&TextInputState> {
    if popup.editing == Some(field) {
        return Some(&popup.edit_input);
    }
    match field {
        ForumPostComposerField::Title => Some(&popup.title),
        ForumPostComposerField::Body => Some(&popup.body),
        ForumPostComposerField::Attachments
        | ForumPostComposerField::Tags
        | ForumPostComposerField::Submit
        | ForumPostComposerField::Cancel => None,
    }
}
