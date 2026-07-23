use std::io::Write;

use crossterm::event::KeyCode;
use ratatui_textarea::TextArea;

use crate::{App, Editing, EditingFocus, Mode, savefile, update::KeyBinding};
use anyhow::{Context, Result};

pub static MAIN_BINDINGS: &[KeyBinding] = &[
    KeyBinding {
        matches: |kc| matches!(kc.code, KeyCode::Char('q') | KeyCode::Esc),
        update: |app, _| app.exit(),
        description: Some(["Quit and save", "<Esc/Q>"]),
    },
    KeyBinding {
        matches: |kc| matches!(kc.code, KeyCode::Char('o')),
        update: |app, _| {
            app.mode = Mode::Editing(Editing::default());
            Ok(())
        },
        description: Some(["Add task", "<O>"]),
    },
    KeyBinding {
        matches: |kc| matches!(kc.code, KeyCode::Char('k') | KeyCode::Up),
        update: |app, _| {
            app.state.list_state.scroll_up_by(1);
            Ok(())
        },
        description: Some(["Scroll up", "<K>"]),
    },
    KeyBinding {
        matches: |kc| matches!(kc.code, KeyCode::Char('j') | KeyCode::Down),
        update: |app, _| {
            app.state.list_state.scroll_down_by(1);
            Ok(())
        },
        description: Some(["Scroll down", "<J>"]),
    },
    KeyBinding {
        matches: |kc| matches!(kc.code, KeyCode::Char('i')),
        update: |app, _| {
            // Get currently selected item
            let current_task_idx = app.state.list_state.selected();
            // Seed editing text if possible
            let editing_state = current_task_idx.map_or_else(Editing::default, |idx| {
                let current_task = app
                    .state
                    .saved_state
                    .tasks
                    .get(idx)
                    .expect("Tried to get idx we were given from `list_state.selected()`");
                Editing {
                    title: TextArea::new(vec![current_task.title.clone()]),
                    description: TextArea::new(current_task.description.clone()),
                    focus: EditingFocus::Title,
                    task_idx: Some(idx),
                }
            });
            app.mode = Mode::Editing(editing_state);
            Ok(())
        },
        description: Some(["Edit task", "<I>"]),
    },
];

impl<'a> App<'a> {
    fn exit(&mut self) -> Result<()> {
        self.exit = true;

        // Save saved_state
        let savefile = savefile()?;
        let mut f = std::fs::File::create(&savefile)
            .with_context(|| format!("Failed to create {savefile:?}"))?;
        f.write_all(
            serde_json::to_string_pretty(&self.state.saved_state)
                .with_context(|| format!("Failed to serialise {:#?}", self.state.saved_state))?
                .as_bytes(),
        )
        .with_context(|| format!("Failed to write to {savefile:?}"))?;
        Ok(())
    }
}
