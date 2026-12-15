use std::{fs, path::PathBuf};

use crate::{log, view::View};
use crate::error::Result;
use ropey::Rope;

impl View {
    pub fn load_file(&mut self) -> Result<()> {
        let Some(path) = self.get_path().cloned() else {
            return Ok(());
        };

        let buffer = self.get_buffer_mut();
        if !fs::exists(&path)? {
            fs::write(path, buffer.rope.to_string())?;
            return Ok(());
        }

        let contents = fs::read_to_string(path)?;
        buffer.rope = Rope::from(contents);

        buffer.lines_for_updating = (0..buffer.len()).map(|_| true).collect::<Vec<bool>>();
        buffer.cursor = usize::min(buffer.cursor, buffer.rope.len_chars());
        buffer.has_changed = true;

        Ok(())
    }

    pub fn write(&self) -> Result<()> {
        if let Some(path) = self.get_path() {
            let buffer = self.get_buffer().to_string();
            fs::write(path, buffer)?;
        } else {
            log!("WARNING: Cannot Write Unattached Buffer");
        }

        Ok(())
    }

    pub fn adjust(&mut self) -> bool {
        let view_box = self.get_view_box_mut();

        view_box
            .cached_render_info
            .is_some_and(|render_info| view_box.adjust(render_info.height, render_info.width))
    }

    pub fn set_path(&mut self, path: Option<PathBuf>) {
        self.get_view_box_mut().set_path(path);
    }

    pub fn get_path(&self) -> Option<&PathBuf> {
        self.get_view_box().path()
    }
}
