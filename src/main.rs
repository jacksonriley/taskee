use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use crossterm::event::{self, Event, KeyEvent, KeyEventKind};
use ratatui::{DefaultTerminal, widgets::ListState};
use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

mod ui;
mod update;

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

    fn handle_key_event(&mut self, key_event: KeyEvent) -> Result<()> {
        let bindings = match self.mode {
            Mode::Main => update::main::MAIN_BINDINGS,
            Mode::Editing(_) => update::editing::EDITING_BINDINGS,
        };
        if let Some(matched_keybinding) = bindings.iter().find(|kb| (kb.matches)(key_event)) {
            (matched_keybinding.update)(self, key_event)?;
        }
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
