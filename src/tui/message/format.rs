//! Message content assembly. Turns a [`MessageState`] into styled
//! [`MessageContentLine`]s, delegating markdown, wrapping, and the
//! per-feature renderers to the submodules below.

mod attachments;
mod components;
mod embed;
mod markdown;
mod polls;
mod reactions;
mod system;
mod wrap;

pub(in crate::tui) use attachments::format_attachment_summary;
use attachments::format_attachment_summary_lines;
use components::{ComponentFormatContext, format_component_lines};
pub(in crate::tui) use embed::embed_color;
use embed::{EmbedFormatContext, format_embed_lines};
use markdown::wrap_markdown_message_lines_with_loaded_custom_emoji_urls;
use polls::format_poll_lines;
#[cfg(test)]
pub(in crate::tui) use polls::poll_box_border;
#[cfg(test)]
pub(crate) use polls::poll_card_inner_width;
pub(crate) use reactions::{
    ReactionLayout, lay_out_reaction_chips_with_custom_emoji_images, reaction_line_spans,
};
pub(in crate::tui) use reactions::{format_message_reaction_lines, reaction_emoji_at};
#[cfg(test)]
pub(crate) use reactions::{lay_out_reaction_chips, reaction_line_test_spans};
pub(in crate::tui) use system::format_message_relative_age;
use system::{
    format_chat_input_command_line, format_forwarded_snapshot, format_message_kind_line,
    format_system_message_lines,
};
pub(in crate::tui) use wrap::{WrappedTextLine, wrap_text_lines, wrap_text_with_metadata};
use wrap::{highlights_for_range, styled_ranges_for_range};

use crate::discord::ids::{Id, marker::GuildMarker};
use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::discord::{
    MESSAGE_FLAG_IS_COMPONENTS_V2, MessageState, ReplyInfo, StickerInfo, unicode_emoji_image_url,
};
use crate::tui::{
    message::time::render_discord_timestamps,
    state::{
        DashboardState, MessageTranslationDisplay, apply_discord_foreground,
        discord_role_mention_background,
    },
    text::{
        EmojiImageSize, InlineEmojiSlot, RenderedText, TextHighlight, TextHighlightKind,
        TextReplacement, detected_url_ranges, truncate_display_width, truncate_text,
    },
    theme,
};

const EDITED_MARKER: &str = " (edited)";
const TRANSLATION_ANCHOR: &str = "╰─ ";
const TRANSLATION_CONTINUATION: &str = "   ";

pub(in crate::tui) fn wrap_plain_text_at_words(value: &str, width: usize) -> Vec<String> {
    wrap_text_with_metadata(value, &[], &[], width)
        .into_iter()
        .map(|line| line.text.trim().to_owned())
        .collect()
}

#[derive(Clone)]
pub(in crate::tui) struct MessageContentLine {
    pub(in crate::tui) text: String,
    pub(in crate::tui) style: Style,
    text_highlights: Vec<TextHighlight>,
    styled_prefixes: Vec<StyledPrefix>,
    pub(in crate::tui) image_slots: Vec<MessageContentImageSlot>,
    pub(in crate::tui) preview_slots: Vec<MessageContentPreviewSlot>,
}

#[derive(Clone, Copy)]
struct StyledPrefix {
    start: usize,
    len: usize,
    style: Style,
    patch_base: bool,
}

/// Per-line projection of [`InlineEmojiSlot`]: `col` is where the image
/// lands and `byte_start..byte_start+byte_len` is the visible placeholder the
/// renderer blanks once the image arrives.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(in crate::tui) struct MessageContentImageSlot {
    pub(in crate::tui) col: u16,
    pub(in crate::tui) byte_start: usize,
    pub(in crate::tui) byte_len: usize,
    pub(in crate::tui) image_size: EmojiImageSize,
    pub(in crate::tui) url: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::tui) struct MessageContentPreviewSlot {
    pub(in crate::tui) section_thumbnail_index: usize,
    pub(in crate::tui) col: u16,
    pub(in crate::tui) width: u16,
    pub(in crate::tui) height: u16,
}

impl MessageContentLine {
    pub(in crate::tui) fn plain(text: String) -> Self {
        Self::styled_text(text, Style::default(), Vec::new())
    }

    fn styled_text(text: String, style: Style, text_highlights: Vec<TextHighlight>) -> Self {
        Self {
            text,
            style,
            text_highlights,
            styled_prefixes: Vec::new(),
            image_slots: Vec::new(),
            preview_slots: Vec::new(),
        }
    }

    fn dim(text: String) -> Self {
        Self::styled_text(
            text,
            theme::current().style(theme::HighlightGroup::MessageSecondary),
            Vec::new(),
        )
    }

    fn attachment(text: String) -> Self {
        Self::styled_text(
            text,
            theme::current().style(theme::HighlightGroup::MessageAttachment),
            Vec::new(),
        )
    }

    /// Wrap a pre-styled [`Line`] as a [`MessageContentLine`], concatenating the
    /// span text and preserving each span's style as a byte-range prefix so
    /// [`Self::spans`] reproduces the original styling.
    pub(in crate::tui) fn from_line(line: Line<'static>) -> Self {
        let mut content = Self::plain(String::new());
        for span in line.spans {
            let style = span.style;
            content.append_styled_suffix(&span.content, style);
        }
        content
    }

    fn with_image_slots(mut self, slots: Vec<MessageContentImageSlot>) -> Self {
        self.image_slots = slots;
        self
    }

    fn styled_range(&mut self, start: usize, len: usize, style: Style) {
        let end = start.saturating_add(len).min(self.text.len());
        if start < end {
            self.styled_prefixes.push(StyledPrefix {
                start,
                len: end.saturating_sub(start),
                style,
                patch_base: false,
            });
        }
    }

    fn append_styled_suffix(&mut self, suffix: &str, style: Style) {
        let start = self.text.len();
        self.text.push_str(suffix);
        self.styled_range(start, suffix.len(), style);
    }

    pub(in crate::tui) fn spans(&self) -> Vec<Span<'static>> {
        let mut boundaries = vec![0, self.text.len()];
        for highlight in &self.text_highlights {
            push_range_boundaries(
                &mut boundaries,
                highlight.start,
                highlight.end,
                self.text.len(),
            );
        }
        for prefix in &self.styled_prefixes {
            push_range_boundaries(
                &mut boundaries,
                prefix.start,
                prefix.start.saturating_add(prefix.len),
                self.text.len(),
            );
        }

        boundaries.sort_unstable();
        boundaries.dedup();

        boundaries
            .windows(2)
            .filter_map(|window| {
                let start = window[0];
                let end = window[1];
                (start < end).then(|| {
                    Span::styled(
                        self.text[start..end].to_owned(),
                        self.style_for_range(start, end),
                    )
                })
            })
            .collect()
    }

    fn style_for_range(&self, start: usize, end: usize) -> Style {
        let mut style = self.style;
        for prefix in self
            .styled_prefixes
            .iter()
            .filter(|prefix| prefix.contains(start, end))
        {
            if prefix.patch_base {
                style = style.patch(prefix.style);
            } else {
                style = prefix.style;
            }
        }

        if let Some(highlight) = self
            .text_highlights
            .iter()
            .find(|highlight| highlight.start <= start && end <= highlight.end)
        {
            style = style.patch(text_highlight_style(highlight.kind));
        }

        style
    }
}

impl StyledPrefix {
    fn contains(&self, start: usize, end: usize) -> bool {
        self.start <= start && end <= self.start.saturating_add(self.len)
    }
}

fn push_range_boundaries(boundaries: &mut Vec<usize>, start: usize, end: usize, text_len: usize) {
    let start = start.min(text_len);
    let end = end.min(text_len);
    if start < end {
        boundaries.push(start);
        boundaries.push(end);
    }
}

#[cfg(test)]
pub(in crate::tui) fn format_message_content(message: &MessageState, width: usize) -> String {
    format_message_content_lines(message, &DashboardState::new(), width)
        .into_iter()
        .map(|line| line.text)
        .collect::<Vec<_>>()
        .join(" ")
}

pub(in crate::tui) fn format_message_content_lines(
    message: &MessageState,
    state: &DashboardState,
    width: usize,
) -> Vec<MessageContentLine> {
    let (mut lines, reaction_lines) = format_message_content_sections(message, state, width);
    lines.extend(reaction_lines);
    lines
}

pub(in crate::tui) fn format_message_text_lines_with_loaded_custom_emoji_urls(
    message: &MessageState,
    state: &DashboardState,
    text: &str,
    width: usize,
    loaded_custom_emoji_urls: &[String],
) -> Vec<MessageContentLine> {
    format_message_text_section_with_loaded_custom_emoji_urls(
        message,
        state,
        text,
        width,
        loaded_custom_emoji_urls,
    )
    .0
}

pub(in crate::tui) fn format_message_translation_lines(
    message: &MessageState,
    state: &DashboardState,
    content_width: usize,
) -> Vec<MessageContentLine> {
    format_message_translation_lines_with_loaded_custom_emoji_urls(
        message,
        state,
        content_width,
        &[],
    )
}

pub(in crate::tui) fn format_message_translation_lines_with_loaded_custom_emoji_urls(
    message: &MessageState,
    state: &DashboardState,
    content_width: usize,
    loaded_custom_emoji_urls: &[String],
) -> Vec<MessageContentLine> {
    match state.message_translation_display(message) {
        Some(MessageTranslationDisplay::Loading) => format_translation_status_lines(
            "Translating...",
            content_width,
            theme::current().style(theme::HighlightGroup::MessageSecondary),
        ),
        Some(MessageTranslationDisplay::Ready(text)) => {
            let text_width = content_width
                .saturating_sub(TRANSLATION_ANCHOR.width())
                .max(1);
            let anchor_style = theme::current().style(theme::HighlightGroup::MessageSelectedBorder);
            format_message_text_lines_with_loaded_custom_emoji_urls(
                message,
                state,
                text,
                text_width,
                loaded_custom_emoji_urls,
            )
            .into_iter()
            .enumerate()
            .map(|(index, line)| {
                let prefix = if index == 0 {
                    TRANSLATION_ANCHOR
                } else {
                    TRANSLATION_CONTINUATION
                };
                prefix_message_content_line_with_style(prefix, anchor_style, line)
            })
            .collect()
        }
        Some(MessageTranslationDisplay::Failed(message)) => format_translation_status_lines(
            &format!("Translation failed: {message}"),
            content_width,
            theme::current().style(theme::HighlightGroup::Error),
        ),
        None => Vec::new(),
    }
}

fn format_translation_status_lines(
    text: &str,
    content_width: usize,
    text_style: Style,
) -> Vec<MessageContentLine> {
    let text_width = content_width
        .saturating_sub(TRANSLATION_ANCHOR.width())
        .max(1);
    wrap_plain_text_at_words(text, text_width)
        .into_iter()
        .enumerate()
        .map(|(index, line)| {
            let prefix = if index == 0 {
                TRANSLATION_ANCHOR
            } else {
                TRANSLATION_CONTINUATION
            };
            MessageContentLine::from_line(Line::from(vec![
                Span::styled(
                    prefix,
                    theme::current().style(theme::HighlightGroup::MessageSelectedBorder),
                ),
                Span::styled(line, text_style),
            ]))
        })
        .collect()
}

#[cfg(test)]
pub(in crate::tui) fn format_message_content_lines_with_loaded_custom_emoji_urls(
    message: &MessageState,
    state: &DashboardState,
    width: usize,
    loaded_custom_emoji_urls: &[String],
) -> Vec<MessageContentLine> {
    let (mut lines, reaction_lines) = format_message_content_sections_with_loaded_custom_emoji_urls(
        message,
        state,
        width,
        loaded_custom_emoji_urls,
    );
    lines.extend(reaction_lines);
    lines
}

pub(in crate::tui) fn format_message_content_sections(
    message: &MessageState,
    state: &DashboardState,
    width: usize,
) -> (Vec<MessageContentLine>, Vec<MessageContentLine>) {
    format_message_content_sections_with_loaded_custom_emoji_urls(message, state, width, &[])
}

pub(in crate::tui) fn format_message_content_sections_with_loaded_custom_emoji_urls(
    message: &MessageState,
    state: &DashboardState,
    width: usize,
    loaded_custom_emoji_urls: &[String],
) -> (Vec<MessageContentLine>, Vec<MessageContentLine>) {
    let is_components_v2 = message.flags & MESSAGE_FLAG_IS_COMPONENTS_V2 != 0;
    let attachment_summary_lines = if is_components_v2 || message.attachments.is_empty() {
        Vec::new()
    } else {
        format_attachment_summary_lines(&message.attachments)
    };
    let mut lines = Vec::new();

    if let Some(system_lines) = format_system_message_lines(message, state, width) {
        return (system_lines, Vec::new());
    }

    let renders_poll_card = message.reply.is_none() && message.poll.is_some();
    let chat_input_command_line = format_chat_input_command_line(message, state, width);
    if let Some(line) = chat_input_command_line.clone() {
        lines.push(line);
    }

    if let Some(line) = message.reply.as_ref().map(|reply| {
        let author_is_mentioned = reply_author_is_mentioned(message, reply);
        format_reply_line(reply, message.guild_id, author_is_mentioned, state, width)
    }) {
        lines.push(line);
    } else if let Some(poll) = message.poll.as_ref() {
        let content = display_text_with_stickers(message.content.as_deref(), &message.stickers)
            .map(|value| {
                let rendered = render_discord_timestamps(value, state.hour_format_24());
                state.render_user_mentions_with_highlights(
                    message.guild_id,
                    &message.mentions,
                    message.mention_everyone,
                    &message.mention_roles,
                    rendered,
                )
            });
        lines.extend(format_poll_lines(
            poll,
            content,
            width,
            loaded_custom_emoji_urls,
        ));
    } else if chat_input_command_line.is_none()
        && let Some(line) = format_message_kind_line(message.message_kind)
    {
        lines.push(line);
    }

    let mut last_standalone_emoji_row = None;
    let standalone_content = (!renders_poll_card && !is_components_v2)
        .then(|| display_text_with_stickers(message.content.as_deref(), &message.stickers))
        .flatten();
    if let Some(value) = standalone_content {
        let content_start = lines.len();
        let (content_lines, standalone_row) =
            format_message_text_section_with_loaded_custom_emoji_urls(
                message,
                state,
                &value,
                width,
                loaded_custom_emoji_urls,
            );
        last_standalone_emoji_row = standalone_row.map(|row| content_start + row);
        lines.extend(content_lines);
    }
    if !is_components_v2 {
        lines.extend(format_embed_lines(
            &message.embeds,
            &EmbedFormatContext {
                message_content: message.content.as_deref(),
                show_custom_emoji: state.show_custom_emoji(),
                hour_format_24: state.hour_format_24(),
                width,
                loaded_custom_emoji_urls,
            },
        ));
    }
    let mut next_section_thumbnail_index = 0;
    lines.extend(format_component_lines(
        &message.components,
        &ComponentFormatContext {
            guild_id: message.guild_id,
            mentions: &message.mentions,
            mention_everyone: message.mention_everyone,
            mention_roles: &message.mention_roles,
            attachments: &message.attachments,
        },
        state,
        width,
        loaded_custom_emoji_urls,
        &mut next_section_thumbnail_index,
    ));
    for attachment in attachment_summary_lines {
        lines.push(MessageContentLine::attachment(truncate_text(
            &attachment,
            width,
        )));
    }
    if let Some(snapshot) = message.forwarded_snapshots.first() {
        lines.extend(format_forwarded_snapshot(
            snapshot,
            state,
            width,
            loaded_custom_emoji_urls,
            &mut next_section_thumbnail_index,
        ));
    }
    if lines.is_empty() {
        lines.push(MessageContentLine::styled_text(
            if message.content.is_some() {
                "<empty message>".to_owned()
            } else {
                "<message content unavailable>".to_owned()
            },
            theme::current().apply(
                theme::HighlightGroup::Muted,
                theme::current().style(theme::HighlightGroup::MessageBody),
            ),
            Vec::new(),
        ));
    }

    if message.edited_timestamp.is_some() {
        if let Some(line_index) = last_standalone_emoji_row {
            append_standalone_emoji_edited_marker(&mut lines, line_index, width);
        } else {
            append_edited_marker(&mut lines, width);
        }
    }

    let reaction_lines = format_message_reaction_lines(
        &message.reactions,
        width,
        state.show_custom_emoji(),
        state.show_reaction_emoji(),
    );
    (lines, reaction_lines)
}

fn format_message_text_section_with_loaded_custom_emoji_urls(
    message: &MessageState,
    state: &DashboardState,
    text: &str,
    width: usize,
    loaded_custom_emoji_urls: &[String],
) -> (Vec<MessageContentLine>, Option<usize>) {
    let rendered = render_discord_timestamps(text, state.hour_format_24());
    let rendered = state.render_user_mentions_with_highlights(
        message.guild_id,
        &message.mentions,
        message.mention_everyone,
        &message.mention_roles,
        rendered,
    );
    let body_style = theme::current().style(theme::HighlightGroup::MessageBody);
    if state.show_custom_emoji()
        && let Some(standalone_emojis) = standalone_emojis(&rendered)
    {
        let lines = format_standalone_emoji_lines(
            standalone_emojis,
            width,
            body_style,
            loaded_custom_emoji_urls,
        );
        let standalone_row = lines.len() - usize::from(EmojiImageSize::Standalone.height());
        (lines, Some(standalone_row))
    } else {
        (
            wrap_markdown_message_lines_with_loaded_custom_emoji_urls(
                state,
                rendered,
                width,
                body_style,
                loaded_custom_emoji_urls,
            ),
            None,
        )
    }
}

/// Discord treats emoji-only messages as media rather than inline text. Keep
/// that decision in the formatter so scroll metrics reserve the full image
/// height before the image protocols finish loading.
struct StandaloneEmoji {
    fallback: String,
    url: String,
}

fn standalone_emojis(rendered: &RenderedText) -> Option<Vec<StandaloneEmoji>> {
    let mut emojis = Vec::new();
    let mut cursor = 0;

    for slot in &rendered.emoji_slots {
        if slot.byte_start < cursor || slot.byte_start > rendered.text.len() {
            return None;
        }
        push_standalone_unicode_emojis(rendered.text.get(cursor..slot.byte_start)?, &mut emojis)?;

        let slot_end = slot.byte_start.checked_add(slot.byte_len)?;
        let fallback = rendered.text.get(slot.byte_start..slot_end)?;
        emojis.push(StandaloneEmoji {
            fallback: fallback.to_owned(),
            url: slot.url.clone(),
        });
        cursor = slot_end;
    }

    push_standalone_unicode_emojis(rendered.text.get(cursor..)?, &mut emojis)?;
    (!emojis.is_empty()).then_some(emojis)
}

fn push_standalone_unicode_emojis(value: &str, output: &mut Vec<StandaloneEmoji>) -> Option<()> {
    for grapheme in value.graphemes(true) {
        if grapheme.chars().all(char::is_whitespace) {
            continue;
        }
        output.push(StandaloneEmoji {
            fallback: grapheme.to_owned(),
            url: unicode_emoji_image_url(grapheme)?,
        });
    }
    Some(())
}

fn standalone_emoji_fallback_cell(fallback: &str) -> String {
    let cell_width = usize::from(EmojiImageSize::Standalone.width());
    let mut cell = truncate_display_width(fallback, cell_width);
    cell.push_str(&" ".repeat(cell_width.saturating_sub(cell.width())));
    cell
}

fn format_standalone_emoji_lines(
    emojis: Vec<StandaloneEmoji>,
    width: usize,
    style: Style,
    loaded_custom_emoji_urls: &[String],
) -> Vec<MessageContentLine> {
    let image_width = usize::from(EmojiImageSize::Standalone.width());
    let emojis_per_row = (width / image_width).max(1);
    let mut lines = Vec::new();

    for row in emojis.chunks(emojis_per_row) {
        let mut text = String::new();
        let mut image_slots = Vec::with_capacity(row.len());
        for (index, emoji) in row.iter().enumerate() {
            let image_ready = loaded_custom_emoji_urls.iter().any(|url| url == &emoji.url);
            let cell = if image_ready {
                " ".repeat(image_width)
            } else {
                standalone_emoji_fallback_cell(&emoji.fallback)
            };
            let byte_start = text.len();
            let byte_len = cell.len();
            text.push_str(&cell);
            image_slots.push(MessageContentImageSlot {
                col: u16::try_from(index.saturating_mul(image_width)).unwrap_or(u16::MAX),
                byte_start,
                byte_len,
                image_size: EmojiImageSize::Standalone,
                url: emoji.url.clone(),
            });
        }
        lines.push(
            MessageContentLine::styled_text(text, style, Vec::new()).with_image_slots(image_slots),
        );
        for _ in 1..EmojiImageSize::Standalone.height() {
            lines.push(MessageContentLine::styled_text(
                String::new(),
                style,
                Vec::new(),
            ));
        }
    }

    lines
}

fn append_edited_marker(lines: &mut Vec<MessageContentLine>, width: usize) {
    let marker_style = theme::current().style(theme::HighlightGroup::Edited);
    let marker_width = EDITED_MARKER.width();
    if let Some(line) = lines.last_mut()
        && line.text.width().saturating_add(marker_width) <= width
    {
        line.append_styled_suffix(EDITED_MARKER, marker_style);
        return;
    }
    lines.push(MessageContentLine::styled_text(
        EDITED_MARKER.trim().to_owned(),
        marker_style,
        Vec::new(),
    ));
}

fn append_standalone_emoji_edited_marker(
    lines: &mut Vec<MessageContentLine>,
    line_index: usize,
    width: usize,
) {
    let marker_style = theme::current().style(theme::HighlightGroup::Edited);
    let marker_width = EDITED_MARKER.width();
    if let Some(line) = lines.get_mut(line_index)
        && line.text.width().saturating_add(marker_width) <= width
    {
        line.append_styled_suffix(EDITED_MARKER, marker_style);
        return;
    }

    // The rows below the anchor are occupied by the image. Insert a separate
    // marker below them instead of letting the image cover the text.
    let marker_index = line_index
        .saturating_add(usize::from(EmojiImageSize::Standalone.height()))
        .min(lines.len());
    lines.insert(
        marker_index,
        MessageContentLine::styled_text(EDITED_MARKER.trim().to_owned(), marker_style, Vec::new()),
    );
}

fn wrap_rendered_text_lines_with_loaded_custom_emoji_urls(
    rendered: RenderedText,
    width: usize,
    style: Style,
    loaded_custom_emoji_urls: &[String],
) -> Vec<MessageContentLine> {
    let rendered =
        rendered_text_with_loaded_custom_emoji_placeholders(rendered, loaded_custom_emoji_urls);
    wrap_rendered_text_lines(rendered, width, style)
}

fn wrap_rendered_text_lines(
    rendered: RenderedText,
    width: usize,
    style: Style,
) -> Vec<MessageContentLine> {
    let rendered = rendered_text_with_url_highlights(rendered);
    wrap_rendered_text_lines_with_styled_ranges(rendered, width, style, &[])
}

fn wrap_rendered_text_lines_with_styled_ranges(
    rendered: RenderedText,
    width: usize,
    style: Style,
    styled_ranges: &[StyledPrefix],
) -> Vec<MessageContentLine> {
    wrap_text_with_metadata(
        &rendered.text,
        &rendered.highlights,
        &rendered.emoji_slots,
        width,
    )
    .into_iter()
    .map(|wrapped| {
        let mut line =
            MessageContentLine::styled_text(wrapped.text, style, wrapped.text_highlights)
                .with_image_slots(wrapped.image_slots);
        for range in
            styled_ranges_for_range(styled_ranges, wrapped.source_start, wrapped.source_end)
        {
            line.styled_prefixes.push(range);
        }
        line
    })
    .collect()
}

fn rendered_text_without_prefix(rendered: RenderedText, prefix_len: usize) -> RenderedText {
    rendered_text_slice(&rendered, prefix_len, rendered.text.len())
}

fn rendered_text_slice(rendered: &RenderedText, start: usize, end: usize) -> RenderedText {
    let start = start.min(rendered.text.len());
    let end = end.min(rendered.text.len());
    let text = rendered.text[start..end].to_owned();
    let highlights = highlights_for_range(&rendered.highlights, start, end);
    let emoji_slots = rendered
        .emoji_slots
        .iter()
        .filter_map(|slot| {
            let slot_end = slot.byte_start.saturating_add(slot.byte_len);
            (start <= slot.byte_start && slot_end <= end).then(|| InlineEmojiSlot {
                byte_start: slot.byte_start.saturating_sub(start),
                byte_len: slot.byte_len,
                display_width: slot.display_width,
                url: slot.url.clone(),
            })
        })
        .collect();

    RenderedText {
        text,
        highlights,
        emoji_slots,
    }
}

fn rendered_text_with_url_highlights(mut rendered: RenderedText) -> RenderedText {
    rendered.highlights.extend(url_highlights(&rendered.text));
    rendered
}

fn url_highlights(value: &str) -> Vec<TextHighlight> {
    detected_url_ranges(value)
        .into_iter()
        .map(|(start, end)| TextHighlight {
            start,
            end,
            kind: TextHighlightKind::Url,
        })
        .collect()
}

fn rendered_text_with_loaded_custom_emoji_placeholders(
    rendered: RenderedText,
    loaded_custom_emoji_urls: &[String],
) -> RenderedText {
    if loaded_custom_emoji_urls.is_empty() || rendered.emoji_slots.is_empty() {
        return rendered;
    }

    let RenderedText {
        text,
        highlights,
        emoji_slots,
    } = rendered;
    let mut slots: Vec<usize> = (0..emoji_slots.len()).collect();
    slots.sort_by_key(|index| emoji_slots[*index].byte_start);

    let mut output = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut replacements = Vec::new();
    let mut slot_updates = vec![None; emoji_slots.len()];

    for index in slots {
        let slot = &emoji_slots[index];
        let start = slot.byte_start;
        let end = slot.byte_start.saturating_add(slot.byte_len);
        if start < cursor
            || end > text.len()
            || !text.is_char_boundary(start)
            || !text.is_char_boundary(end)
        {
            continue;
        }

        output.push_str(&text[cursor..start]);
        let new_start = output.len();
        if loaded_custom_emoji_urls.iter().any(|url| url == &slot.url) {
            let placeholder = " ".repeat(usize::from(EmojiImageSize::Compact.width()));
            output.push_str(&placeholder);
            replacements.push(TextReplacement {
                input_start: start,
                input_end: end,
                output_start: new_start,
                output_len: placeholder.len(),
            });
            slot_updates[index] = Some(InlineEmojiSlot {
                byte_start: new_start,
                byte_len: placeholder.len(),
                display_width: EmojiImageSize::Compact.width(),
                url: slot.url.clone(),
            });
        } else {
            output.push_str(&text[start..end]);
            slot_updates[index] = Some(InlineEmojiSlot {
                byte_start: new_start,
                byte_len: slot.byte_len,
                display_width: slot.display_width,
                url: slot.url.clone(),
            });
        }
        cursor = end;
    }

    if replacements.is_empty() {
        return RenderedText {
            text,
            highlights,
            emoji_slots,
        };
    }

    output.push_str(&text[cursor..]);
    let mut rendered = RenderedText {
        text: output,
        highlights,
        emoji_slots,
    };
    rendered.remap_metadata(&replacements);
    for (slot, update) in rendered.emoji_slots.iter_mut().zip(slot_updates) {
        if let Some(update) = update {
            *slot = update;
        }
    }
    rendered
}

fn rendered_text_line(rendered: RenderedText, style: Style) -> MessageContentLine {
    let image_slots = emoji_slots_to_image_slots(&rendered.text, &rendered.emoji_slots);
    MessageContentLine::styled_text(rendered.text, style, rendered.highlights)
        .with_image_slots(image_slots)
}

fn prepend_rendered_text(prefix: String, mut rendered: RenderedText) -> RenderedText {
    let shift = prefix.len();
    for highlight in &mut rendered.highlights {
        highlight.start = highlight.start.saturating_add(shift);
        highlight.end = highlight.end.saturating_add(shift);
    }
    for slot in &mut rendered.emoji_slots {
        slot.byte_start = slot.byte_start.saturating_add(shift);
    }
    rendered.text.insert_str(0, &prefix);
    rendered
}

fn truncate_rendered_text(rendered: RenderedText, limit: usize) -> RenderedText {
    let mut chars = rendered.text.char_indices();
    let cutoff = match chars.nth(limit) {
        Some((index, _)) => index,
        None => return rendered,
    };
    let mut text = rendered.text[..cutoff].to_owned();
    text.push_str("...");
    let highlights = rendered
        .highlights
        .into_iter()
        .filter(|highlight| highlight.start < cutoff)
        .map(|highlight| TextHighlight {
            start: highlight.start,
            end: highlight.end.min(cutoff),
            kind: highlight.kind,
        })
        .collect();
    let emoji_slots = rendered
        .emoji_slots
        .into_iter()
        .filter(|slot| slot.byte_start.saturating_add(slot.byte_len) <= cutoff)
        .collect();
    RenderedText {
        text,
        highlights,
        emoji_slots,
    }
}

fn prefix_message_content_line(prefix: &str, mut line: MessageContentLine) -> MessageContentLine {
    let byte_shift = prefix.len();
    let col_shift = u16::try_from(prefix.width()).unwrap_or(u16::MAX);
    for highlight in &mut line.text_highlights {
        highlight.start = highlight.start.saturating_add(byte_shift);
        highlight.end = highlight.end.saturating_add(byte_shift);
    }
    for styled_prefix in &mut line.styled_prefixes {
        styled_prefix.start = styled_prefix.start.saturating_add(byte_shift);
    }
    for slot in &mut line.image_slots {
        slot.col = slot.col.saturating_add(col_shift);
        slot.byte_start = slot.byte_start.saturating_add(byte_shift);
    }
    for slot in &mut line.preview_slots {
        slot.col = slot.col.saturating_add(col_shift);
    }
    line.text.insert_str(0, prefix);
    line
}

/// Single-line variant of slot distribution for places where wrapping is skipped.
fn emoji_slots_to_image_slots(
    text: &str,
    emoji_slots: &[InlineEmojiSlot],
) -> Vec<MessageContentImageSlot> {
    if emoji_slots.is_empty() {
        return Vec::new();
    }
    let mut output = Vec::with_capacity(emoji_slots.len());
    for slot in emoji_slots {
        let prefix = text.get(..slot.byte_start).unwrap_or("");
        let col = u16::try_from(prefix.width()).unwrap_or(u16::MAX);
        output.push(MessageContentImageSlot {
            col,
            byte_start: slot.byte_start,
            byte_len: slot.byte_len,
            image_size: EmojiImageSize::Compact,
            url: slot.url.clone(),
        });
    }
    output
}

fn prefix_message_content_line_without_underline(
    prefix: &str,
    line: MessageContentLine,
) -> MessageContentLine {
    let style = line.style.remove_modifier(Modifier::UNDERLINED);
    prefix_message_content_line_with_style(prefix, style, line)
}

pub(in crate::tui) fn prefix_message_content_line_with_style(
    prefix: &str,
    style: Style,
    mut line: MessageContentLine,
) -> MessageContentLine {
    line = prefix_message_content_line(prefix, line);
    line.styled_prefixes.push(StyledPrefix {
        start: 0,
        len: prefix.len(),
        style,
        patch_base: false,
    });
    line
}

/// Whether the enclosing message's mention list contains the referenced
/// author. Discord reports an enabled reply ping that way; an explicit
/// mention of the same author in the reply body is indistinguishable from
/// it in the received data.
fn reply_author_is_mentioned(message: &MessageState, reply: &ReplyInfo) -> bool {
    reply.author_id.is_some_and(|author_id| {
        message
            .mentions
            .iter()
            .any(|mention| mention.user_id == author_id)
    })
}

fn format_reply_line(
    reply: &ReplyInfo,
    guild_id: Option<Id<GuildMarker>>,
    author_is_mentioned: bool,
    state: &DashboardState,
    width: usize,
) -> MessageContentLine {
    let content = display_text_with_stickers(reply.content.as_deref(), &reply.stickers)
        .unwrap_or_else(|| "<empty message>".to_owned());
    let content = render_discord_timestamps(content, state.hour_format_24());
    let content =
        state.render_user_mentions_with_highlights(guild_id, &reply.mentions, false, &[], content);
    let author = if author_is_mentioned {
        format!("@{}", reply.author)
    } else {
        reply.author.clone()
    };
    let content = prepend_rendered_text(format!("╭─ {author} : "), content);
    rendered_text_line(
        truncate_rendered_text(content, width),
        theme::current().style(theme::HighlightGroup::MessageSecondary),
    )
}

fn display_text_with_stickers(content: Option<&str>, stickers: &[StickerInfo]) -> Option<String> {
    let content = content.filter(|value| !value.is_empty());
    let stickers = sticker_display_text(stickers);
    match (content, stickers) {
        (Some(content), Some(stickers)) => Some(format!("{content}\n{stickers}")),
        (Some(content), None) => Some(content.to_owned()),
        (None, Some(stickers)) => Some(stickers),
        (None, None) => None,
    }
}

fn sticker_display_text(stickers: &[StickerInfo]) -> Option<String> {
    (!stickers.is_empty()).then(|| {
        stickers
            .iter()
            .map(|sticker| format!("[Sticker: {}]", sticker.name))
            .collect::<Vec<_>>()
            .join(" ")
    })
}

pub(in crate::tui) fn text_highlight_style(kind: TextHighlightKind) -> Style {
    let theme = theme::current();
    match kind {
        TextHighlightKind::SelfMention => theme.style(theme::HighlightGroup::MentionSelf),
        TextHighlightKind::OtherMention => theme.style(theme::HighlightGroup::MentionOther),
        TextHighlightKind::RoleMention {
            color,
            notifies_current_user,
        } => {
            let mut style = if notifies_current_user {
                theme.style(theme::HighlightGroup::MentionSelf)
            } else {
                theme.style(theme::HighlightGroup::MentionRole)
            };
            if !notifies_current_user
                && style.bg.is_none()
                && !theme.background_is_cleared(theme::HighlightGroup::MentionRole)
            {
                style = style.bg(discord_role_mention_background(color));
            }
            apply_discord_foreground(style, Some(color))
        }
        TextHighlightKind::Url => theme.style(theme::HighlightGroup::MessageLink),
        TextHighlightKind::Timestamp => theme.style(theme::HighlightGroup::InlineTimestamp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::style::Color;

    #[test]
    fn message_content_line_spans_combine_prefix_and_mention_styles() {
        let mention_start = ">> hello ".len();
        let line = MessageContentLine {
            text: ">> hello @alice".to_owned(),
            style: Style::default().add_modifier(Modifier::UNDERLINED),
            text_highlights: vec![TextHighlight {
                start: mention_start,
                end: mention_start + "@alice".len(),
                kind: TextHighlightKind::SelfMention,
            }],
            styled_prefixes: vec![StyledPrefix {
                start: 0,
                len: ">> ".len(),
                style: Style::default().fg(Color::Red),
                patch_base: false,
            }],
            image_slots: Vec::new(),
            preview_slots: Vec::new(),
        };

        let spans = line.spans();

        assert_eq!(spans[0].content.as_ref(), ">> ");
        assert_eq!(spans[0].style.fg, Some(Color::Red));
        assert!(!spans[0].style.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(spans[1].content.as_ref(), "hello ");
        assert!(spans[1].style.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(spans[2].content.as_ref(), "@alice");
        assert!(spans[2].style.add_modifier.contains(Modifier::UNDERLINED));
        assert_eq!(
            spans[2].style.bg,
            text_highlight_style(TextHighlightKind::SelfMention).bg
        );
    }

    #[test]
    fn sticker_only_message_renders_sticker_label() {
        let message = MessageState {
            stickers: vec![StickerInfo::test(11, "Laugh")],
            ..Default::default()
        };
        let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>(),
            vec!["[Sticker: Laugh]"]
        );
    }

    #[test]
    fn backslash_escapes_inline_markdown_markers() {
        let message = MessageState {
            content: Some(r"\*test\* and \*\*bold\*\* and *hello \* world*".to_owned()),
            ..Default::default()
        };
        let lines = format_message_content_lines(&message, &DashboardState::new(), 80);
        let spans = lines[0].spans();

        assert_eq!(lines[0].text, "*test* and **bold** and hello * world");
        assert_eq!(spans[0].content.as_ref(), "*test* and **bold** and ");
        assert!(!spans[0].style.add_modifier.contains(Modifier::ITALIC));
        assert!(!spans[0].style.add_modifier.contains(Modifier::BOLD));
        assert_eq!(spans[1].content.as_ref(), "hello * world");
        assert!(spans[1].style.add_modifier.contains(Modifier::ITALIC));
    }
}
