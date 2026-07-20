use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Modifier;
use ratatui::{
    DefaultTerminal, Frame,
    style::{Style, Stylize},
    symbols::border,
    text::Line,
    widgets::{Block, List, ListItem, ListState},
};
use ratatui_textarea::TextArea;
use serde::{Deserialize, Serialize};

const SAVEFILE: &str = "/persist/.taski.json";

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
    pub fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        while !self.exit {
            terminal.draw(|frame| self.draw(frame))?;
            self.update()?;
        }
        Ok(())
    }

    fn draw(&mut self, frame: &mut Frame) {
        let title = Line::from(" Taski ".bold());
        let instructions = self.get_instructions();
        let block = Block::bordered()
            .title(title.centered())
            .title_bottom(instructions.centered())
            .border_set(border::THICK);

        match &mut self.mode {
            Mode::Main => {
                let list = List::new(
                    self.state
                        .saved_state
                        .tasks
                        .iter()
                        .map(|t| ListItem::from(Line::from(t.title.clone()).left_aligned())),
                )
                .block(block)
                .highlight_style(Style::new().red().italic());

                // If nothing selected, select the first element.
                if self.state.list_state.selected().is_none() {
                    self.state.list_state.select_first();
                }

                frame.render_stateful_widget(list, frame.area(), &mut self.state.list_state);
            }
            Mode::Editing(editing) => {
                frame.render_widget(block, frame.area());
                let layout = Layout::vertical([
                    Constraint::Length(3), // The title box, which is always one line. 1 + 1 + 1 to account for the block
                    Constraint::Length(1), // Padding
                    Constraint::Percentage(100), // The description box which expands to fill the area
                ])
                .margin(1);
                let [up, _padding, down] = layout.areas(frame.area());

                let mut title_block =
                    Block::bordered().title(Line::from("Title".bold()).centered());
                let mut description_block =
                    Block::bordered().title(Line::from("Description".bold()).centered());

                // Set textarea styles
                match editing.focus {
                    EditingFocus::Title => {
                        editing
                            .title
                            .set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
                        editing.description.set_cursor_style(Style::default());
                        title_block = title_block.border_style(Style::new().light_blue());
                    }
                    EditingFocus::Description => {
                        editing
                            .description
                            .set_cursor_style(Style::default().add_modifier(Modifier::REVERSED));
                        editing.title.set_cursor_style(Style::default());
                        description_block = description_block.border_style(Style::new().light_blue());
                    }
                }
                editing.title.set_cursor_line_style(Style::default());
                editing.description.set_cursor_line_style(Style::default());
                editing.title.set_block(title_block);
                editing.description.set_block(description_block);

                frame.render_widget(&editing.title, up);
                frame.render_widget(&editing.description, down);
            }
        }
    }

    fn update(&mut self) -> io::Result<()> {
        match event::read()? {
            // it's important to check that the event is a key press event as
            // crossterm also emits key release and repeat events on Windows.
            Event::Key(key_event) if key_event.kind == KeyEventKind::Press => {
                self.handle_key_event(key_event)?
            }
            _ => {}
        };
        Ok(())
    }

    fn handle_key_event(&mut self, key_event: KeyEvent) -> io::Result<()> {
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

    fn exit(&mut self) -> io::Result<()> {
        self.exit = true;
        // Save saved_state
        let mut f = std::fs::File::create(SAVEFILE)?;
        f.write_all(serde_json::to_string_pretty(&self.state.saved_state)?.as_bytes())?;
        Ok(())
    }

    fn get_instructions(&self) -> Line<'static> {
        match self.mode {
            Mode::Main => Line::from(vec![
                " Add task ".into(),
                "<O>".blue().bold(),
                " Quit and save ".into(),
                "<Esc/Q> ".blue().bold(),
            ]),
            Mode::Editing(_) => Line::from(vec![
                " Move between input fields ".into(),
                "<(Shift) Tab>".blue().bold(),
                " Newline ".into(),
                "<Alt+Enter> ".blue().bold(),
                " Save ".into(),
                "<Enter> ".blue().bold(),
                " Quit ".into(),
                "<Esc> ".blue().bold(),
            ]),
        }
    }
}

fn main() -> io::Result<()> {
    let saved_state = match std::fs::read_to_string(SAVEFILE) {
        Ok(s) => serde_json::from_str(&s).expect("Should be valid JSON"),
        Err(_) => SavedState::default(),
    };

    ratatui::run(|terminal| App::from_saved_state(saved_state).run(terminal))
}
