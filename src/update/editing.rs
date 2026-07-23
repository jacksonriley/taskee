use crossterm::event::{KeyCode, KeyModifiers};

use crate::{App, Editing, EditingFocus, Mode, Task, update::KeyBinding};

fn unwrap_editing<'a, 'b>(app: &'a mut App<'b>) -> &'a mut Editing<'b> {
    match &mut app.mode {
        &mut Mode::Editing(ref mut editing) => editing,
        _ => unreachable!(),
    }
}

pub static EDITING_BINDINGS: &[KeyBinding] = &[
    KeyBinding {
        matches: |ke| ke.code == KeyCode::Enter && (ke.modifiers & KeyModifiers::ALT).bits() != 0,
        update: |app, _| {
            let editing = match &mut app.mode {
                &mut Mode::Editing(ref mut editing) => editing,
                _ => unreachable!(),
            };
            match editing.focus {
                EditingFocus::Title => {} // Don't allow multi-line titles
                EditingFocus::Description => editing.description.insert_newline(),
            }
            Ok(())
        },
        description: Some(["Newline", "<Alt+Enter>"]),
    },
    KeyBinding {
        matches: |ke| ke.code == KeyCode::Enter,
        update: |app, _| {
            let editing = match &mut app.mode {
                &mut Mode::Editing(ref mut editing) => editing,
                _ => unreachable!(),
            };
            let (title, description, task_idx) = (
                editing.title.clone(),
                editing.description.clone(),
                editing.task_idx,
            );
            let title = title.into_lines().into_iter().next().unwrap();
            // Reject a blank title: an empty task renders as an unselectable-looking row, so stay in editing
            // mode instead.
            if title.trim().is_empty() {
                return Ok(());
            }
            app.save_edits(title, description.into_lines(), task_idx);
            Ok(())
        },
        description: Some(["Save", "<Enter>"]),
    },
    KeyBinding {
        matches: |ke| ke.code == KeyCode::Tab,
        update: |app, _| {
            unwrap_editing(app).focus = EditingFocus::Description;
            Ok(())
        },
        description: Some(["Switch focus", "<Tab/ShiftTab>"]),
    },
    KeyBinding {
        matches: |ke| ke.code == KeyCode::BackTab,
        update: |app, _| {
            unwrap_editing(app).focus = EditingFocus::Title;
            Ok(())
        },
        description: None, // Done above in Tab's description
    },
    KeyBinding {
        matches: |ke| ke.code == KeyCode::Esc,
        update: |app, _| {
            app.mode = Mode::Main;
            Ok(())
        },
        description: Some(["Quit", "<Esc>"]),
    },
    // Anything else, forward to the relevant textarea
    KeyBinding {
        matches: |_| true,
        update: |app, key_event| {
            let editing = unwrap_editing(app);
            let to_edit = match editing.focus {
                EditingFocus::Title => &mut editing.title,
                EditingFocus::Description => &mut editing.description,
            };
            to_edit.input(key_event);
            Ok(())
        },
        description: None,
    },
];

impl<'a> App<'a> {
    fn save_edits(&mut self, title: String, description: Vec<String>, task_idx: Option<usize>) {
        let new_task = Task { title, description };
        match task_idx {
            None => self.state.saved_state.tasks.push(new_task),
            Some(idx) => {
                *self
                    .state
                    .saved_state
                    .tasks
                    .get_mut(idx)
                    .expect("Shouldn't be given an invalid idx") = new_task
            }
        }

        self.mode = Mode::Main;
    }
}
