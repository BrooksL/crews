//! The status bar for the polished shell (`ui.style = "app"`): the mode as a
//! pill and key hints on the left, agent counts and the session name on the
//! right. It replaces the classic mode bar, except in copy mode and for
//! connection errors, which keep the classic bar on the chrome.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

use crate::api::schema::AgentStatus;
use crate::app::app_tokens::AppTokens;
use crate::app::state::Palette;
use crate::config::{ActionKeybinds, LiveKeybindConfig};
use crate::protocol::ClientShellAgent;

use super::key_hints::{action_hint, compact_key};
use super::render::display_width;
use super::shape::{self, Corners};
use super::ClientShellMode;

/// Columns between the pill and the hints, and between the hints and the counts.
const SECTION_GAP: u16 = 2;
/// Columns between counts, and between the counts and the session name.
const COUNT_GAP: u16 = 3;
const HINT_SEPARATOR: &str = " · ";

pub(super) fn render(
    buffer: &mut Buffer,
    bar: Rect,
    mode: ClientShellMode,
    agents: &[ClientShellAgent],
    session: &str,
    keybinds: &LiveKeybindConfig,
    palette: &Palette,
    app: &AppTokens,
    corners: &mut Corners,
) {
    if bar.is_empty() {
        return;
    }
    shape::clear(buffer, bar, app.chrome_bg);
    let pill = shape::pill(
        buffer,
        (bar.x, bar.y),
        bar.right(),
        mode_label(mode),
        Style::default()
            .fg(app.text_secondary)
            .bg(app.card_bg)
            .add_modifier(Modifier::BOLD),
        app.chrome_bg,
        corners,
    );
    let left = pill.right().saturating_add(SECTION_GAP);
    let right = render_right(buffer, bar, left, agents, session, palette, app);

    // Hints fill the space between the pill and the counts; one that doesn't
    // fit whole is dropped along with the rest.
    let style = Style::default().fg(app.label).bg(app.chrome_bg);
    let limit = right.saturating_sub(SECTION_GAP);
    let mut x = left;
    for (index, hint) in hints(mode, keybinds).iter().enumerate() {
        let separator = if index == 0 { "" } else { HINT_SEPARATOR };
        let width = display_width(separator) + display_width(hint);
        if x.saturating_add(width) > limit {
            break;
        }
        buffer.set_string(x, bar.y, separator, style);
        buffer.set_string(x + display_width(separator), bar.y, hint, style);
        x += width;
    }
}

fn mode_label(mode: ClientShellMode) -> &'static str {
    match mode {
        ClientShellMode::Terminal => "TERMINAL",
        ClientShellMode::Prefix => "PREFIX",
        ClientShellMode::Navigate => "NAVIGATE",
        ClientShellMode::Resize => "RESIZE",
        ClientShellMode::Copy => "COPY",
    }
}

/// Key hints for `mode`, read from the live keybinds. Unbound actions are left out.
fn hints(mode: ClientShellMode, keybinds: &LiveKeybindConfig) -> Vec<String> {
    let prefix = compact_key(&keybinds.primary_prefix_label());
    let keys = &keybinds.keybinds;
    // Once the prefix is down, only the rest of a prefix binding is left to press.
    let after_prefix = |action: &ActionKeybinds, word: &str| {
        let rest = action.prefix_rhs_label()?;
        let first = rest.split(" / ").next().unwrap_or(&rest);
        Some(format!("{} {word}", compact_key(first)))
    };
    let fixed = |hint: &str| Some(hint.to_owned());
    let hints = match mode {
        ClientShellMode::Terminal => vec![
            Some(format!("{prefix} prefix")),
            action_hint(keybinds, &keys.detach).map(|key| format!("{key} detach")),
        ],
        ClientShellMode::Prefix => vec![
            fixed("esc cancel"),
            Some(format!("{prefix} send prefix")),
            after_prefix(&keys.workspace_picker, "workspace nav"),
            after_prefix(&keys.help, "keybinds"),
        ],
        ClientShellMode::Navigate => vec![
            fixed("esc back"),
            fixed("↑/↓ workspace"),
            fixed("tab pane"),
            after_prefix(&keys.help, "keybinds"),
        ],
        ClientShellMode::Resize => vec![fixed("h/l width"), fixed("j/k height"), fixed("esc done")],
        // Copy mode draws the classic bar; this is only reached behind an overlay.
        ClientShellMode::Copy => Vec::new(),
    };
    hints.into_iter().flatten().collect()
}

/// Draw the non-zero agent counts and the session name against the right edge,
/// no further left than `min_x`. Returns the column they start at.
///
/// When they don't all fit, they start at `min_x` and are cut off on the
/// right, so "needs you" is the last to go.
fn render_right(
    buffer: &mut Buffer,
    bar: Rect,
    min_x: u16,
    agents: &[ClientShellAgent],
    session: &str,
    palette: &Palette,
    app: &AppTokens,
) -> u16 {
    // Agents with no state yet read as idle, as they do in the sidebar.
    let mut counts = [
        (AgentStatus::Blocked, "needs you", 0u32),
        (AgentStatus::Working, "working", 0),
        (AgentStatus::Done, "done", 0),
        (AgentStatus::Idle, "idle", 0),
    ];
    for agent in agents {
        let slot = match agent.agent_status {
            AgentStatus::Blocked => 0,
            AgentStatus::Working => 1,
            AgentStatus::Done => 2,
            AgentStatus::Idle | AgentStatus::Unknown => 3,
        };
        counts[slot].2 += 1;
    }
    let mut items: Vec<(Option<(&str, Color)>, String)> = counts
        .iter()
        .filter(|(_, _, count)| *count > 0)
        .map(|(status, word, count)| {
            let symbol = super::app_sidebar::app_status_symbol(*status, palette, app);
            (Some(symbol), format!("{count} {word}"))
        })
        .collect();
    items.push((None, session.to_owned()));

    let item_width = |(symbol, text): &(Option<(&str, Color)>, String)| {
        symbol.map_or(0, |(symbol, _)| display_width(symbol) + 1) + display_width(text)
    };
    let total = items.iter().map(item_width).sum::<u16>() + COUNT_GAP * (items.len() as u16 - 1);
    let start = bar.right().saturating_sub(total).max(min_x);
    let mut x = start;
    for item in &items {
        if x >= bar.right() {
            break;
        }
        let (symbol, text) = item;
        let mut text_x = x;
        let text_color = if let Some((symbol, color)) = symbol {
            buffer.set_string(
                x,
                bar.y,
                symbol,
                Style::default().fg(*color).bg(app.chrome_bg),
            );
            text_x += display_width(symbol) + 1;
            palette.text
        } else {
            app.label
        };
        buffer.set_stringn(
            text_x,
            bar.y,
            text,
            usize::from(bar.right().saturating_sub(text_x)),
            Style::default().fg(text_color).bg(app.chrome_bg),
        );
        x = x.saturating_add(item_width(item) + COUNT_GAP);
    }
    start
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{BindingConfig, Config};

    const WIDTH: u16 = 120;

    fn app_config() -> Config {
        let mut config = Config::default();
        config.ui.style = crate::config::UiStyleConfig::App;
        config.theme.name = Some("crews".to_string());
        config
    }

    fn shell_config(config: &Config) -> super::super::ClientShellConfig {
        super::super::ClientShellConfig::from_config(config)
    }

    fn agent(status: AgentStatus) -> ClientShellAgent {
        ClientShellAgent {
            pane_id: "pane".into(),
            workspace_id: "ws".into(),
            tab_id: "tab".into(),
            name: None,
            display_agent: None,
            agent: None,
            title: None,
            terminal_title: None,
            terminal_title_stripped: None,
            agent_status: status,
            state_change_seq: 0,
            state_labels: Vec::new(),
            tokens: Vec::new(),
            focused: false,
        }
    }

    fn draw(
        config: &Config,
        width: u16,
        mode: ClientShellMode,
        agents: &[ClientShellAgent],
    ) -> Buffer {
        let config = shell_config(config);
        let app = config.app_tokens().copied().unwrap();
        let bar = Rect::new(0, 0, width, 1);
        let mut buffer = Buffer::empty(bar);
        render(
            &mut buffer,
            bar,
            mode,
            agents,
            "work",
            &config.keybinds,
            &config.palette,
            &app,
            &mut Corners::square(),
        );
        buffer
    }

    fn text(buffer: &Buffer) -> String {
        (0..buffer.area.width)
            .map(|x| buffer[(x, 0)].symbol())
            .collect()
    }

    /// The bar with the run of spaces between its left and right halves removed.
    fn halves(buffer: &Buffer) -> (String, String) {
        let text = text(buffer);
        let (left, right) = text.split_once("    ").unwrap_or((&text, ""));
        (left.to_owned(), right.trim_start().to_owned())
    }

    #[test]
    fn each_mode_shows_its_pill_and_hints_from_the_default_keybinds() {
        for (mode, expected) in [
            (
                ClientShellMode::Terminal,
                " TERMINAL   ⌃B prefix · ⌃B q detach",
            ),
            (
                ClientShellMode::Prefix,
                " PREFIX   esc cancel · ⌃B send prefix · w workspace nav · ? keybinds",
            ),
            (
                ClientShellMode::Navigate,
                " NAVIGATE   esc back · ↑/↓ workspace · tab pane · ? keybinds",
            ),
            (
                ClientShellMode::Resize,
                " RESIZE   h/l width · j/k height · esc done",
            ),
            (ClientShellMode::Copy, " COPY"),
        ] {
            let buffer = draw(&app_config(), WIDTH, mode, &[]);
            assert_eq!(halves(&buffer), (expected.to_owned(), "work".to_owned()));
        }
    }

    #[test]
    fn pill_hints_counts_and_session_use_their_tokens_on_the_chrome() {
        let config = shell_config(&app_config());
        let app = config.app_tokens().copied().unwrap();
        let buffer = draw(
            &app_config(),
            WIDTH,
            ClientShellMode::Terminal,
            &[agent(AgentStatus::Blocked)],
        );
        let style = |needle: &str| {
            let text = text(&buffer);
            let column = text[..text.find(needle).unwrap()].chars().count() as u16;
            buffer[(column, 0)].style()
        };

        let pill = style("TERMINAL");
        assert_eq!(
            (pill.fg, pill.bg),
            (Some(app.text_secondary), Some(app.card_bg))
        );
        assert!(pill.add_modifier.contains(Modifier::BOLD));
        // The pill's padding columns are filled too.
        assert_eq!(buffer[(0, 0)].bg, app.card_bg);
        assert_eq!(buffer[(9, 0)].bg, app.card_bg);
        assert_eq!(buffer[(10, 0)].bg, app.chrome_bg);

        for (needle, fg) in [
            ("⌃B prefix", app.label),
            ("×", config.palette.red),
            ("1 needs you", config.palette.text),
            ("work", app.label),
        ] {
            let style = style(needle);
            assert_eq!(
                (style.fg, style.bg),
                (Some(fg), Some(app.chrome_bg)),
                "{needle}"
            );
        }
    }

    #[test]
    fn counts_cover_every_agent_and_hide_zeroes() {
        use AgentStatus::{Blocked, Done, Idle, Unknown, Working};
        let agents =
            |statuses: &[AgentStatus]| statuses.iter().copied().map(agent).collect::<Vec<_>>();
        for (statuses, expected) in [
            (
                vec![Blocked, Working, Done, Done, Idle, Unknown],
                "× 1 needs you   ◐ 1 working   ✓ 2 done   ○ 2 idle   work",
            ),
            (
                vec![Working, Working, Idle],
                "◐ 2 working   ○ 1 idle   work",
            ),
            (vec![Done], "✓ 1 done   work"),
            (vec![], "work"),
        ] {
            let buffer = draw(
                &app_config(),
                WIDTH,
                ClientShellMode::Terminal,
                &agents(&statuses),
            );
            assert_eq!(halves(&buffer).1, expected);
            assert!(text(&buffer).ends_with(expected), "right-aligned");
        }
    }

    #[test]
    fn hints_follow_the_configured_keybinds() {
        let mut config = app_config();
        config.keys.prefix = BindingConfig::one("ctrl+a");
        config.keys.detach = BindingConfig::one("prefix+shift+x");
        config.keys.help = BindingConfig::one("prefix+h");
        let buffer = draw(&config, WIDTH, ClientShellMode::Terminal, &[]);
        assert_eq!(halves(&buffer).0, " TERMINAL   ⌃A prefix · ⌃A ⇧X detach");
        let buffer = draw(&config, WIDTH, ClientShellMode::Navigate, &[]);
        assert!(halves(&buffer).0.ends_with("tab pane · h keybinds"));

        // An unbound action drops its hint.
        config.keys.detach = BindingConfig::empty();
        config.keys.help = BindingConfig::empty();
        let buffer = draw(&config, WIDTH, ClientShellMode::Terminal, &[]);
        assert_eq!(halves(&buffer).0, " TERMINAL   ⌃A prefix");
        let buffer = draw(&config, WIDTH, ClientShellMode::Navigate, &[]);
        assert!(halves(&buffer).0.ends_with("↑/↓ workspace · tab pane"));
    }

    #[test]
    fn narrow_bars_drop_whole_hints_then_cut_the_right_side() {
        let agents = [agent(AgentStatus::Blocked), agent(AgentStatus::Idle)];
        // Room for the first hint only: the second would touch the counts.
        let buffer = draw(&app_config(), 62, ClientShellMode::Terminal, &agents);
        assert_eq!(
            text(&buffer),
            " TERMINAL   ⌃B prefix          × 1 needs you   ○ 1 idle   work"
        );
        // Too narrow for the right side: it starts after the pill and is cut
        // off on the right, so "needs you" survives.
        let buffer = draw(&app_config(), 30, ClientShellMode::Terminal, &agents);
        assert_eq!(text(&buffer), " TERMINAL   × 1 needs you   ○ ");
    }

    /// Per-frame cost of the status bar. It runs once per frame; only the
    /// count pass scales, with the number of agents.
    #[test]
    #[ignore = "profile; run with just bench-render-scale"]
    fn app_status_bar_render_scale_profile() {
        let config = shell_config(&app_config());
        let app = config.app_tokens().copied().unwrap();
        let bar = Rect::new(1, 0, 268, 1);
        let mut buffer = Buffer::empty(Rect::new(0, 0, 270, 1));
        for agent_count in [1usize, 15, 100] {
            let agents = (0..agent_count)
                .map(|index| {
                    agent(match index % 4 {
                        0 => AgentStatus::Blocked,
                        1 => AgentStatus::Working,
                        2 => AgentStatus::Done,
                        _ => AgentStatus::Idle,
                    })
                })
                .collect::<Vec<_>>();
            let mut samples = Vec::with_capacity(500);
            for _ in 0..500 {
                let started = std::time::Instant::now();
                render(
                    &mut buffer,
                    bar,
                    ClientShellMode::Terminal,
                    &agents,
                    "work",
                    &config.keybinds,
                    &config.palette,
                    &app,
                    &mut Corners::square(),
                );
                std::hint::black_box(&buffer);
                samples.push(started.elapsed().as_nanos());
            }
            samples.sort_unstable();
            eprintln!(
                "app-status-bar agents={agent_count} median_us={:.1} p95_us={:.1}",
                samples[250] as f64 / 1000.0,
                samples[475] as f64 / 1000.0
            );
        }
    }
}
