use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::{Block, Borders, Clear, Paragraph, Wrap},
};
use unicode_width::UnicodeWidthStr;

use crate::tui::theme;

fn render_app_header(frame: &mut Frame) {
    let area = frame.area();
    if area.height == 0 {
        return;
    }
    let header = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: 1,
    };
    let title = format!(" Concord - v{} ", env!("CARGO_PKG_VERSION"));
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            title,
            theme::current().style(theme::HighlightGroup::HeaderTitle),
        )))
        .alignment(Alignment::Left),
        header,
    );
}

use crate::discord::password_auth::MfaMethod;

use super::{
    state::{LoginScreen, LoginState, PasswordField},
    terminal_events::mfa_supports,
};

pub(super) fn render(frame: &mut Frame, state: &LoginState) {
    clear_area(frame, frame.area());
    match state.screen {
        LoginScreen::ModeSelect => render_mode_select(frame, state),
        LoginScreen::TokenInput => render_token_input(frame, state),
        LoginScreen::PasswordInput => render_password_input(frame, state),
        LoginScreen::MfaSelect => render_mfa_select(frame, state),
        LoginScreen::MfaCode => render_mfa_code(frame, state),
        LoginScreen::Qr => render_qr(frame, state),
    }
    render_app_header(frame);
}

fn render_mode_select(frame: &mut Frame, state: &LoginState) {
    let area = centered_rect(72, 18, frame.area());
    let key_bindings = &state.key_bindings;

    let mut lines = vec![
        Line::from(Span::styled("Discord login", accent_style())),
        Line::from(""),
        Line::from("Choose how you want to log in:"),
        Line::from(""),
        choice_line(
            key_bindings.login_token_choice_prefix(),
            "Use Discord token (from a Chrome login)",
        ),
        choice_line(
            key_bindings.login_password_choice_prefix(),
            "Login with email/phone and password",
        ),
        choice_line(
            key_bindings.login_qr_choice_prefix(),
            "Login with QR code (scan with the mobile app)",
        ),
        Line::from(""),
    ];

    if let Some(notice) = &state.notice {
        lines.push(notice_line(notice));
        lines.push(Line::from(""));
    }
    if let Some(error) = &state.error {
        lines.push(error_line(error));
        lines.push(Line::from(""));
    }

    lines.push(Line::from(Span::styled(
        key_bindings.login_cancel_quit_label(),
        dim_style(),
    )));

    render_wrapped_login_panel(frame, area, " Login ", lines);
}

fn render_token_input(frame: &mut Frame, state: &LoginState) {
    let area = centered_rect(72, 14, frame.area());
    let masked = mask_chars(&state.token_input);
    let key_bindings = &state.key_bindings;

    let persistence_text = if state.notice.is_some() {
        "Paste your token below. It will be used for this session.".to_owned()
    } else {
        format!(
            "Paste your token below. It will be saved to {}.",
            crate::token_store::credential_path_display()
        )
    };

    let mut lines = vec![
        Line::from(Span::styled("Token login", accent_style())),
        Line::from(""),
        Line::from(persistence_text),
        notice_line("Use a Chrome token and don't log out there, or Discord may revoke it."),
        Line::from(""),
        Line::from(vec![
            Span::styled(
                format!("{} Token  ", crate::tui::icons::Icon::Prompt.glyph()),
                active_style(),
            ),
            Span::styled(masked, active_style()),
        ]),
    ];

    if let Some(error) = &state.error {
        lines.push(error_line(error));
    } else {
        lines.push(Line::from(""));
    }

    if let Some(notice) = &state.notice {
        lines.push(notice_line(notice));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        key_bindings.login_token_input_label(),
        dim_style(),
    )));

    render_wrapped_login_panel(frame, area, " Token ", lines);
}

fn render_password_input(frame: &mut Frame, state: &LoginState) {
    let area = centered_rect(82, 18, frame.area());
    let key_bindings = &state.key_bindings;
    let password_mask = mask_chars(&state.password.password);
    let login_active = state.password.active_field == PasswordField::Login;
    let password_active = state.password.active_field == PasswordField::Password;
    let login_style = if login_active {
        active_style()
    } else {
        dim_style()
    };
    let password_style = if password_active {
        active_style()
    } else {
        dim_style()
    };
    let prompt = format!("{} ", crate::tui::icons::Icon::Prompt.glyph());
    let inactive = " ".repeat(prompt.width());
    let login_marker = if login_active { &prompt } else { &inactive };
    let password_marker = if password_active { &prompt } else { &inactive };

    let mut lines = vec![
        Line::from(Span::styled("Email/password login", accent_style())),
        Line::from(""),
        error_line("Warning: Email/password login may cause a temporary account restriction."),
        error_line("Use it with caution. Token login is recommended."),
        Line::from(""),
        Line::from("Credentials are used only to request a Discord token."),
        Line::from("They are not saved. Captcha is not supported here."),
        Line::from(""),
        Line::from(vec![
            Span::styled(format!("{login_marker}Email/phone  "), login_style),
            Span::styled(state.password.login.clone(), login_style),
        ]),
        Line::from(vec![
            Span::styled(format!("{password_marker}Password     "), password_style),
            Span::styled(password_mask, password_style),
        ]),
        Line::from(""),
    ];

    if state.password.in_progress && !state.password.status.is_empty() {
        lines.push(notice_line(&state.password.status));
    } else if let Some(error) = &state.error {
        lines.push(error_line(error));
    } else {
        lines.push(Line::from(""));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        key_bindings.login_password_input_label(),
        dim_style(),
    )));

    render_wrapped_login_panel(frame, area, " Email Login ", lines);
}

fn render_mfa_select(frame: &mut Frame, state: &LoginState) {
    let area = centered_rect(82, 16, frame.area());
    let key_bindings = &state.key_bindings;
    let mut lines = vec![
        Line::from(Span::styled("Multi-factor authentication", accent_style())),
        Line::from(""),
        Line::from("Discord requires another verification step."),
        Line::from(""),
    ];

    if mfa_supports(&state.password.mfa, MfaMethod::Totp) {
        lines.push(choice_line(
            key_bindings.login_totp_choice_prefix(),
            "Use TOTP authenticator code",
        ));
    }
    if mfa_supports(&state.password.mfa, MfaMethod::Sms) {
        lines.push(choice_line(
            key_bindings.login_sms_choice_prefix(),
            "Send SMS verification code",
        ));
    }
    lines.push(Line::from(""));

    if state.password.in_progress && !state.password.status.is_empty() {
        lines.push(notice_line(&state.password.status));
    } else if let Some(error) = &state.error {
        lines.push(error_line(error));
    } else if !state.password.status.is_empty() {
        lines.push(Line::from(Span::raw(state.password.status.clone())));
    } else {
        lines.push(Line::from(""));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        key_bindings.login_back_quit_label(),
        dim_style(),
    )));

    render_wrapped_login_panel(frame, area, " MFA ", lines);
}

pub(super) fn render_mfa_code(frame: &mut Frame, state: &LoginState) {
    let area = centered_rect(82, 15, frame.area());
    let key_bindings = &state.key_bindings;
    let method = match state.password.mfa_method {
        Some(MfaMethod::Totp) => "TOTP code",
        Some(MfaMethod::Sms) => "SMS code",
        None => "MFA code",
    };
    let mut lines = vec![
        Line::from(Span::styled("Multi-factor authentication", accent_style())),
        Line::from(""),
        Line::from(state.password.status.clone()),
        Line::from(""),
        Line::from(vec![
            Span::styled(format!("{method}  "), active_style()),
            Span::styled(mask_chars(&state.password.mfa_code), active_style()),
        ]),
        Line::from(""),
    ];

    if let Some(error) = &state.error {
        lines.push(error_line(error));
    } else {
        lines.push(Line::from(""));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        key_bindings.login_mfa_code_label(),
        dim_style(),
    )));

    render_wrapped_login_panel(frame, area, " MFA Code ", lines);
}

fn render_qr(frame: &mut Frame, state: &LoginState) {
    let area = frame.area();
    let key_bindings = &state.key_bindings;

    let mut lines = vec![
        Line::from(Span::styled("Discord QR login", accent_style())),
        Line::from(""),
    ];

    if let Some(bitmap) = &state.qr.bitmap {
        for row_pair in bitmap.chunks(2) {
            let top = &row_pair[0];
            let bottom = row_pair.get(1);
            let mut line = String::with_capacity(top.len());
            for x in 0..top.len() {
                let upper = top[x];
                let lower = bottom.map(|row| row[x]).unwrap_or(false);
                let ch = match (upper, lower) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => ' ',
                };
                line.push(ch);
            }
            lines.push(Line::from(Span::styled(line, Style::default())));
        }
        lines.push(Line::from(""));
    }

    if !state.qr.status.is_empty() {
        lines.push(Line::from(Span::raw(state.qr.status.clone())));
    }
    if let Some(user) = &state.qr.pending_user {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!("Confirming login as {user}"),
            theme::current().style(theme::HighlightGroup::Success),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        key_bindings.login_cancel_quit_label(),
        dim_style(),
    )));

    clear_area(frame, area);
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Center)
            .block(login_block(" QR Login ")),
        area,
    );
}

fn render_wrapped_login_panel(
    frame: &mut Frame,
    area: Rect,
    title: &'static str,
    lines: Vec<Line<'static>>,
) {
    clear_area(frame, area);
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Left)
            .wrap(Wrap { trim: false })
            .block(login_block(title)),
        area,
    );
}

fn accent_style() -> Style {
    theme::current().style(theme::HighlightGroup::LoginTitle)
}

fn dim_style() -> Style {
    theme::current().style(theme::HighlightGroup::LoginHint)
}

fn active_style() -> Style {
    theme::current().style(theme::HighlightGroup::ActiveField)
}

fn error_line(value: impl AsRef<str>) -> Line<'static> {
    Line::from(Span::styled(
        value.as_ref().to_owned(),
        theme::current().style(theme::HighlightGroup::Error),
    ))
}

fn notice_line(value: impl AsRef<str>) -> Line<'static> {
    Line::from(Span::styled(
        value.as_ref().to_owned(),
        theme::current().style(theme::HighlightGroup::Warning),
    ))
}

fn choice_line(key: &'static str, text: &'static str) -> Line<'static> {
    Line::from(vec![Span::styled(key, key_style()), Span::raw(text)])
}

fn key_style() -> Style {
    theme::current().style(theme::HighlightGroup::Shortcut)
}

fn login_block(title: &'static str) -> Block<'static> {
    let theme = theme::current();
    Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(theme.border_type(theme::BorderSurface::Login))
        .border_style(theme.style(theme::HighlightGroup::LoginBorder))
        .title_style(theme.style(theme::HighlightGroup::LoginTitle))
}

fn clear_area(frame: &mut Frame, area: Rect) {
    frame.render_widget(Clear, area);
    frame.render_widget(
        Block::default().style(theme::current().style(theme::HighlightGroup::Normal)),
        area,
    );
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let [vertical] = Layout::vertical([Constraint::Length(height)])
        .flex(ratatui::layout::Flex::Center)
        .areas(area);

    let [horizontal] = Layout::horizontal([Constraint::Length(width)])
        .flex(ratatui::layout::Flex::Center)
        .areas(vertical);

    horizontal
}

fn mask_chars(value: &str) -> String {
    "•".repeat(value.chars().count())
}
