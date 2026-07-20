use std::{collections::HashMap, io::Write, path::PathBuf};

use anyhow::{Context, Result, bail};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::{DefaultTerminal, text::Span, widgets::ListState};
use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

mod ui;

fn savefile() -> Result<PathBuf> {
    let name = ".taski.json";
    let mut dir = match (std::env::home_dir(), std::env::current_dir()) {
        (Some(home_dir), _) => home_dir,
        (None, Ok(cwd)) => cwd,
        (None, Err(_)) => bail!("No home dir, and can't find current dir!"),
    };

    dir.push(name);
    Ok(dir)
}

trait KeyHandler {
    fn matches(code: &KeyCode) -> bool;
    fn description() -> &'static str;
    fn key() -> &'static str;
    fn handle(app: &mut App) -> Result<()>;
}

struct QuitHandler;

impl KeyHandler for QuitHandler {
    fn description() -> &'static str {
        "Does some quitting"
    }

    fn key() -> &'static str {
        "<Q>"
    }

    fn handle(state: &mut State) -> Result<()> {
        app.exit()
    }

    fn matches(code: &KeyCode) -> bool {
        matches!(code, KeyCode::Char('q'))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Task {
    title: String,
    description: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SavedState {
    tasks: Vec<Task>,
}

#[derive(Debug, Default)]
pub struct State {
    saved_state: SavedState,
    list_state: ListState,
}

#[derive(Debug, Default)]
pub enum EditingFocus {
    #[default]
    Title,
    Description,
}

#[derive(Debug, Default)]
pub struct Editing<'a> {
    title: TextArea<'a>,
    description: TextArea<'a>,
    focus: EditingFocus,
    // Optionally, the index of the Task Vec which is being edited
    task_idx: Option<usize>,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Default)]
pub enum Mode<'a> {
    #[default]
    Main,
    Editing(Editing<'a>),
}

#[derive(Debug, Default)]
pub struct App<'a> {
    state: State,
    mode: Mode<'a>,
    exit: bool,
}

fn create_textarea<'a>(lines: Vec<String>) -> TextArea<'a> {
    TextArea::new(lines)
}

impl<'a> App<'a> {
    pub fn from_saved_state(saved_state: SavedState) -> Self {
        let mut ret = Self::default();
        ret.state.saved_state = saved_state;
        ret
    }

    /// runs the application's main loop until the user quits
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> Result<()> {
        while !self.exit {
            terminal
                .draw(|frame| self.draw(frame))
                .context("Failed to draw to terminal")?;
            self.update()?;
        }
        Ok(())
    }

    fn update(&mut self) -> Result<()> {
        match event::read().context("Failed to read event")? {
            // it's important to check that the event is a key press event as
            // crossterm also emits key release and repeat events on Windows.
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => self
                .handle_key_event(key_event)
                .with_context(|| format!("Failed to handle key event {key_event:?}"))?,
            _ => {}
        };
        Ok(())
    }

    fn handlers(&self) -> HashMap<KeyCode, Box<dyn Fn(&mut Self) -> Result<()>>> {
        let foo: Box<dyn Fn(&mut Self) -> Result<()>> = Box::new(|_| Ok(()));
        let main_handlers: HashMap<KeyCode, Box<dyn Fn(&mut Self) -> Result<()>>> =
            HashMap::from([
                (KeyCode::Char('q'), foo),
                (KeyCode::Esc, Box::new(|selfm: &mut Self| selfm.exit()) as _),
            ]);

        match &self.mode {
            Mode::Main => main_handlers,
            Mode::Editing(editing) => todo!(),
        }
    }

    fn handle_two(&mut self, key_event: KeyEvent) -> Result<()> {
        for (code, action) in self.handlers() {
            if key_event.code == code {
                return action(self);
            }
        }
        Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) -> Result<()> {
        match self.mode {
            Mode::Main => match key_event.code {
                KeyCode::Char('q') | KeyCode::Esc => self.exit()?,
                KeyCode::Char('o') => self.mode = Mode::Editing(Editing::default()),
                KeyCode::Char('i') => {
                    // Get currently selected item
                    let current_task_idx = self.state.list_state.selected();
                    // Seed editing text if possible
                    let editing_state = current_task_idx.map_or_else(Editing::default, |idx| {
                        let current_task =
                            self.state.saved_state.tasks.get(idx).expect(
                                "Tried to get idx we were given from `list_state.selected()`",
                            );
                        Editing {
                            title: create_textarea(vec![current_task.title.clone()]),
                            description: create_textarea(current_task.description.clone()),
                            focus: EditingFocus::Title,
                            task_idx: Some(idx),
                        }
                    });
                    self.mode = Mode::Editing(editing_state)
                }
                KeyCode::Char('k') | KeyCode::Up => self.state.list_state.scroll_up_by(1),
                KeyCode::Char('j') | KeyCode::Down => self.state.list_state.scroll_down_by(1),

                _ => {}
            },
            Mode::Editing(ref mut editing) => match key_event.code {
                KeyCode::Enter if (key_event.modifiers & KeyModifiers::ALT).bits() != 0 => {
                    match editing.focus {
                        EditingFocus::Title => {} // Don't allow multi-line titles
                        EditingFocus::Description => editing.description.insert_newline(),
                    }
                }
                KeyCode::Enter => {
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
                    self.save_edits(title, description.into_lines(), task_idx);
                }
                KeyCode::Tab => editing.focus = EditingFocus::Description,
                KeyCode::BackTab => editing.focus = EditingFocus::Title,
                KeyCode::Esc => self.mode = Mode::Main,
                _ => {
                    // Anything else, forward to the relevant textarea.
                    let to_edit = match editing.focus {
                        EditingFocus::Title => &mut editing.title,
                        EditingFocus::Description => &mut editing.description,
                    };
                    to_edit.input(key_event);
                }
            },
        }
        Ok(())
    }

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

fn main() -> Result<()> {
    let savefile = savefile()?;
    let saved_state = match std::fs::read_to_string(savefile) {
        Ok(s) => serde_json::from_str(&s).expect("Should be valid JSON"),
        Err(_) => SavedState::default(),
    };

    ratatui::run(|terminal| App::from_saved_state(saved_state).run(terminal))
}
