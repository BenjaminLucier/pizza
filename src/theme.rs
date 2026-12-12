//! The theme: named roles in the terminal's own colours.
//!
//! Code names a role, never a colour. Only the named ANSI colours and effects appear here, so
//! the user's colour scheme decides how they look; anstream strips them when the output isn't a
//! terminal or `NO_COLOR` is set, and crossterm does the same for inquire's prompts.

use anstyle::{AnsiColor, Effects, Style};
use inquire::ui::{Attributes, Color, ErrorMessageRenderConfig, RenderConfig, StyleSheet, Styled};

/// The thing that matters on screen: a title, the current item, a spinner.
pub(crate) const ACCENT: Style = AnsiColor::Magenta.on_default();
/// Passed, done, available: a store that's open, an order that's on its way.
pub(crate) const GOOD: Style = AnsiColor::Green.on_default();
/// Needs a look, held: a store that's closed.
pub(crate) const WARN: Style = AnsiColor::Yellow.on_default();
/// Failed, and an error's prefix.
pub(crate) const BAD: Style = AnsiColor::Red.on_default().bold();
/// A link, a path, a command to run.
pub(crate) const INFO: Style = AnsiColor::Cyan.on_default();
/// Secondary text, hints. Dim, never `BrightBlack`.
pub(crate) const MUTED: Style = Style::new().dimmed();
/// Headings, table headers and a receipt's total.
pub(crate) const HEADING: Style = Style::new().bold();

/// `text` in `style`, for `format!` and table cells.
pub(crate) fn paint(style: Style, text: impl std::fmt::Display) -> String {
    format!("{style}{text}{style:#}")
}

// --- clap ---------------------------------------------------------------------------------------

/// Help and error colours: `#[command(styles = theme::clap_styles())]`.
pub(crate) const fn clap_styles() -> clap::builder::Styles {
    clap::builder::Styles::styled()
        .header(HEADING.underline())
        .usage(HEADING.underline())
        .literal(ACCENT.bold())
        .placeholder(INFO)
        .error(BAD)
        .valid(GOOD)
        .invalid(WARN)
        .context(MUTED)
        .context_value(INFO)
}

// --- indicatif ----------------------------------------------------------------------------------

/// A spinner with a message: `ProgressBar::new_spinner().with_style(theme::spinner())`.
pub(crate) fn spinner() -> indicatif::ProgressStyle {
    indicatif::ProgressStyle::with_template("{spinner:.magenta} {msg} {elapsed:.dim}")
        .expect("the spinner template is valid")
}

// --- inquire ------------------------------------------------------------------------------------

/// Prompt colours: `inquire::Text::new(..).with_render_config(theme::prompts())`.
pub(crate) fn prompts() -> RenderConfig<'static> {
    RenderConfig::empty()
        .with_prompt_prefix(Styled::new("?").with_style_sheet(sheet(ACCENT)))
        .with_answered_prompt_prefix(Styled::new("✓").with_style_sheet(sheet(GOOD)))
        .with_default_value(sheet(MUTED))
        .with_help_message(sheet(MUTED))
        .with_answer(sheet(INFO))
        .with_canceled_prompt_indicator(Styled::new("cancelled").with_style_sheet(sheet(WARN)))
        .with_error_message(
            ErrorMessageRenderConfig::empty()
                .with_prefix(Styled::new("✗").with_style_sheet(sheet(BAD)))
                .with_message(sheet(BAD)),
        )
}

/// A role as an inquire style sheet: the same named colour, bold and italic. inquire has no dim,
/// so `MUTED` keeps the terminal's default colour there.
fn sheet(style: Style) -> StyleSheet {
    let mut sheet = StyleSheet::new();
    if let Some(anstyle::Color::Ansi(colour)) = style.get_fg_color() {
        sheet = sheet.with_fg(prompt_colour(colour));
    }
    let effects = style.get_effects();
    if effects.contains(Effects::BOLD) {
        sheet = sheet.with_attr(Attributes::BOLD);
    }
    if effects.contains(Effects::ITALIC) {
        sheet = sheet.with_attr(sheet.att | Attributes::ITALIC);
    }
    sheet
}

/// inquire calls the plain ANSI colours "dark" and the bright ones "light".
const fn prompt_colour(colour: AnsiColor) -> Color {
    match colour {
        AnsiColor::Black => Color::Black,
        AnsiColor::Red => Color::DarkRed,
        AnsiColor::Green => Color::DarkGreen,
        AnsiColor::Yellow => Color::DarkYellow,
        AnsiColor::Blue => Color::DarkBlue,
        AnsiColor::Magenta => Color::DarkMagenta,
        AnsiColor::Cyan => Color::DarkCyan,
        AnsiColor::White => Color::Grey,
        AnsiColor::BrightBlack => Color::DarkGrey,
        AnsiColor::BrightRed => Color::LightRed,
        AnsiColor::BrightGreen => Color::LightGreen,
        AnsiColor::BrightYellow => Color::LightYellow,
        AnsiColor::BrightBlue => Color::LightBlue,
        AnsiColor::BrightMagenta => Color::LightMagenta,
        AnsiColor::BrightCyan => Color::LightCyan,
        AnsiColor::BrightWhite => Color::White,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prompts_use_the_same_named_colours_as_the_roles() {
        assert_eq!(sheet(GOOD).fg, Some(Color::DarkGreen));
        assert_eq!(sheet(BAD).fg, Some(Color::DarkRed));
        assert!(sheet(BAD).att.contains(Attributes::BOLD));
        assert_eq!(sheet(MUTED).fg, None);
    }

    #[test]
    fn paint_ends_what_it_starts() {
        let text = paint(GOOD, "open");
        assert_eq!(anstream::adapter::strip_str(&text).to_string(), "open");
        assert!(text.ends_with(&GOOD.render_reset().to_string()));
    }
}
