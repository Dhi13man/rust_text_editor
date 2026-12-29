use tui::backend::Backend;
use tui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use tui::style::{Color, Style};
use tui::text::{Span, Spans};
use tui::widgets::{
    Block, BorderType, Borders, Cell, List, ListItem, ListState, Paragraph, Row, Table, Wrap,
};
use tui::Frame;
use tui_logger::TuiLoggerWidget;

use super::actions::Actions;
use super::file_picker::FilePicker;
use super::state::AppState;
use crate::app::App;

pub fn draw<B>(rect: &mut Frame<B>, app: &mut App)
where
    B: Backend,
{
    let size: Rect = rect.size();
    check_size(&size);

    // Vertical layout
    let chunks: Vec<Rect> = Layout::default()
        .direction(Direction::Vertical)
        .constraints(
            [
                Constraint::Length(3),
                Constraint::Min(10),
                Constraint::Length(12),
            ]
            .as_ref(),
        )
        .split(size);

    // Title
    let title = match (&app.picker, &app.open_path) {
        (Some(picker), _) => draw_picker_folder(picker, chunks[0].width),
        (None, Some(path)) => draw_open_prompt(path, chunks[0].width),
        (None, None) => draw_title(&app.state),
    };
    rect.render_widget(title, chunks[0]);

    // Body & Help
    let body_chunks: Vec<Rect> = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Min(20), Constraint::Length(32)].as_ref())
        .split(chunks[1]);

    match &app.picker {
        Some(picker) => draw_picker_list(rect, picker, body_chunks[0]),
        None => rect.render_widget(draw_body(app.is_loading(), app.state()), body_chunks[0]),
    }

    let help: Table = draw_help(app.actions());
    rect.render_widget(help, body_chunks[1]);

    // Logs
    let logs: TuiLoggerWidget = draw_logs();
    rect.render_widget(logs, chunks[2]);
}

fn draw_open_prompt(path: &str, width: u16) -> Paragraph<'static> {
    Paragraph::new(format!("{}▏", tail(path, width)))
        .style(Style::default().fg(Color::LightCyan))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Tab: browse | Enter to open | Esc to cancel"),
        )
}

fn draw_picker_folder(picker: &FilePicker, width: u16) -> Paragraph<'static> {
    let dir = printable(&picker.dir().to_string_lossy());
    Paragraph::new(tail(&dir, width).to_owned())
        .style(Style::default().fg(Color::LightCyan))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Enter: open | Left: up | Esc: cancel"),
        )
}

fn draw_picker_list<B: Backend>(rect: &mut Frame<B>, picker: &FilePicker, area: Rect) {
    let items: Vec<ListItem> = picker
        .entries()
        .iter()
        .map(|(name, is_dir)| {
            let slash = if *is_dir { "/" } else { "" };
            ListItem::new(format!("{}{}", printable(name), slash))
        })
        .collect();
    let title = if items.is_empty() {
        "Empty folder"
    } else {
        "Files"
    };
    let list = List::new(items)
        .style(Style::default().fg(Color::LightCyan))
        .highlight_symbol("> ")
        .block(Block::default().borders(Borders::ALL).title(title));
    // A fresh state scrolls just far enough to keep the selection in view.
    let mut state = ListState::default();
    state.select((!picker.entries().is_empty()).then_some(picker.selected()));
    rect.render_stateful_widget(list, area, &mut state);
}

/// File names may hold control characters, which must not reach the terminal.
fn printable(text: &str) -> String {
    text.replace(char::is_control, "\u{FFFD}")
}

fn tail(path: &str, width: u16) -> &str {
    // Keep the end of long paths visible without splitting a UTF-8 character.
    let available = usize::from(width.saturating_sub(3));
    let mut start = path.len();
    let mut used = 0;
    for (index, _) in path.char_indices().rev() {
        used += Span::raw(&path[index..start]).width();
        if used > available {
            break;
        }
        start = index;
    }
    &path[start..]
}

fn draw_title<'a>(state: &AppState) -> Paragraph<'a> {
    let mut title: String = "Rust Text Editor: ".to_owned();
    title.push_str(&state.get_path());
    title.push_str(" [");
    title.push_str(&state.get_all_open_file_names());
    title.push(']');
    Paragraph::new(title)
        .style(Style::default().fg(Color::LightCyan))
        .alignment(Alignment::Center)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .style(Style::default().fg(Color::White))
                .border_type(BorderType::Plain),
        )
}

fn check_size(rect: &Rect) {
    if rect.width < 52 {
        panic!("Require width >= 52, (got {})", rect.width);
    }
    if rect.height < 28 {
        panic!("Require height >= 28, (got {})", rect.height);
    }
}

fn draw_body<'a>(loading: bool, state: &AppState) -> Paragraph<'a> {
    let initialized_text = if !loading && state.is_initialized() {
        state.get_text().to_owned()
    } else {
        "..loading".to_owned()
    };

    // Split text into lines
    let text: Vec<Spans> = initialized_text
        .lines()
        .map(|line| Spans::from(Span::raw(line.to_owned())))
        .collect();
    Paragraph::new(text)
        .style(Style::default().fg(Color::LightCyan))
        .alignment(Alignment::Left)
        .block(
            Block::default()
                .title(if state.is_write_mode() {
                    "Write mode"
                } else {
                    "Input mode"
                })
                .borders(Borders::ALL)
                .style(Style::default().fg(Color::White))
                .border_type(BorderType::Plain),
        )
        .wrap(Wrap { trim: false })
        .scroll(*state.get_scroll_offset())
}

fn draw_help(actions: &Actions) -> Table<'_> {
    let key_style = Style::default().fg(Color::LightCyan);
    let help_style = Style::default().fg(Color::Gray);

    let mut rows = vec![];
    for action in actions.actions().iter() {
        let mut first = true;
        for key in action.keys() {
            let help = if first {
                first = false;
                action.to_string()
            } else {
                String::from("")
            };
            let row = Row::new(vec![
                Cell::from(Span::styled(key.to_string(), key_style)),
                Cell::from(Span::styled(help, help_style)),
            ]);
            rows.push(row);
        }
    }

    Table::new(rows)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Plain)
                .title("Help"),
        )
        .widths(&[Constraint::Length(11), Constraint::Min(20)])
        .column_spacing(1)
}

fn draw_logs<'a>() -> TuiLoggerWidget<'a> {
    TuiLoggerWidget::default()
        .style_error(Style::default().fg(Color::Red))
        .style_debug(Style::default().fg(Color::Green))
        .style_warn(Style::default().fg(Color::Yellow))
        .style_trace(Style::default().fg(Color::Gray))
        .style_info(Style::default().fg(Color::Blue))
        .block(
            Block::default()
                .title("Logs")
                .border_style(Style::default().fg(Color::White).bg(Color::Black))
                .borders(Borders::ALL),
        )
        .style(Style::default().fg(Color::White).bg(Color::Black))
}

#[cfg(test)]
mod open_prompt_tests {
    use super::*;
    use tui::buffer::Buffer;
    use tui::widgets::Widget;

    #[test]
    fn opened_text_keeps_indentation_and_mode_out_of_body() {
        let mut state = AppState::initialized();
        state.replace_text("  文");
        let area = Rect::new(0, 0, 52, 3);
        let mut buffer = Buffer::empty(area);
        draw_body(false, &state).render(area, &mut buffer);
        assert_eq!(buffer.get(3, 1).symbol, "文");
        assert!((5..51).all(|x| buffer.get(x, 1).symbol == " "));
    }

    #[tokio::test]
    async fn picker_keeps_a_selection_below_the_fold_in_view() {
        let dir = std::env::temp_dir().join(format!("rte-ui-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..40 {
            std::fs::write(dir.join(format!("{:02}\u{1b}é.txt", i)), "").unwrap();
        }
        let mut picker = FilePicker::open(dir.to_str().unwrap()).unwrap();
        for _ in 0..39 {
            picker.handle(crate::inputs::key::Key::Down).unwrap();
        }
        let mut terminal = tui::Terminal::new(tui::backend::TestBackend::new(52, 10)).unwrap();
        terminal
            .draw(|rect| draw_picker_list(rect, &picker, rect.size()))
            .unwrap();
        let shown: String = terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|cell| cell.symbol.as_str())
            .collect();
        assert!(shown.contains("> 39\u{FFFD}é.txt"));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_prompt_shows_controls_and_unicode_path_tail() {
        let area = Rect::new(0, 0, 52, 3);
        let mut buffer = Buffer::empty(area);
        let path = format!("{}文 q.txt", "x".repeat(70));
        draw_open_prompt(&path, area.width).render(area, &mut buffer);
        let row = |y| {
            (0..area.width)
                .map(|x| buffer.get(x, y).symbol.as_str())
                .collect::<String>()
        };
        assert!(row(0).contains("Enter to open | Esc to cancel"));
        assert!(row(1).contains('文'));
        assert!(row(1).contains("q.txt▏"));
    }
}
