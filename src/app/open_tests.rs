use super::*;
use crate::io::handler::IoAsyncHandler;
use std::sync::Arc;
use tokio::sync::{mpsc, Mutex};

const PATH: &str = "assets/文 q.txt";
const CONTENT: &str = include_str!("../../assets/文 q.txt");

fn editor() -> (App, mpsc::Receiver<IoEvent>) {
    let (tx, rx) = mpsc::channel(8);
    let mut app = App::new(tx);
    app.initialized();
    (app, rx)
}

async fn type_path(app: &mut App, path: &str) {
    app.do_action(Key::Ctrl('o')).await;
    for c in path.chars() {
        let key = if c == ' ' { Key::Space } else { Key::Char(c) };
        assert_eq!(app.do_action(key).await, AppReturn::Continue);
    }
    assert_eq!(app.open_path.as_deref(), Some(path));
}

async fn submit(mut app: App, rx: &mut mpsc::Receiver<IoEvent>) -> App {
    app.do_action(Key::Enter).await;
    assert!(app.open_path.is_none());
    assert!(app.is_loading());
    let event = rx.try_recv().unwrap();
    assert!(matches!(&event, IoEvent::OpenFile(_)));
    let shared = Arc::new(Mutex::new(app));
    IoAsyncHandler::new(shared.clone())
        .handle_io_event(event)
        .await;
    let app = Arc::try_unwrap(shared).ok().unwrap().into_inner();
    assert!(!app.is_loading());
    app
}

#[tokio::test]
async fn cancel_and_blank_input_leave_draft_untouched() {
    let (mut app, mut rx) = editor();
    app.toggle_write_mode(true);
    app.do_action(Key::Char('文')).await;
    let original = app.state().get_path();
    type_path(&mut app, "q w np").await;
    app.do_action(Key::Ctrl('c')).await;
    app.do_action(Key::Esc).await;
    assert!(app.open_path.is_none());
    type_path(&mut app, "  ").await;
    app.do_action(Key::Enter).await;
    assert!(app.open_path.is_none());
    assert!(!app.is_loading());
    assert!(rx.try_recv().is_err());
    assert!(app.state().is_write_mode());
    assert_eq!(app.state().get_path(), original);
    assert_eq!(app.state().get_text(), "文");
}

#[tokio::test]
async fn first_open_after_title_read_loads_exact_unicode_text() {
    let (mut app, mut rx) = editor();
    assert_eq!(app.state().get_path(), "Untitled");
    assert!(app.scroll_horizontal(1).is_err());
    type_path(&mut app, PATH).await;
    app.do_action(Key::Char('🦀')).await;
    app.do_action(Key::Backspace).await;
    let mut app = submit(app, &mut rx).await;
    assert_eq!(app.state().get_path(), PATH);
    assert_eq!(app.state().get_text(), CONTENT);
    assert_eq!(app.open_files_data_mut().get_open_file_paths().len(), 1);
}

#[tokio::test]
async fn missing_directory_and_invalid_utf8_keep_selection_and_scroll() {
    let (mut app, mut rx) = editor();
    app.toggle_write_mode(true);
    app.state.replace_text("unsaved\ndraft");
    app.scroll_vertical(1).unwrap();
    let original = app.state().get_path();
    for path in [
        "assets/missing.txt",
        "assets",
        "assets/screenshots/Editor_Initialized.png",
    ] {
        assert!(app.open_files_data_mut().open_file(path).is_err());
        type_path(&mut app, path).await;
        app = submit(app, &mut rx).await;
        assert_eq!(app.state().get_path(), original);
        assert_eq!(app.state().get_text(), "unsaved\ndraft");
        assert_eq!(app.state().get_scroll_offset(), &(0, 1));
        assert!(app.state().is_write_mode());
        assert_eq!(app.open_files_data_mut().get_open_file_paths().len(), 1);
    }
}

#[tokio::test]
async fn opening_and_reopening_preserve_both_unsaved_buffers() {
    let (mut app, mut rx) = editor();
    app.toggle_write_mode(true);
    app.state.replace_text("draft");
    let original = app.state().get_path();
    app.scroll_horizontal(1).unwrap();
    type_path(&mut app, PATH).await;
    let mut app = submit(app, &mut rx).await;
    assert_eq!(app.state().get_scroll_offset(), &(0, 0));
    assert_eq!(app.state().get_text(), CONTENT);
    app.do_action(Key::Char('!')).await;
    type_path(&mut app, PATH).await;
    let mut app = submit(app, &mut rx).await;
    assert_eq!(app.state().get_text(), format!("{}!", CONTENT));
    app.open_files_data_mut().select_previous_file();
    assert_eq!(app.state().get_path(), original);
    assert_eq!(app.state().get_text(), "draft");
    app.open_files_data_mut().select_next_file();
    assert_eq!(app.state().get_path(), PATH);
    assert_eq!(app.state().get_text(), format!("{}!", CONTENT));
}

#[tokio::test]
async fn tab_browses_folders_and_opens_the_chosen_file() {
    let (mut app, mut rx) = editor();
    type_path(&mut app, "assets").await;
    app.do_action(Key::Tab).await;
    app.do_action(Key::Down).await;
    let app = submit(app, &mut rx).await;
    assert_eq!(app.state().get_path(), PATH);
    assert_eq!(app.state().get_text(), CONTENT);
}

/// Holds `empty/`, `locked/`, `文 folder/né 🦀.txt` and `a.txt`, in the order listed.
fn tree(name: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("rte-{}-{}", std::process::id(), name));
    for dir in ["empty", "locked", "文 folder"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("文 folder/né 🦀.txt"), "héllo").unwrap();
    std::fs::write(root.join("a.txt"), "a").unwrap();
    root.canonicalize().unwrap()
}

async fn browse(app: &mut App, path: &std::path::Path, keys: &[Key]) {
    type_path(app, path.to_str().unwrap()).await;
    app.do_action(Key::Tab).await;
    for key in keys {
        assert_eq!(app.do_action(*key).await, AppReturn::Continue);
    }
}

fn picker(app: &App) -> (&std::path::Path, usize, usize) {
    let picker = app.picker.as_ref().unwrap();
    (picker.dir(), picker.entries().len(), picker.selected())
}

#[tokio::test]
async fn picker_walks_folders_and_keeps_the_unsaved_buffer() {
    let root = tree("walk");
    let (mut app, mut rx) = editor();
    app.toggle_write_mode(true);
    app.state.replace_text("draft");
    let original = app.state().get_path();
    let down = [Key::Down, Key::Down];
    browse(&mut app, &root, &down).await;
    app.do_action(Key::Right).await;
    assert_eq!(picker(&app), (root.join("文 folder").as_path(), 1, 0));
    app.do_action(Key::Left).await;
    assert_eq!(picker(&app), (root.as_path(), 4, 0));
    for key in [Key::Down, Key::Down, Key::Enter] {
        app.do_action(key).await;
    }
    let mut app = submit(app, &mut rx).await;
    assert!(app.picker.is_none());
    assert_eq!(app.state().get_text(), "héllo");
    app.open_files_data_mut().select_previous_file();
    assert_eq!(app.state().get_path(), original);
    assert_eq!(app.state().get_text(), "draft");
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn picker_cancel_and_empty_folder_change_nothing() {
    let root = tree("cancel");
    let (mut app, mut rx) = editor();
    app.toggle_write_mode(true);
    app.state.replace_text("draft");
    browse(&mut app, &root, &[Key::Enter]).await;
    for key in [Key::Down, Key::Up, Key::Enter, Key::Right, Key::Char('q')] {
        assert_eq!(app.do_action(key).await, AppReturn::Continue);
        assert_eq!(picker(&app), (root.join("empty").as_path(), 0, 0));
    }
    app.do_action(Key::Esc).await;
    assert!(app.picker.is_none() && app.open_path.is_none());
    assert!(rx.try_recv().is_err());
    assert_eq!(app.state().get_text(), "draft");
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(unix)]
#[tokio::test]
async fn picker_stays_put_on_unreadable_and_missing_folders() {
    use std::os::unix::fs::PermissionsExt;
    let root = tree("locked");
    let locked = root.join("locked");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let (mut app, mut rx) = editor();

    browse(&mut app, &root, &[Key::Down, Key::Enter]).await;
    assert_eq!(picker(&app), (root.as_path(), 4, 1));
    app.do_action(Key::Esc).await;

    for path in [locked.clone(), root.join("missing")] {
        browse(&mut app, &path, &[]).await;
        assert!(app.picker.is_none());
        assert_eq!(app.open_path.as_deref(), path.to_str());
        app.do_action(Key::Esc).await;
    }
    assert!(rx.try_recv().is_err());

    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(root).unwrap();
}
