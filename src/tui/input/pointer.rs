use std::time::{Duration, Instant};

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::discord::{
    AppCommand,
    ids::{
        Id,
        marker::{ChannelMarker, GuildMarker},
    },
};

use super::{
    super::{
        state::{
            ActiveModalPopupKind, ChannelPaneEntry, ChannelPaneRow, DashboardState, FocusPane,
            FolderKey, FolderSettingsField, GuildPaneEntry, ThreadEditField,
            UserProfileSettingsTab,
        },
        ui::{self, FormButton, InteractionTarget},
    },
    actions::activate_focused_target,
};

const DOUBLE_CLICK_MAX_DELAY: Duration = Duration::from_millis(500);

/// Stateful terminal mouse decoder. The UI map owns geometry and this type
/// owns only gesture history, so neither concern leaks into state actions.
#[derive(Default)]
pub struct MouseInputState {
    last_click: Option<TimedClick>,
}

struct TimedClick {
    sequence: ClickSequence,
    at: Instant,
}

#[derive(Eq, PartialEq)]
enum ClickSequence {
    Open(NavigationTarget),
    DoubleClick(InteractionTarget),
}

#[derive(Eq, PartialEq)]
enum NavigationTarget {
    DirectMessages,
    Guild(Id<GuildMarker>),
    Folder(FolderKey),
    Category(Id<ChannelMarker>),
    Channel(Id<ChannelMarker>),
}

#[derive(Default)]
pub struct MouseEventResult {
    pub handled: bool,
    pub command: Option<AppCommand>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MouseGesture {
    Click {
        target: InteractionTarget,
        activation: ClickActivation,
    },
    ContextMenu(InteractionTarget),
    Scroll {
        target: Option<InteractionTarget>,
        direction: ScrollDirection,
    },
    Consumed,
    Ignore,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ClickActivation {
    Select,
    Open(OpenAction),
    DoubleClick,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum OpenAction {
    Row,
    Folder,
    Category,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ScrollDirection {
    Down,
    Up,
}

impl MouseEventResult {
    fn ignored() -> Self {
        Self::default()
    }

    fn handled(command: Option<AppCommand>) -> Self {
        Self {
            handled: true,
            command,
        }
    }
}

#[cfg(test)]
pub fn handle_mouse(state: &mut DashboardState, mouse: MouseEvent, area: Rect) -> bool {
    let mut input = MouseInputState::default();
    handle_mouse_event(state, mouse, area, &mut input).handled
}

pub fn handle_mouse_event(
    state: &mut DashboardState,
    mouse: MouseEvent,
    area: Rect,
    input: &mut MouseInputState,
) -> MouseEventResult {
    if state.is_key_sequence_active() {
        state.close_key_sequence();
        input.clear_click_sequence();
    }

    let target = ui::InteractionMap::new(area, state).target_at(mouse.column, mouse.row);
    let gif_picker_open = state.gif_picker().is_some();
    let pressed_outside_composer = state.is_composing()
        && !gif_picker_open
        && target != Some(InteractionTarget::Composer)
        && matches!(
            mouse.kind,
            MouseEventKind::Down(MouseButton::Left | MouseButton::Right)
        );
    if state.is_composing()
        && !gif_picker_open
        && target != Some(InteractionTarget::Composer)
        && !pressed_outside_composer
    {
        return MouseEventResult::ignored();
    }
    if pressed_outside_composer {
        input.clear_click_sequence();
        state.close_composer();
    }

    let gesture = input.decode(mouse.kind, target, state);
    dispatch_gesture(
        state,
        area,
        mouse.column,
        mouse.row,
        gesture,
        pressed_outside_composer,
    )
}

impl MouseInputState {
    fn decode(
        &mut self,
        kind: MouseEventKind,
        target: Option<InteractionTarget>,
        state: &DashboardState,
    ) -> MouseGesture {
        match kind {
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(target) = target else {
                    self.clear_click_sequence();
                    return MouseGesture::Ignore;
                };
                let Some(sequence) = click_sequence(state, target) else {
                    self.clear_click_sequence();
                    return MouseGesture::Click {
                        target,
                        activation: ClickActivation::Select,
                    };
                };
                let now = Instant::now();
                let completes_pair = self.last_click.as_ref().is_some_and(|click| {
                    click.sequence == sequence
                        && now.duration_since(click.at) <= DOUBLE_CLICK_MAX_DELAY
                });
                let activation = match (&sequence, completes_pair) {
                    (ClickSequence::Open(_), true) => {
                        self.clear_click_sequence();
                        return MouseGesture::Consumed;
                    }
                    (ClickSequence::Open(target), false) => ClickActivation::Open(match target {
                        NavigationTarget::Folder(_) => OpenAction::Folder,
                        NavigationTarget::Category(_) => OpenAction::Category,
                        _ => OpenAction::Row,
                    }),
                    (ClickSequence::DoubleClick(_), true) => ClickActivation::DoubleClick,
                    (ClickSequence::DoubleClick(_), false) => ClickActivation::Select,
                };
                self.last_click = (!completes_pair).then_some(TimedClick { sequence, at: now });
                MouseGesture::Click { target, activation }
            }
            MouseEventKind::Down(MouseButton::Right) => {
                self.clear_click_sequence();
                target.map_or(MouseGesture::Ignore, MouseGesture::ContextMenu)
            }
            MouseEventKind::ScrollDown => {
                self.clear_click_sequence();
                MouseGesture::Scroll {
                    target,
                    direction: ScrollDirection::Down,
                }
            }
            MouseEventKind::ScrollUp => {
                self.clear_click_sequence();
                MouseGesture::Scroll {
                    target,
                    direction: ScrollDirection::Up,
                }
            }
            MouseEventKind::Up(MouseButton::Left | MouseButton::Right) => MouseGesture::Consumed,
            MouseEventKind::Moved | MouseEventKind::Drag(MouseButton::Left)
                if matches!(
                    self.last_click.as_ref(),
                    Some(TimedClick {
                        sequence: ClickSequence::Open(_),
                        ..
                    })
                ) =>
            {
                MouseGesture::Ignore
            }
            _ => {
                self.clear_click_sequence();
                MouseGesture::Ignore
            }
        }
    }

    fn clear_click_sequence(&mut self) {
        self.last_click = None;
    }
}

fn dispatch_gesture(
    state: &mut DashboardState,
    area: Rect,
    column: u16,
    row: u16,
    gesture: MouseGesture,
    blurred_composer: bool,
) -> MouseEventResult {
    match gesture {
        MouseGesture::Click { target, activation } => handle_click(state, target, activation),
        MouseGesture::ContextMenu(target) => handle_context_menu(state, target),
        MouseGesture::Scroll { target, direction } => {
            handle_scroll(state, area, column, row, target, direction)
        }
        MouseGesture::Consumed => MouseEventResult::handled(None),
        MouseGesture::Ignore if blurred_composer => MouseEventResult::handled(None),
        MouseGesture::Ignore => MouseEventResult::ignored(),
    }
}

fn handle_click(
    state: &mut DashboardState,
    target: InteractionTarget,
    activation: ClickActivation,
) -> MouseEventResult {
    match target {
        InteractionTarget::Composer => {
            state.start_composer();
            MouseEventResult::handled(None)
        }
        InteractionTarget::ModalSurface | InteractionTarget::ModalBackdrop => {
            MouseEventResult::handled(None)
        }
        InteractionTarget::PopupItem { target, row } => {
            if !state.select_active_popup_row(target, row) {
                return MouseEventResult::handled(None);
            }
            let command = (activation == ClickActivation::DoubleClick)
                .then(|| state.activate_active_popup_row(target))
                .flatten();
            MouseEventResult::handled(command)
        }
        InteractionTarget::Pane(pane) => {
            state.focus_pane(pane);
            MouseEventResult::handled(None)
        }
        InteractionTarget::PaneItem { pane, row } => {
            state.focus_pane(pane);
            if !state.select_visible_pane_row(pane, row) {
                return MouseEventResult::handled(None);
            }
            let command = match activation {
                ClickActivation::Select => None,
                ClickActivation::DoubleClick => activate_focused_target(state),
                ClickActivation::Open(action) => {
                    if state.is_pane_filter_editing(pane) {
                        state.commit_pane_filter(pane);
                    }
                    match action {
                        OpenAction::Folder => {
                            state.toggle_selected_folder();
                            None
                        }
                        OpenAction::Category => {
                            state.toggle_selected_channel_category();
                            None
                        }
                        OpenAction::Row => activate_focused_target(state),
                    }
                }
            };
            MouseEventResult::handled(command)
        }
        InteractionTarget::ReactionChip { row, col } => {
            let avatar_offset = ui::avatar_gutter_width(state.show_avatars());
            let command = state.toggle_reaction_chip_at(row, col, avatar_offset);
            MouseEventResult::handled(command)
        }
        InteractionTarget::ImageThumbnail { row, col } => {
            let avatar_offset = ui::avatar_gutter_width(state.show_avatars());
            state.open_image_preview_at_viewport_position(row, col, avatar_offset);
            MouseEventResult::handled(None)
        }
        InteractionTarget::UserProfileControl(control) => {
            let command = match control {
                ui::UserProfileControl::Tab(UserProfileSettingsTab::Global) => {
                    state.switch_user_profile_settings_to_global();
                    None
                }
                ui::UserProfileControl::Tab(UserProfileSettingsTab::Guild) => {
                    state.switch_user_profile_settings_to_guild();
                    None
                }
                ui::UserProfileControl::Field(field) => {
                    let selected = state.select_user_profile_settings_field(field);
                    if selected && state.user_profile_settings_editing_field() != Some(field) {
                        state.start_or_commit_user_profile_edit()
                    } else {
                        None
                    }
                }
            };
            MouseEventResult::handled(command)
        }
        InteractionTarget::ConfirmationButton(button) => {
            MouseEventResult::handled(state.activate_confirmation_button(button))
        }
        InteractionTarget::FormButton(FormButton::ForumPostSubmit) => {
            MouseEventResult::handled(state.save_forum_post_composer())
        }
        InteractionTarget::FormButton(FormButton::ThreadEditSubmit) => {
            MouseEventResult::handled(state.submit_thread_edit())
        }
        InteractionTarget::FormButton(FormButton::Cancel) => {
            match state.active_modal_popup_kind() {
                Some(ActiveModalPopupKind::ForumPostComposer) => {
                    state.close_forum_post_composer();
                }
                Some(ActiveModalPopupKind::ThreadEdit) => {
                    state.close_thread_edit();
                }
                _ => {}
            }
            MouseEventResult::handled(None)
        }
        InteractionTarget::FolderSettingsField(field) => {
            if !state.select_folder_settings_field(field) {
                return MouseEventResult::handled(None);
            }
            let command = match field {
                FolderSettingsField::Name | FolderSettingsField::Color => {
                    state.start_or_commit_folder_settings_edit();
                    None
                }
                FolderSettingsField::Submit => state.commit_folder_settings_command(),
                FolderSettingsField::Cancel => {
                    state.close_folder_settings();
                    None
                }
            };
            MouseEventResult::handled(command)
        }
        InteractionTarget::ForumPostField(field) => {
            let already_editing = state
                .forum_post_composer_view()
                .is_some_and(|view| view.editing_field == Some(field));
            let command = if state.select_forum_post_field(field) && !already_editing {
                state.activate_forum_post_composer()
            } else {
                None
            };
            MouseEventResult::handled(command)
        }
        InteractionTarget::ThreadEditField(field) => {
            let already_editing = state.thread_edit_view().is_some_and(|view| {
                (field == ThreadEditField::Title && view.editing_title)
                    || (field == ThreadEditField::Tags && view.editing_tags)
            });
            let command = if state.select_thread_edit_field(field) && !already_editing {
                state.activate_thread_edit()
            } else {
                None
            };
            MouseEventResult::handled(command)
        }
        InteractionTarget::SearchField(field) => {
            state.select_search_field(field);
            MouseEventResult::handled(None)
        }
        InteractionTarget::GifSearch => {
            state.select_gif_query();
            MouseEventResult::handled(None)
        }
        InteractionTarget::NotificationInboxTab(tab) => {
            state.select_notification_inbox_tab(tab);
            MouseEventResult::handled(None)
        }
    }
}

fn handle_context_menu(state: &mut DashboardState, target: InteractionTarget) -> MouseEventResult {
    match target {
        InteractionTarget::PaneItem { pane, row } => {
            state.focus_pane(pane);
            if state.select_visible_pane_row(pane, row) {
                state.open_focused_pane_actions();
            }
            MouseEventResult::handled(None)
        }
        InteractionTarget::ImageThumbnail { row, .. } => handle_context_menu(
            state,
            InteractionTarget::PaneItem {
                pane: FocusPane::Messages,
                row,
            },
        ),
        InteractionTarget::Pane(pane) => {
            state.focus_pane(pane);
            MouseEventResult::handled(None)
        }
        InteractionTarget::ModalSurface
        | InteractionTarget::ModalBackdrop
        | InteractionTarget::PopupItem { .. }
        | InteractionTarget::ReactionChip { .. }
        | InteractionTarget::UserProfileControl(_)
        | InteractionTarget::ConfirmationButton(_)
        | InteractionTarget::FormButton(_)
        | InteractionTarget::FolderSettingsField(_)
        | InteractionTarget::ForumPostField(_)
        | InteractionTarget::ThreadEditField(_)
        | InteractionTarget::SearchField(_)
        | InteractionTarget::GifSearch
        | InteractionTarget::NotificationInboxTab(_) => MouseEventResult::handled(None),
        InteractionTarget::Composer => MouseEventResult::ignored(),
    }
}

fn handle_scroll(
    state: &mut DashboardState,
    area: Rect,
    column: u16,
    row: u16,
    target: Option<InteractionTarget>,
    direction: ScrollDirection,
) -> MouseEventResult {
    if state.active_modal_popup_kind().is_some() {
        let command = match direction {
            ScrollDirection::Down => state.move_active_popup_down(),
            ScrollDirection::Up => state.move_active_popup_up(),
        };
        return MouseEventResult::handled(command);
    }
    if state.is_folder_settings_open() {
        return MouseEventResult::handled(None);
    }

    let pane = target
        .and_then(interaction_pane)
        .or_else(|| ui::InteractionMap::new(area, state).pane_at(column, row));
    let Some(pane) = pane else {
        return MouseEventResult::ignored();
    };
    state.focus_pane(pane);
    match direction {
        ScrollDirection::Down => {
            state.scroll_focused_pane_viewport_down();
            MouseEventResult::handled(None)
        }
        ScrollDirection::Up => {
            state.scroll_focused_pane_viewport_up();
            let command = (pane == FocusPane::Messages)
                .then(|| state.next_older_history_command_for_half_page_up())
                .flatten();
            MouseEventResult::handled(command)
        }
    }
}

fn click_sequence(state: &DashboardState, target: InteractionTarget) -> Option<ClickSequence> {
    match target {
        InteractionTarget::PaneItem { pane, row } if state.single_click_open() => Some(
            navigation_target(state, pane, row)
                .map_or(ClickSequence::DoubleClick(target), ClickSequence::Open),
        ),
        InteractionTarget::PaneItem { .. } | InteractionTarget::PopupItem { .. } => {
            Some(ClickSequence::DoubleClick(target))
        }
        _ => None,
    }
}

fn navigation_target(
    state: &DashboardState,
    pane: FocusPane,
    row: usize,
) -> Option<NavigationTarget> {
    match pane {
        FocusPane::Guilds => match state
            .guild_pane_filtered_entries()
            .into_iter()
            .nth(state.guild_scroll().saturating_add(row))?
        {
            GuildPaneEntry::DirectMessages => Some(NavigationTarget::DirectMessages),
            GuildPaneEntry::FolderHeader { folder, .. } => {
                DashboardState::folder_key(folder).map(NavigationTarget::Folder)
            }
            GuildPaneEntry::Guild { state, .. } => Some(NavigationTarget::Guild(state.id)),
        },
        FocusPane::Channels => match state
            .channel_pane_rows()
            .into_iter()
            .nth(state.channel_scroll().saturating_add(row))?
        {
            ChannelPaneRow::Entry {
                entry: ChannelPaneEntry::CategoryHeader { state, .. },
                ..
            } => Some(NavigationTarget::Category(state.id)),
            ChannelPaneRow::Entry {
                entry:
                    ChannelPaneEntry::Channel { state, .. } | ChannelPaneEntry::Thread { state, .. },
                ..
            } => Some(NavigationTarget::Channel(state.id)),
            ChannelPaneRow::Entry {
                entry: ChannelPaneEntry::VoiceParticipant { .. },
                ..
            }
            | ChannelPaneRow::Activity { .. } => None,
        },
        FocusPane::Messages | FocusPane::Members => None,
    }
}

fn interaction_pane(target: InteractionTarget) -> Option<FocusPane> {
    match target {
        InteractionTarget::Pane(pane) | InteractionTarget::PaneItem { pane, .. } => Some(pane),
        InteractionTarget::Composer
        | InteractionTarget::ReactionChip { .. }
        | InteractionTarget::ImageThumbnail { .. } => Some(FocusPane::Messages),
        InteractionTarget::PopupItem { .. }
        | InteractionTarget::UserProfileControl(_)
        | InteractionTarget::ConfirmationButton(_)
        | InteractionTarget::FormButton(_)
        | InteractionTarget::FolderSettingsField(_)
        | InteractionTarget::ForumPostField(_)
        | InteractionTarget::ThreadEditField(_)
        | InteractionTarget::SearchField(_)
        | InteractionTarget::GifSearch
        | InteractionTarget::NotificationInboxTab(_)
        | InteractionTarget::ModalSurface
        | InteractionTarget::ModalBackdrop => None,
    }
}
