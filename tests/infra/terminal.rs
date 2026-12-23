use flux::infra::terminal::{Cell, TerminalHandler, TerminalState};
use std::sync::{Arc, Mutex};
use vte::Parser;

fn test_state(cols: usize, rows: usize) -> TerminalState {
    TerminalState::new(cols, rows)
}

fn test_handler(state: Arc<Mutex<TerminalState>>) -> TerminalHandler {
    TerminalHandler {
        state,
        needs_redraw: Arc::new(std::sync::atomic::AtomicBool::new(false)),
    }
}

fn feed(handler: &mut TerminalHandler, input: &str) {
    let mut parser = Parser::new();
    parser.advance(handler, input.as_bytes());
}

fn feed_bytes(handler: &mut TerminalHandler, bytes: &[u8]) {
    let mut parser = Parser::new();
    parser.advance(handler, bytes);
}

fn assert_row(state: &TerminalState, row: usize, expected: &str) {
    let row_cells = &state.grid[row];
    let mut s = String::with_capacity(row_cells.len());
    for cell in row_cells {
        s.push(cell.ch);
    }
    assert_eq!(s, expected);
}

fn percent_decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '%' {
            let h1 = chars.next();
            let h2 = chars.next();
            if let (Some(a), Some(b)) = (h1, h2) {
                if let Ok(byte) = u8::from_str_radix(&format!("{a}{b}"), 16) {
                    out.push(byte as char);
                    continue;
                }
            }
        }
        out.push(c);
    }
    out
}

#[test]
fn test_new_state() {
    let state = test_state(80, 24);
    assert_eq!(state.cols, 80);
    assert_eq!(state.rows, 24);
    assert_eq!(state.cursor_x, 0);
    assert_eq!(state.cursor_y, 0);
    assert_eq!(state.grid.len(), 24);
    for row in &state.grid {
        assert_eq!(row.len(), 80);
        for cell in row {
            assert_eq!(cell.ch, ' ');
            assert!(cell.fg.is_none());
            assert!(cell.bg.is_none());
        }
    }
}

#[test]
fn test_resize_shrink() {
    let mut state = test_state(80, 24);
    for col in 0..10 {
        state.grid[0][col].ch = 'a';
    }
    state.resize(10, 5);
    assert_eq!(state.cols, 10);
    assert_eq!(state.rows, 5);
    assert_eq!(state.grid.len(), 5);
    assert_eq!(state.grid[0].len(), 10);
    for col in 0..10 {
        assert_eq!(state.grid[0][col].ch, 'a');
    }
}

#[test]
fn test_resize_expand() {
    let mut state = test_state(10, 5);
    state.grid[0][0].ch = 'x';
    state.resize(80, 24);
    assert_eq!(state.cols, 80);
    assert_eq!(state.rows, 24);
    assert_eq!(state.grid[0][0].ch, 'x');
    assert_eq!(state.grid[0][79].ch, ' ');
    assert_eq!(state.grid[23][0].ch, ' ');
}

#[test]
fn test_scroll_up() {
    let mut state = test_state(5, 3);
    state.grid[0][0].ch = '1';
    state.grid[1][0].ch = '2';
    state.grid[2][0].ch = '3';
    state.scroll_up();
    assert_eq!(state.grid[0][0].ch, '2');
    assert_eq!(state.grid[1][0].ch, '3');
    assert_eq!(state.grid[2][0].ch, ' ');
    assert_eq!(state.scrollback.len(), 1);
    assert_eq!(state.scrollback[0][0].ch, '1');
}

#[test]
fn test_clear() {
    let mut state = test_state(5, 3);
    state.grid[0][0].ch = 'a';
    state.grid[1][1].ch = 'b';
    state.cursor_x = 2;
    state.cursor_y = 1;
    state.clear();
    assert_eq!(state.cursor_x, 0);
    assert_eq!(state.cursor_y, 0);
    for row in &state.grid {
        for cell in row {
            assert_eq!(cell.ch, ' ');
        }
    }
    assert!(state.scrollback.is_empty());
    assert_eq!(state.scroll_offset, 0);
}

#[test]
fn test_scroll_lines() {
    let mut state = test_state(5, 3);
    state.scrollback.push(vec![Cell::blank(); 5]);
    state.scrollback.push(vec![Cell::blank(); 5]);
    state.scrollback.push(vec![Cell::blank(); 5]);
    state.scroll_offset = 0;
    state.scroll_lines(1);
    assert_eq!(state.scroll_offset, 1);
    state.scroll_lines(2);
    assert_eq!(state.scroll_offset, 3);
    state.scroll_lines(-1);
    assert_eq!(state.scroll_offset, 2);
    state.scroll_lines(-5);
    assert_eq!(state.scroll_offset, 0);
}

#[test]
fn test_selection_text() {
    let mut state = test_state(10, 3);
    state.grid[0][0].ch = 'a';
    state.grid[0][1].ch = 'b';
    state.grid[0][2].ch = 'c';
    state.selection_start = Some((0, 0));
    state.selection_end = Some((0, 2));
    let text = state.get_selected_text();
    assert_eq!(text, "abc");
}

#[test]
fn test_alt_screen() {
    let mut state = test_state(5, 3);
    state.grid[0][0].ch = 'x';
    state.cursor_x = 2;
    state.cursor_y = 1;
    state.enter_alt_screen();
    assert!(state.grid.iter().all(|row| row.iter().all(|c| c.ch == ' ')));
    assert_eq!(state.cursor_x, 0);
    assert_eq!(state.cursor_y, 0);
    state.exit_alt_screen();
    assert_eq!(state.grid[0][0].ch, 'x');
    assert_eq!(state.cursor_x, 2);
    assert_eq!(state.cursor_y, 1);
}

#[test]
fn test_color_from_256() {
    let color = TerminalState::color_from_256(1);
    assert_eq!(color.red(), 0.8);
    assert_eq!(color.green(), 0.0);
    assert_eq!(color.blue(), 0.0);
    let color = TerminalState::color_from_256(16);
    assert_eq!(color.red(), 0.0);
    assert_eq!(color.green(), 0.0);
    assert_eq!(color.blue(), 0.0);
    let color = TerminalState::color_from_256(232);
    assert_eq!(color.red(), 8.0 / 255.0);
    assert_eq!(color.green(), 8.0 / 255.0);
    assert_eq!(color.blue(), 8.0 / 255.0);
}

#[test]
fn test_print_character() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "Hello     ");
        assert_eq!(s.cursor_x, 5);
        assert_eq!(s.cursor_y, 0);
    }
}

#[test]
fn test_print_wrap() {
    let state = Arc::new(Mutex::new(test_state(5, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "12345");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "12345");
        assert_eq!(s.cursor_x, 4);
        assert_eq!(s.cursor_y, 0);
    }
    feed(&mut handler, "6");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_x, 1);
        assert_eq!(s.cursor_y, 1);
        assert_row(&s, 1, "6    ");
    }
}

#[test]
fn test_execute_carriage_return() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello\rWorld");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "World     ");
        assert_eq!(s.cursor_x, 5);
    }
}

#[test]
fn test_execute_newline() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello\nWorld");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "Hello     ");
        assert_row(&s, 1, "     World");
        assert_eq!(s.cursor_x, 9);
        assert_eq!(s.cursor_y, 1);
    }
}

#[test]
fn test_execute_tab() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "A\tB");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "A       B ");
        assert_eq!(s.cursor_x, 9);
    }
}

#[test]
fn test_execute_backspace() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello\x08");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "Hello     ");
        assert_eq!(s.cursor_x, 4);
    }
}

#[test]
fn test_csi_cursor_up_down() {
    let state = Arc::new(Mutex::new(test_state(10, 5)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "\x1b[2;2H");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_x, 1);
        assert_eq!(s.cursor_y, 1);
    }
    feed(&mut handler, "\x1b[A");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_y, 0);
    }
    feed(&mut handler, "\x1b[2B");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_y, 2);
    }
    feed(&mut handler, "\x1b[3C");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_x, 4);
    }
    feed(&mut handler, "\x1b[D");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_x, 3);
    }
}

#[test]
fn test_csi_erase_display() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "12345\n67890\nABCDE");
    feed(&mut handler, "\x1b[2;1H");
    feed(&mut handler, "\x1b[J");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 1, "          ");
        assert_row(&s, 2, "          ");
        assert_eq!(s.cursor_x, 0);
        assert_eq!(s.cursor_y, 1);
    }
}

#[test]
fn test_csi_erase_line() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello12345");
    feed(&mut handler, "\x1b[6G");
    feed(&mut handler, "\x1b[K");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "Hello     ");
    }
}

#[test]
fn test_csi_insert_lines() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "AAA\nBBB\nCCC");
    feed(&mut handler, "\x1b[1;1H");
    feed(&mut handler, "\x1b[1L");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "          ");
        assert_row(&s, 1, "AAA       ");
        assert_row(&s, 2, "   BBB    ");
        assert_eq!(s.grid.len(), 3);
    }
}

#[test]
fn test_csi_delete_lines() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "AAA\nBBB\nCCC");
    feed(&mut handler, "\x1b[1;1H");
    feed(&mut handler, "\x1b[1M");
    {
        let s = state.lock().unwrap();
        assert_row(&s, 0, "   BBB    ");
        assert_row(&s, 1, "      CCC ");
        assert_row(&s, 2, "          ");
    }
}

#[test]
fn test_csi_sgr_colors() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "\x1b[31mRed\x1b[0mNormal");
    {
        let s = state.lock().unwrap();
        let red = s.ansi_palette[1];
        let cell = &s.grid[0][0];
        assert_eq!(cell.ch, 'R');
        assert_eq!(cell.fg.unwrap(), red);
        // "Red" fills columns 0-2, so "Normal" starts at column 3.
        let cell_norm = &s.grid[0][3];
        // After `\x1b[0m` the cell uses the default foreground. The handler stores
        // that as `None` so the cell follows the theme, and the renderer falls back
        // to `state.fg_color`.
        assert_eq!(cell_norm.ch, 'N');
        assert!(cell_norm.fg.is_none());
    }
}

#[test]
fn test_csi_sgr_256() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "\x1b[38;5;196mColor");
    {
        let s = state.lock().unwrap();
        let color = TerminalState::color_from_256(196);
        let cell = &s.grid[0][0];
        assert_eq!(cell.fg.unwrap(), color);
    }
}

#[test]
fn test_csi_alt_screen() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "Hello");
    feed(&mut handler, "\x1b[?1049h");
    {
        let s = state.lock().unwrap();
        assert!(s.alt_screen.is_some());
        assert_row(&s, 0, "          ");
    }
    feed(&mut handler, "World");
    feed(&mut handler, "\x1b[?1049l");
    {
        let s = state.lock().unwrap();
        assert!(s.alt_screen.is_none());
        assert_row(&s, 0, "Hello     ");
    }
}

#[test]
fn test_csi_cursor_save_restore() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    feed(&mut handler, "\x1b[2;3H");
    feed(&mut handler, "\x1b[s");
    feed(&mut handler, "\x1b[5;5H");
    feed(&mut handler, "\x1b[u");
    {
        let s = state.lock().unwrap();
        assert_eq!(s.cursor_x, 2);
        assert_eq!(s.cursor_y, 1);
    }
}

#[test]
fn test_osc_7_cwd_change() {
    let state = Arc::new(Mutex::new(test_state(10, 3)));
    let mut handler = test_handler(state.clone());
    let captured = Arc::new(Mutex::new(None));
    {
        let mut s = state.lock().unwrap();
        let cap = captured.clone();
        s.on_cwd_change = Some(Box::new(move |p| {
            *cap.lock().unwrap() = Some(p);
        }));
    }
    feed_bytes(&mut handler, b"\x1b]7;file:///\x1b\\");
    {
        let cap = captured.lock().unwrap();
        assert_eq!(*cap, Some(std::path::PathBuf::from("/")));
    }
}

#[test]
fn test_percent_decode() {
    assert_eq!(percent_decode("hello"), "hello");
    assert_eq!(percent_decode("hello%20world"), "hello world");
    assert_eq!(percent_decode("%41"), "A");
    assert_eq!(percent_decode("%FF"), "\u{ff}");
    assert_eq!(percent_decode("%"), "%");
    assert_eq!(percent_decode("%2"), "%");
}

fn run(cols: usize, rows: usize, input: &str) -> Arc<Mutex<TerminalState>> {
    let state = Arc::new(Mutex::new(test_state(cols, rows)));
    feed(&mut test_handler(state.clone()), input);
    state
}

/// Which cells of a row have a background, as `#` and `.`.
fn painted(state: &TerminalState, row: usize) -> String {
    let mark = |cell: &Cell| if cell.bg.is_some() { '#' } else { '.' };
    state.grid[row].iter().map(mark).collect()
}

#[test]
fn erasing_keeps_the_background() {
    let state = run(
        4,
        3,
        "\x1b[48;2;26;27;38mab\x1b[K\r\n\x1b[2X\x1b[m\r\n\x1b[K",
    );
    let state = state.lock().unwrap();
    assert_row(&state, 0, "ab  ");
    assert_eq!(painted(&state, 0), "####");
    assert_eq!(painted(&state, 1), "##..");
    assert_eq!(painted(&state, 2), "....");
}

#[test]
fn only_the_scroll_region_moves() {
    let state = run(1, 4, "a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[3;1H\n");
    let state = state.lock().unwrap();
    for (row, text) in ["a", "c", " ", "d"].into_iter().enumerate() {
        assert_row(&state, row, text);
    }
    assert!(state.scrollback.is_empty());
}

#[test]
fn reverse_index_and_line_shifts_stay_in_the_region() {
    let state = run(1, 4, "a\r\nb\r\nc\r\nd\x1b[2;3r\x1b[2;1H\x1bM");
    for (row, text) in ["a", " ", "b", "d"].into_iter().enumerate() {
        assert_row(&state.lock().unwrap(), row, text);
    }
    feed(&mut test_handler(state.clone()), "\x1b[M");
    for (row, text) in ["a", "b", " ", "d"].into_iter().enumerate() {
        assert_row(&state.lock().unwrap(), row, text);
    }
}

#[test]
fn private_sequences_are_not_mistaken_for_plain_ones() {
    let state = run(4, 2, "\x1b[2;2H\x1b[s\x1b[1;1H\x1b[?u\x1b[>4;2m");
    let state = state.lock().unwrap();
    assert_eq!((state.cursor_x, state.cursor_y), (0, 0));
    assert!(!state.underline && !state.dim);
}

#[test]
fn colon_colors_and_underline_colors() {
    let state = run(4, 1, "\x1b[4:3;58:2::1:2:3;48:2::255:0:0m");
    let state = state.lock().unwrap();
    assert!(state.underline && !state.bold && !state.dim);
    assert_eq!(state.current_bg, gtk::gdk::RGBA::new(1.0, 0.0, 0.0, 1.0));
}

#[test]
fn mouse_belongs_to_the_program_only_while_it_asks() {
    use gtk::gdk::ModifierType;
    let state = run(4, 1, "\x1b[?1002h\x1b[?1006h");
    {
        let state = state.lock().unwrap();
        assert!(state.sgr_mouse && state.mouse_is_reported(ModifierType::empty()));
        assert!(!state.mouse_is_reported(ModifierType::SHIFT_MASK));
    }
    let state = run(4, 1, "\x1b[?1002h\x1b[?1006h\x1b[?1002l\x1b[?1006l");
    let state = state.lock().unwrap();
    assert!(!state.sgr_mouse && !state.mouse_is_reported(ModifierType::empty()));
}
