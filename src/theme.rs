//! The theme: named roles in the terminal's own colours (rust/references/terminal.md).
//!
//! Code names a role, never a colour. Only the named ANSI colours and effects appear here, so
//! the user's colour scheme decides how they look; anstream strips them when the output isn't a
//! terminal or `NO_COLOR` is set. pizza has no full-screen interface or progress bar, so those
//! sections of the template are left out.

use anstyle::{AnsiColor, Effects, Style};

/// The thing that matters on screen: a title, the current item, a spinner, a store or item code.
pub(crate) const ACCENT: Style = AnsiColor::Blue.on_default();
/// Passed, done, available: a store that's open, an order that's on its way.
pub(crate) const GOOD: Style = AnsiColor::Green.on_default();
/// Needs a look, held: a store that's closed, a note from the store.
pub(crate) const WARN: Style = AnsiColor::Yellow.on_default();
/// Failed, and an error's prefix.
pub(crate) const BAD: Style = AnsiColor::Red.on_default().bold();
/// A link, a path, a command to run, a dry run's "would".
pub(crate) const INFO: Style = AnsiColor::Cyan.on_default();
/// Secondary text, borders, hints. Dim, never `BrightBlack`.
pub(crate) const MUTED: Style = Style::new().dimmed();
/// Headings, table headers and a receipt's total.
pub(crate) const HEADING: Style = Style::new().bold();
/// The highlighted option in a menu, after [`MARKER`]. Never reverse video or a background.
pub(crate) const SELECTED: Style = ACCENT.bold();
/// Before the highlighted option; inquire indents the other options as far.
pub(crate) const MARKER: &str = "▸ ";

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
    indicatif::ProgressStyle::with_template("{spinner:.blue} {msg} {elapsed:.dim}")
        .expect("the spinner template is valid")
}

// --- inquire ------------------------------------------------------------------------------------

/// Menus in the theme's roles: `Select::new(..).with_render_config(theme::prompt())`.
///
/// inquire has bold and italic but no dim, so what would be `MUTED` is plain. The highlighted
/// option is `SELECTED` after [`MARKER`]. Under `NO_COLOR` only the effects are kept: inquire
/// writes through crossterm, not anstream.
pub(crate) fn prompt() -> inquire::ui::RenderConfig<'static> {
    use inquire::ui::{ErrorMessageRenderConfig, RenderConfig, Styled};

    let styled = |text, style| Styled::new(text).with_style_sheet(sheet(style));
    let mut config = RenderConfig::empty();
    config.prompt_prefix = styled("?", ACCENT);
    config.answered_prompt_prefix = styled("✓", GOOD);
    config.prompt = sheet(HEADING);
    config.help_message = sheet(INFO);
    config.answer = sheet(INFO);
    config.canceled_prompt_indicator = styled("cancelled", WARN);
    config.highlighted_option_prefix = styled(MARKER.trim_end(), ACCENT);
    config.selected_checkbox = styled("[x]", GOOD);
    config.selected_option = Some(sheet(SELECTED));
    config.error_message = ErrorMessageRenderConfig::empty()
        .with_prefix(styled("✗", BAD))
        .with_message(sheet(BAD));
    config
}

/// A role as an inquire style sheet: its named colour and the effects inquire has.
fn sheet(style: Style) -> inquire::ui::StyleSheet {
    use inquire::ui::{Attributes, Color, StyleSheet};

    let mut sheet = StyleSheet::empty();
    let effects = style.get_effects();
    if effects.contains(Effects::BOLD) {
        sheet = sheet.with_attr(Attributes::BOLD);
    }
    if effects.contains(Effects::ITALIC) {
        sheet = sheet.with_attr(sheet.att | Attributes::ITALIC);
    }
    let Some(anstyle::Color::Ansi(color)) = style.get_fg_color() else {
        return sheet;
    };
    if no_color() {
        return sheet;
    }
    // crossterm's `Dark*` are the 8 normal colours and its `*` (Light) the bright ones.
    let color = match color {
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
    };
    sheet.with_fg(color)
}

/// <https://no-color.org>: set and not empty.
fn no_color() -> bool {
    static NO_COLOR: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| {
        std::env::var_os("NO_COLOR").is_some_and(|value| !value.is_empty())
    });
    *NO_COLOR
}

#[cfg(test)]
mod tests {
    use inquire::ui::{Attributes, Color};

    use super::*;

    #[test]
    fn prompts_use_the_same_named_colours_as_the_roles() {
        assert_eq!(sheet(GOOD).fg, Some(Color::DarkGreen));
        assert_eq!(sheet(BAD).fg, Some(Color::DarkRed));
        assert!(sheet(BAD).att.contains(Attributes::BOLD));
        assert_eq!(sheet(MUTED).fg, None);
        assert_eq!(sheet(SELECTED).fg, Some(Color::DarkBlue));
        assert!(sheet(SELECTED).att.contains(Attributes::BOLD));
    }

    #[test]
    fn paint_ends_what_it_starts() {
        let text = paint(GOOD, "open");
        assert_eq!(anstream::adapter::strip_str(&text).to_string(), "open");
        assert!(text.ends_with(&GOOD.render_reset().to_string()));
    }
}
