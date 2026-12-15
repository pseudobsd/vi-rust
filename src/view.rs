use crate::{
    buffer::Buffer,
    global_state::GlobalState,
    mode::Mode,
    status_bar::StatusBar,
    view_box::ViewBox,
    view_node::{
        ViewNode::{self},
        ViewNodePath,
    },
};
use crate::error::Result;
use crossterm::{
    cursor::{MoveTo, MoveToColumn, MoveToRow, SetCursorStyle, Show},
    execute, queue,
    style::{Color, Print, ResetColor, SetForegroundColor},
    terminal::{
        Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode,
    },
};
use std::{
    io::{Write, stdout},
    path::PathBuf,
    ptr,
};

/// Represents the entire view of the editor in the terminal
#[allow(clippy::struct_field_names, reason = "upstream naming")]
pub struct View {
    view_tree: Box<ViewNode>,
    current_view_node: ViewNodePath,
    width: u16,
    height: u16,
}

impl View {
    pub fn new(cols: u16, rows: u16) -> Self {
        let boxed = Box::new(ViewNode::Leaf(Box::new(ViewBox::new())));

        Self {
            view_tree: boxed,
            current_view_node: vec![],
            width: cols, // Don't subtract one because each viewbox handles line nums separately
            height: rows - 1,
        }
    }

    #[allow(
        clippy::needless_pass_by_ref_mut,
        reason = "&mut self marks the exclusive access the pointer cast below relies on"
    )]
    pub fn get_buffer_mut(&mut self) -> &mut Buffer {
        // We originally had a mutable reference
        // But `Self::get_view_box` returns an immutable reference
        // So we just cast back to get our original reference
        // This should be perfectly safe
        let view_box = ptr::from_ref(self.get_view_box());
        let view_box_mut = unsafe { view_box.cast_mut().as_mut() }
            .expect("pointer derived from a reference is non-null");

        &mut view_box_mut.buffer
    }

    pub fn get_buffer(&self) -> &Buffer {
        &self.get_view_box().buffer
    }

    #[allow(
        clippy::needless_pass_by_ref_mut,
        reason = "&mut self marks the exclusive access the pointer cast below relies on"
    )]
    pub fn get_view_box_mut(&mut self) -> &mut ViewBox {
        let view_box = ptr::from_ref(self.get_view_box()).cast_mut();

        unsafe {
            view_box
                .as_mut()
                .expect("pointer derived from a reference is non-null")
        }
    }

    pub fn get_view_box(&self) -> &ViewBox {
        self.view_tree
            .evaluate_view_box_path(&self.current_view_node)
            .expect("current view node path is valid")
    }

    pub fn get_view_node(&self) -> &ViewNode {
        self.view_tree
            .evaluate_view_node_path(&self.current_view_node)
            .expect("current view node path is valid")
    }

    pub fn normal_unattached_status(chained: &[char], count: u32, register: char) -> String {
        let info_str = "-- Unattached Buffer -- ".to_string();

        let count_str = if count == 1 {
            String::new()
        } else {
            count.to_string()
        };
        let reg_str = if register == '\"' {
            String::new()
        } else {
            format!("\"{register}")
        };
        let chained_str = chained.iter().collect::<String>();

        format!("{info_str}{count_str}{reg_str}{chained_str}")
    }

    pub fn normal_attached_status(
        &self,
        path: &PathBuf,
        chained: &[char],
        count: u32,
        register: char,
    ) -> Result<String> {
        let info_str = "Editing File: ".to_string();
        let file_size = std::fs::read(path)?.len().to_string();
        let path = path.to_string_lossy();

        let count_str = if count == 1 {
            String::new()
        } else {
            count.to_string()
        };

        let reg_str = if register == '\"' {
            String::new()
        } else {
            format!("\"{register}")
        };
        let chained_str = chained.iter().collect::<String>();

        let status_bar_width: usize = info_str.len()
            + path.len()
            + 2
            + 3
            + 1
            + file_size.len()
            + reg_str.len()
            + count_str.len()
            + chained_str.len();

        if status_bar_width > self.width as usize {
            // TODO Maybe add more breakpoints???
            let abridged_size = info_str.len() + path.len() + 2 + 3 + 1 + file_size.len();
            if abridged_size > self.width as usize {
                return Ok(String::new());
            }

            return Ok(format!("{info_str}\"{path}\" {file_size}b"));
        }

        let middle_buffer = (0..(self.width as usize)
                    - info_str.len()
                    - path.len()
                    - 2 // For the 2 quotations
                    - 3 // For the 3 spaces
                    - 1 // For 'b'
                    - file_size.len()
                    - reg_str.len()
                    - count_str.len()
                    - chained_str.len())
            .map(|_| ' ')
            .collect::<String>();

        Ok(format!(
            "{info_str}\"{path}\" {file_size}b {reg_str}{count_str} {chained_str}{middle_buffer}",
        ))
    }

    pub fn status_message(
        &self,
        status_bar: &StatusBar,
        mode: &Mode,
        chained: &[char],
        count: u32,
        register: char,
    ) -> Result<String> {
        let status_message = match (mode, self.get_path()) {
            (Mode::Meta | Mode::Search, _) => status_bar.buffer(),
            (Mode::Normal, Some(path)) => {
                self.normal_attached_status(path, chained, count, register)?
            }

            (Mode::Normal, None) => Self::normal_unattached_status(chained, count, register),
            (Mode::Insert, _) => "-- INSERT --".into(),
            (Mode::Visual, _) => "-- VISUAL --".into(),
        };

        Ok(status_message)
    }

    pub fn render(
        &mut self,
        global_state: &GlobalState,
        adjusted: bool,
        resized: bool,
    ) -> Result<()> {
        let register = global_state.register_handler.get_curr_reg();

        self.view_tree
            .render_view_node(0, 0, self.height, self.width, adjusted, resized)?;

        let mut stdout = stdout().lock();

        let status_message = self.status_message(
            &global_state.status_bar,
            &global_state.mode,
            &global_state.chained,
            global_state.count,
            register,
        )?;

        queue!(
            stdout,
            SetForegroundColor(Color::White),
            MoveTo(0, self.height + 1),
            Clear(ClearType::CurrentLine),
            Print(status_message)
        )?;

        // TODO Figure out what was going on here
        let (new_col, new_row) = if matches!(global_state.mode, Mode::Meta | Mode::Search) {
            (global_state.status_bar.idx(), self.height + 1)
        } else {
            let view_box = &self.get_view_box();
            view_box.cursor_position(
                view_box
                    .cached_render_info
                    .expect("render info is set once the view box has been rendered"),
            )
        };
        queue!(stdout, MoveToColumn(new_col), MoveToRow(new_row), Show)?;

        stdout.flush()?;
        Ok(())
    }

    pub const fn resize(&mut self, cols: u16, rows: u16) {
        self.width = cols;
        self.height = rows;
    }
}

// `ViewBox` Manipulation Methods
// impl View {
//     /// # Returns
//     ///
//     /// The position (in `self.boxes`) of one `view_box` down, if it exists
//     pub fn path_to_view_box_down(&mut self) -> Option<usize> {
//         let view_box = self.get_view_box();
//
//         let (x, y) = view_box.get_lower_left();
//         let predicate = |view_box: &ViewBox| -> bool { view_box.x == x && view_box.y == y };
//
//         self.position_of_box(predicate)
//     }
//
//     pub fn position_view_box_up(&mut self) -> Option<usize> {
//         let view_box = self.get_view_box();
//
//         let (x, y) = (view_box.x, view_box.y);
//         let predicate =
//             |view_box: &ViewBox| -> bool { view_box.x == x && view_box.y + view_box.height == y };
//
//         self.position_of_box(predicate)
//     }
//
//     pub fn position_view_box_left(&mut self) -> Option<usize> {
//         let view_box = self.get_view_box();
//
//         let (x, y) = (view_box.x, view_box.y);
//         let predicate =
//             |view_box: &ViewBox| -> bool { view_box.y == y && view_box.x + view_box.width == x };
//
//         self.position_of_box(predicate)
//     }
//
//     pub fn position_view_box_right(&mut self) -> Option<usize> {
//         let view_box = self.get_view_box();
//
//         let (x, y) = view_box.get_upper_right();
//         let predicate = |view_box: &ViewBox| -> bool { view_box.y == y && view_box.x == x };
//
//         self.position_of_box(predicate)
//     }
//

impl View {
    #[allow(
        clippy::unused_self,
        reason = "bound as a ViewCommand fn pointer taking &mut View"
    )]
    pub const fn delete_curr_view_box(&mut self) {}

    #[allow(
        clippy::needless_pass_by_ref_mut,
        reason = "&mut self marks the exclusive access the pointer writes below rely on"
    )]
    fn split_view_box_generic(
        &mut self,
        generator: impl FnOnce(Box<ViewNode>, Box<ViewNode>) -> ViewNode,
    ) -> &mut ViewBox {
        let current: &ViewNode = self.get_view_node();

        let current_leaf_ptr = ptr::from_ref(current).cast_mut();
        let new_current_leaf_allocation: Box<ViewNode> =
            // Read the value without deep copying 
            Box::new(unsafe { current_leaf_ptr.read() });

        let blank_view_box = Box::new(ViewBox::new());
        let blank_view_box_ptr = ptr::from_ref(blank_view_box.as_ref());
        let blank_leaf = Box::new(ViewNode::Leaf(blank_view_box));

        let new_parent: ViewNode = generator(new_current_leaf_allocation, blank_leaf);

        unsafe {
            current_leaf_ptr.write(new_parent);

            blank_view_box_ptr
                .cast_mut()
                .as_mut()
                .expect("pointer derived from a reference is non-null")
        }
    }

    /// Splits the current view box (a leaf) into two vertical stacked sibilings.
    /// The previous leaf is guaranteed to be the top view box.
    /// A reference to the new bottom leaf is returned.
    pub fn split_view_box_vertical(&mut self) -> &mut ViewBox {
        let generator = |old_leaf, blank_leaf| ViewNode::SplitVertical {
            top: old_leaf,
            bottom: blank_leaf,
        };

        self.split_view_box_generic(generator)
    }

    pub fn split_view_box_horizontal(&mut self) -> &mut ViewBox {
        let generator = |old_leaf, blank_leaf| ViewNode::SplitHorizontal {
            left: old_leaf,
            right: blank_leaf,
        };

        self.split_view_box_generic(generator)
    }

    // pub fn get_sibiling_ptr(&self) -> Option<*const ViewNode> {
    //     self.parent_view_node
    // }

    #[allow(clippy::needless_pass_by_ref_mut, reason = "upstream signature")]
    pub fn get_sibling(&mut self) -> Option<&ViewNode> {
        let path_len = self.current_view_node.len();

        let direction = self.current_view_node.last().cloned()?;

        let mut sibiling_path = self.current_view_node.clone();
        sibiling_path[path_len - 1] = direction.other();

        self.view_tree.evaluate_view_node_path(&sibiling_path)
    }
}

// fn search_view_boxes_where_rec(
//     view_node: &ViewNode,
//     predicate: impl Fn(&ViewBox) -> bool,
// ) -> Option<&ViewNode> {
//     match view_node {
//         ViewNode::Leaf(b) => {
//             if predicate(b) {
//                 return Some(&view_node);
//             }
//
//             None
//         }
//
//         ViewNode::SplitVertical { top, bottom } => {
//             let result = search_view_boxes_where_rec(top, &predicate);
//             if result.is_some() {
//                 return result;
//             }
//
//             let result = search_view_boxes_where_rec(bottom, predicate);
//             if result.is_some() {
//                 return result;
//             }
//
//             return None;
//         }
//         ViewNode::SplitHorizontal { left, right } => {
//             let result = search_view_boxes_where_rec(left, &predicate);
//             if result.is_some() {
//                 return result;
//             }
//
//             let result = search_view_boxes_where_rec(right, predicate);
//             if result.is_some() {
//                 return result;
//             }
//
//             return None;
//         }
//     }
// }

pub fn cleanup() -> Result<()> {
    disable_raw_mode()?;
    execute!(
        stdout(),
        ResetColor,
        Clear(ClearType::All),
        SetCursorStyle::SteadyBlock,
        LeaveAlternateScreen
    )?;

    Ok(())
}

pub fn terminal_setup(rows: u16, cols: u16) -> Result<()> {
    let mut stdout = stdout().lock();

    execute!(
        stdout,
        EnterAlternateScreen,
        Clear(ClearType::All),
        MoveToRow(0),
        SetForegroundColor(Color::Blue),
    )?;

    // Fill entire screen with spaces with the background color
    for row in 0..rows {
        execute!(stdout, MoveTo(0, row), Print(" ".repeat(cols as usize)))?;
    }
    execute!(stdout, MoveTo(0, 0))?;
    for row in 0..rows {
        execute!(stdout, MoveTo(0, row), Print(" ".repeat(cols as usize)))?;
    }
    execute!(stdout, MoveTo(0, 0))?;
    enable_raw_mode()?;

    Ok(())
}
