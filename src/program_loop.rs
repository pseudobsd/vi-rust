use std::ops::ControlFlow;

use crate::{
    ALL_NORMAL_CHARS, action::match_action, count::update_count, global_state::GlobalState,
    meta_command::match_meta_command, mode::Mode, undo::Action, view::View,
};
use crate::error::Result;
use crossterm::event::{Event, KeyCode, read};

/// The main loop of Orinfar
/// Essentially just waits for a keypress, matches on it, then updates the state of the editor in
/// accordance with the action taken.
///
/// # Arguments
/// This function essentially consumes every relevant piece of data in the program
#[allow(clippy::too_many_lines)]
pub fn program_loop(mut global_state: GlobalState, mut view: View) -> Result<()> {
    let mut last_count = 1;
    let mut last_chained: Vec<char> = vec![];

    loop {
        let buffer = view.get_buffer_mut();
        buffer.update_list_reset();

        let event = read()?;

        if let Event::Resize(cols, rows) = event {
            view.resize(cols, rows);
            view.render(&global_state, false, true)?;

            continue;
        }

        let Event::Key(key) = event else { continue };

        match (key.code, global_state.mode.clone()) {
            (KeyCode::Char(c), Mode::Normal) if c.is_numeric() => {
                update_count(c, &mut global_state.count);
            }

            (KeyCode::Char(':'), Mode::Normal) => {
                global_state.mode = Mode::Meta;
                global_state.status_bar.push(':');
            }

            (KeyCode::Char('/'), Mode::Normal) => {
                global_state.mode.search();
                global_state.status_bar.push('/');
            }

            (KeyCode::Char('n'), Mode::Normal) => buffer.goto_next_string(&global_state.search_str),
            (KeyCode::Char('N'), Mode::Normal) => buffer.goto_prev_string(&global_state.search_str),

            (KeyCode::Char('.'), Mode::Normal) => match_action(
                &mut global_state,
                &mut last_chained,
                &mut last_count,
                &mut view,
            ),

            (KeyCode::Char(c), Mode::Normal) => {
                if !ALL_NORMAL_CHARS.contains(&c) {
                    continue;
                }
                global_state.chained.push(c);

                match_action(
                    &mut global_state,
                    &mut last_chained,
                    &mut last_count,
                    &mut view,
                );
            }

            (KeyCode::Esc, Mode::Normal) => {
                global_state.chained.clear();
                global_state.count = 1;
                global_state.next_operation = None;
            }

            (KeyCode::Esc, Mode::Insert) => {
                if buffer.cursor != buffer.get_start_of_line() {
                    buffer.cursor -= 1;
                }
                global_state.mode.normal();
            }

            (KeyCode::Backspace, Mode::Insert) => buffer.backspace(&mut global_state.undo_tree),

            (KeyCode::Char(c), Mode::Insert) => {
                buffer.insert_char(c);
                buffer.cursor += 1;
                buffer.update_list_use_current_line();

                let action = Action::insert(buffer.cursor - 1, &c);
                global_state.undo_tree.new_action_merge(action);
            }

            (KeyCode::Tab, Mode::Insert) => {
                buffer.insert_n_times(' ', 4);
                buffer.cursor += 4;

                buffer.update_list_use_current_line();
            }

            (KeyCode::Enter, Mode::Insert) => {
                let newline = buffer.insert_newline();

                let action = Action::insert(buffer.cursor - newline.len(), &newline);
                global_state.undo_tree.new_action(action);
            }

            (KeyCode::Enter, Mode::Meta) => {
                if match_meta_command(&mut global_state, &mut view)? == ControlFlow::Break(()) {
                    break;
                }
            }

            (KeyCode::Char(c), Mode::Meta | Mode::Search) => global_state.status_bar.push(c),

            (KeyCode::Esc, Mode::Meta | Mode::Search) => {
                global_state.mode.normal();
                global_state.status_bar.clear();
            }
            (KeyCode::Backspace, Mode::Meta | Mode::Search) => global_state.status_bar.delete(),

            (_, Mode::Meta) => {}

            (KeyCode::Enter, Mode::Search) => {
                global_state.search_str = global_state
                    .status_bar
                    .buffer()
                    .split_at(1)
                    .1
                    .chars()
                    .collect();

                global_state.mode.normal();
                global_state.status_bar.clear();
            }

            (KeyCode::Left, Mode::Normal | Mode::Insert) => buffer.prev_char(),
            (KeyCode::Right, Mode::Normal | Mode::Insert) => buffer.next_char(),
            (KeyCode::Up, Mode::Normal | Mode::Insert) => buffer.prev_row(),
            (KeyCode::Down, Mode::Normal | Mode::Insert) => buffer.next_row(),

            _ => continue,
        }

        let adjusted = view.adjust();
        view.render(&global_state, adjusted, false)?;
    }

    Ok(())
}
