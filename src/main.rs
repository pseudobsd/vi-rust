use crate::{
    action::enumerate_normal_chars,
    buffer::Buffer,
    cli::Cli,
    commands::{
        Command as Cmd, append, cut, first_row, indent, insert, insert_new_line,
        insert_new_line_above, last_row, paste, replace, set_curr_register, undo, unindent,
    },
    global_state::GlobalState,
    logging::{setup_logging_and_data, write_data},
    motion::Motion,
    operator::{Operator, change, delete, yank},
    program_loop::program_loop,
    text_object::{
        TextObject, curly_braces, grav, parentheses, quotations, single_quotations, square_braces,
    },
    view::{View, cleanup, terminal_setup},
    view_command::{ViewCommand, center_viewbox_on_cursor},
};
use crate::error::Result;
// PS5: link psshd's runtime (std glue, emulated-PTY shim); see Cargo.toml.
#[cfg(target_vendor = "sie")]
use psshd as _;
use crossterm::terminal::size;
use std::sync::{LazyLock, OnceLock};

#[macro_use]
mod utility;
mod action;
mod buffer;
mod cli;
mod commands;
mod count;
mod error;
mod file_io;
mod global_state;
#[macro_use]
mod logging;
mod meta_command;
mod mode;
mod motion;
mod operator;
mod panic_hook;
mod program_loop;
mod register;
mod status_bar;
mod text_object;
mod tutorial;
mod undo;
mod view;
mod view_box;
mod view_command;
mod view_node;

pub static DEBUG: OnceLock<bool> = OnceLock::new();

pub static VIEW_COMMANDS: [ViewCommand; 2] = [
    ViewCommand::new("zz", center_viewbox_on_cursor),
    // View Box related
    // ViewCommand::new("zd", move_down_one_view_box),
    // ViewCommand::new("zu", move_up_one_view_box),
    // ViewCommand::new("zl", move_left_one_view_box),
    // ViewCommand::new("zr", move_right_one_view_box),
    ViewCommand::new("zx", View::delete_curr_view_box),
    // ViewCommand::new("zv", split_curr_view_box_vertical),
    // ViewCommand::new("zh", split_curr_view_box_horizontal),
];

pub static COMMANDS: [Cmd; 13] = [
    // Insert
    Cmd::new("i", insert),
    Cmd::new("a", append),
    Cmd::new("o", insert_new_line),
    Cmd::new("O", insert_new_line_above),
    // Single character edit
    Cmd::new("x", cut),
    Cmd::new("r", replace),
    // File Traversal
    Cmd::new("G", last_row),
    Cmd::new("gg", first_row),
    // Misc
    Cmd::new("u", undo),
    Cmd::new("p", paste),
    Cmd::new("\"", set_curr_register),
    Cmd::new(">", indent),
    Cmd::new("<", unindent),
];

pub static OPERATORS: [Operator; 3] = [
    Operator::new('d', delete),
    Operator::new('y', yank),
    Operator::new('c', change),
];

pub static MOTIONS: [Motion; 15] = [
    // HJKL
    Motion::inclusive('h', Buffer::prev_char),
    Motion::inclusive('j', Buffer::next_row),
    Motion::inclusive('k', Buffer::prev_row),
    Motion::inclusive('l', Buffer::next_char),
    // Word operators
    Motion::exclusive('w', Buffer::word),
    Motion::exclusive('b', Buffer::back),
    Motion::inclusive('e', Buffer::end_of_word),
    // Line operators
    Motion::inclusive('$', Buffer::end_of_line),
    Motion::inclusive('_', Buffer::beginning_of_line),
    // Finding operators
    Motion::inclusive('f', Buffer::find),
    Motion::inclusive('F', Buffer::find_back),
    Motion::inclusive('t', Buffer::find_until),
    // Paragraph operators
    Motion::inclusive('%', Buffer::next_corresponding_bracket),
    Motion::inclusive('}', Buffer::next_empty_line),
    Motion::inclusive('{', Buffer::prev_empty_line),
];

pub static TEXT_OBJECTS: [TextObject; 12] = [
    // Parentheses
    TextObject::new("(", parentheses),
    TextObject::new(")", parentheses),
    TextObject::new("p", parentheses),
    // Curly Braces
    TextObject::new("{", curly_braces),
    TextObject::new("}", curly_braces),
    TextObject::new("c", curly_braces),
    // Square Braces
    TextObject::new("[", square_braces),
    TextObject::new("]", square_braces),
    TextObject::new("s", square_braces),
    // Quatations
    TextObject::new("\"", quotations),
    TextObject::new("\'", single_quotations),
    TextObject::new("`", grav),
];

pub static ALL_NORMAL_CHARS: LazyLock<Vec<char>> = LazyLock::new(enumerate_normal_chars);

/// # Errors
/// Returns an error when the command line, the log setup, the terminal or the file I/O fails.
pub fn main() -> Result<()> {
    let (cli, path) = Cli::parse_path()?;
    if let Err(_b) = DEBUG.set(cli.debug) {
        return Err("Failed to set DEBUG variable".into());
    }

    let (cols, rows) = size()?;
    terminal_setup(rows, cols)?;

    panic_hook::add_panic_hook(&cleanup);

    let data = setup_logging_and_data()?;
    // Used for not putting excluded chars in the chain

    let mut view = View::new(cols, rows);
    let mut global_state = GlobalState::new();

    if !data.has_opened && path.is_none() {
        view.get_view_box_mut()
            .write_welcome_screen(&mut global_state.undo_tree);
        write_data(&"has_opened", &"true");
    }

    view.set_path(path);
    view.load_file()?;

    view.render(&global_state, false, false)?;

    program_loop(global_state, view)?;

    cleanup()
}
