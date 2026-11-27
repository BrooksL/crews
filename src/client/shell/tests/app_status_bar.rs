//! App-style status bar (`ui.style = "app"`) in the composed frame: it owns
//! the last row, and classic keeps its mode bar.

use super::*;
use crate::config::UiStyleConfig;

const COLS: u16 = 177;
const ROWS: u16 = 48;

fn shell(style: UiStyleConfig) -> ClientShellState {
    let mut config = Config::default();
    config.ui.style = style;
    config.theme.name = Some("crews".to_string());
    let mut state = ClientShellState::new(ClientShellConfig::from_config(&config));
    let mut snapshot = snapshot();
    snapshot.agents.push(ClientShellAgent {
        pane_id: "pane_1".into(),
        workspace_id: "ws_1".into(),
        tab_id: "tab_1".into(),
        name: None,
        display_agent: Some("claude".into()),
        agent: Some("claude".into()),
        title: None,
        terminal_title: None,
        terminal_title_stripped: None,
        agent_status: AgentStatus::Working,
        state_change_seq: 1,
        state_labels: Vec::new(),
        tokens: Vec::new(),
        focused: true,
    });
    state.set_snapshot(Box::new(snapshot));
    state.set_pane_surface(surface());
    state
}

fn last_row(state: &mut ClientShellState) -> String {
    let frame = state.compose(COLS, ROWS).expect("compose").frame;
    frame_rows(&frame)[usize::from(ROWS - 1)].clone()
}

#[test]
fn status_bar_fills_the_last_row_between_the_gutters() {
    let mut state = shell(UiStyleConfig::App);
    let row = last_row(&mut state);
    // Column 0 and column W-1 are gutters.
    assert!(
        row.starts_with("  TERMINAL   ⌃B prefix · ⌃B q detach  "),
        "{row:?}"
    );
    assert!(row.ends_with("  ◐ 1 working   default "), "{row:?}");

    state.mode = ClientShellMode::Prefix;
    let row = last_row(&mut state);
    assert!(row.starts_with("  PREFIX   esc cancel · "), "{row:?}");
    assert!(row.ends_with("  ◐ 1 working   default "), "{row:?}");
}

#[test]
fn status_bar_stays_behind_an_open_menu() {
    let mut state = shell(UiStyleConfig::App);
    last_row(&mut state);
    state.toggle_global_menu();
    assert!(state.overlay.is_some());
    assert!(last_row(&mut state).starts_with("  TERMINAL  "));
}

#[test]
fn copy_mode_and_errors_keep_the_classic_bar_on_the_chrome() {
    let mut state = shell(UiStyleConfig::App);
    state.set_endpoint_error("lost connection".to_owned());
    let row = last_row(&mut state);
    assert!(row.starts_with("  ERROR  lost connection"), "{row:?}");
    assert!(!row.contains("default"), "{row:?}");

    let mut state = shell(UiStyleConfig::App);
    state.mode = ClientShellMode::Copy;
    state.copy_mode = Some(ClientCopyModeState {
        pane_id: "pane_1".into(),
        content_revision: 0,
        geometry: (80, 24),
        alternate_screen_active: false,
        cursor: crate::api::schema::PaneTextPoint { row: 0, col: 0 },
        offset_from_bottom: 0,
        max_offset_from_bottom: 0,
        entry_offset_from_bottom: 0,
        selection: None,
        search_prompt: None,
        search_query: String::new(),
        search_direction: None,
        search_matches: Vec::new(),
        search_total: 0,
        search_current: None,
        search_current_global: None,
        search_generation: 0,
        copy_after_search: false,
    });
    let row = last_row(&mut state);
    assert!(
        row.starts_with("  COPY  h/j/k/l w/b/e { } move  "),
        "{row:?}"
    );
    assert!(!row.contains("default"), "{row:?}");
}

#[test]
fn classic_keeps_its_mode_bar() {
    let mut state = shell(UiStyleConfig::Classic);
    let row = last_row(&mut state);
    assert!(
        !row.contains("TERMINAL") && !row.contains("default"),
        "{row:?}"
    );

    state.mode = ClientShellMode::Prefix;
    let row = last_row(&mut state);
    assert!(
        row.contains(" PREFIX  esc cancel  ctrl+b send prefix  "),
        "{row:?}"
    );
    assert!(!row.contains("working"), "{row:?}");
}
