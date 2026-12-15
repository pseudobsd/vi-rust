use crate::buffer::Buffer;
use crate::error::Result;
use crossterm::{
    cursor::{Hide, MoveDown, MoveTo, MoveToColumn},
    queue,
    style::{Color, Print, SetForegroundColor},
};
use ropey::RopeSlice;
use std::{
    io::{StdoutLock, stdout},
    path::PathBuf,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderInfo {
    pub x: u16,
    pub y: u16,
    pub height: u16,
    pub width: u16,
}

pub struct ViewBox {
    // Components inherant to the view box
    pub buffer: Buffer,
    path: Option<PathBuf>,

    // The topmost row of the buffer being displayed (zero-indexed)
    pub top: usize,
    // The leftmost row of the buffer being displayed (zero-indexed)
    pub left: usize,

    pub cached_render_info: Option<RenderInfo>,
}

impl ViewBox {
    /// # Arguments
    /// - cols: the number of cols this view box has
    /// - rows: the number of rows this view box has
    /// - x: the x position of the upper right hand corner of this view box
    /// - y: the y position of the upper right hand corner of this view box
    pub fn new() -> Self {
        Self {
            buffer: Buffer::new(),
            path: None,

            top: 0,
            left: 0,

            cached_render_info: None,
        }
    }

    pub fn adjust(&mut self, height: u16, width: u16) -> bool {
        let col = self.buffer.get_col();
        let row = self.buffer.get_row();
        let mut adjusted = false;

        if self.top > row {
            self.top = row;
            adjusted = true;
        } else if self.top + height as usize <= row {
            self.top = row - height as usize + 1;
            adjusted = true;
        }

        // This doesn't take into account the gutter
        let left_padding = self.left_padding(height);

        if self.left > col {
            self.left = col;
            adjusted = true;
        } else if self.left + (width as usize) < col + left_padding {
            self.left = col + left_padding - width as usize;
            adjusted = true;
        }

        if adjusted {
            self.buffer.update_list_set(.., true);
        }

        adjusted
    }

    fn write_buffer(
        &self,
        stdout: &mut StdoutLock,
        left_padding: usize,
        render_info: RenderInfo,
    ) -> Result<()> {
        let RenderInfo {
            x,
            y,
            height,
            width,
        } = render_info;

        let lines = self
            .buffer
            .rope
            .lines()
            .zip(self.buffer.lines_for_updating.iter())
            .enumerate()
            .skip(self.top)
            .take(height.into());

        queue!(stdout, Hide, MoveTo(x, y))?;
        let mut padding_buffer = String::with_capacity(left_padding);

        let clear_str: String = (0..=width).map(|_| ' ').collect();

        // Taking the length to avoid having to clone all of lines
        // Since its used in the statement below
        let maybe_len_lines = u16::try_from(lines.len()).ok();

        self.print_lines_colorless(
            lines,
            stdout,
            &mut padding_buffer,
            left_padding,
            &clear_str,
            render_info,
        );

        // This is for clearing trailing lines that we missed
        if let Some(len_lines) = maybe_len_lines
            && len_lines < height
        {
            queue!(stdout, MoveTo(x, y + len_lines))?;

            (len_lines..height).for_each(|_| {
                queue!(stdout, Print(&clear_str), MoveDown(1), MoveToColumn(x))
                    .expect("Crossterm clearing trailing lines failed");
            });
        }

        Ok(())
    }

    fn print_lines_colorless<'b>(
        &self,
        lines: impl Iterator<Item = (usize, (RopeSlice<'b>, &'b bool))>,
        stdout: &mut StdoutLock,

        padding_buffer: &mut String,
        left_padding: usize,
        clear_str: &str,

        render_info: RenderInfo,
    ) {
        let RenderInfo { x, width, .. } = render_info;
        log!("\n");
        lines.for_each(|(line_num, (line, should_update))| {
            log!("{:?}", line);
            if !should_update {
                queue!(stdout, MoveDown(1)).expect("Crossterm MoveDown command failed");
                return;
            }

            Self::clear_line(clear_str, stdout);
            Self::print_padding(padding_buffer, left_padding, line_num, stdout, x);

            let line_len = Self::calculate_total_line_len(line);
            if line_len == 0 {
                queue!(stdout, MoveToColumn(x), MoveDown(1))
                    .expect("Crossterm padding buffer print failed");
                return;
            }

            let characters_to_print = self.last_col(left_padding, line_len, width);
            let line = self.slice_line(line, characters_to_print);

            queue!(
                stdout,
                SetForegroundColor(Color::Grey),
                Print(&line),
                MoveToColumn(x),
                MoveDown(1)
            )
            .expect("Crossterm print line command failed");
        });
    }

    fn clear_line(clear_str: &str, stdout: &mut StdoutLock) {
        queue!(stdout, Print(&clear_str)).expect("Could not print clear string");
    }

    fn print_padding(
        padding_buffer: &mut String,
        left_padding: usize,
        line_num: usize,
        stdout: &mut StdoutLock,
        x: u16,
    ) {
        let line_num = line_num.to_string();
        // `-1` for the last space character that gets pushed
        for _ in 0..left_padding - line_num.len() - 1 {
            padding_buffer.push(' ');
        }
        padding_buffer.push_str(&line_num);
        padding_buffer.push(' ');

        queue!(
            stdout,
            SetForegroundColor(Color::Grey),
            MoveToColumn(x),
            Print(padding_buffer.clone()),
        )
        .expect("Crossterm padding buffer print failed");
        padding_buffer.clear();
    }

    /// Calculates the number of characters in the line after removing the newline character
    fn calculate_total_line_len(line: RopeSlice) -> usize {
        let mut total_line_len = line.len_chars();
        if total_line_len > 0
            && let Some(c) = line.get_char(total_line_len - 1)
            && c == '\n'
        {
            total_line_len -= 1;
        }

        total_line_len
    }

    /// Returns the last column in the line that's being rendered to the screen
    const fn last_col(&self, left_padding: usize, line_len: usize, width: u16) -> usize {
        let max_len_of_line = width as usize - left_padding;
        if max_len_of_line > line_len {
            line_len
        } else {
            self.left + max_len_of_line
        }
    }

    fn slice_line(&self, line: RopeSlice, last_col: usize) -> String {
        // What was happening here was when we cropped the line
        // we also cropped the newline character at the
        // end, meaning that we never moved down to the next row!
        if self.left >= last_col {
            String::new()
        } else {
            line.slice(self.left..last_col)
                .to_string()
                .trim_matches('\n')
                .to_string()
        }
    }

    // TODO decide whether to have the caller pass in render info or to have them just modify
    // `self.render_info`
    //
    // I'm inclined toward the latter
    pub fn render(&mut self, render_info: RenderInfo, adjusted: bool, resized: bool) -> Result<()> {
        self.cached_render_info = Some(render_info);

        let mut stdout = stdout().lock();
        let left_padding = self.left_padding(render_info.height);
        log!("left:{:?}", left_padding);

        // TODO Figure out how to propogate that we've resizewe've resizewe've resized (eiwe've
        // resizewe've resized
        if self.buffer.has_changed || adjusted || resized {
            self.write_buffer(&mut stdout, left_padding, render_info)?;
        }

        Ok(())
    }

    pub fn left_padding(&self, height: u16) -> usize {
        // Line number length + 1
        (self.top + height as usize).to_string().len() + 1
    }

    /// # Returns
    /// The current cursor position on the absolute screen
    /// Given that the cursor is in the given view box
    pub fn cursor_position(&self, render_info: RenderInfo) -> (u16, u16) {
        let left_padding = self.left_padding(render_info.height);
        let buffer_col = self.buffer.get_col();
        let buffer_row = self.buffer.get_row();

        // NOTE
        // We can't be on a row number smaller than the top row being rendered
        // unless this function is called after the cursor has moved
        // but before `ViewBox::adjust` has been called
        //
        // Of course, the difference between the buffer row and the top row
        // can't be greater than the size of the screen, which for all screens
        // I know about, should be fewer rows tall than `u16::MAX`
        let absolute_row = render_info.y + u16::try_from(buffer_row - self.top).unwrap_or(0);
        let absolute_col = render_info.x
            + u16::min(
                u16::try_from(buffer_col - self.left + left_padding).unwrap_or(0),
                render_info.width,
            );
        (absolute_col, absolute_row)
    }

    pub fn set_path(&mut self, path: Option<PathBuf>) {
        self.path = path;
    }

    pub const fn path(&self) -> Option<&PathBuf> {
        self.path.as_ref()
    }
}

impl PartialEq for ViewBox {
    fn eq(&self, other: &Self) -> bool {
        self.top == other.top
            && self.left == other.left
            && self.cached_render_info == other.cached_render_info
            && self.path == other.path
            && self.buffer == other.buffer
    }
}
