use ratatui::layout::{Constraint, Layout};
use ratatui::style::Modifier;
use ratatui::text::Span;
use ratatui::{
    Frame,
    style::{Style, Stylize},
    symbols::border,
    text::Line,
    widgets::{Block, List, ListItem},
};

use crate::{App, EditingFocus, Mode, update};

impl<'a> App<'a> {
    pub(crate) fn draw(&mut self, frame: &mut Frame) {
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
                        description_block =
                            description_block.border_style(Style::new().light_blue());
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

    pub(crate) fn get_instructions(&self) -> Line<'static> {
        let bindings = match self.mode {
            Mode::Main => update::main::MAIN_BINDINGS,
            Mode::Editing(_) => update::editing::EDITING_BINDINGS,
        };

        let mut spans: Vec<Span<'static>> = vec![];
        spans.push(" ".into());
        for binding in bindings {
            if let Some([desc, keybinding]) = binding.description {
                spans.push(desc.into());
                spans.push(" ".into());
                spans.push(keybinding.blue().bold());
                spans.push(" | ".into());
            }
        }
        spans.pop(); // Remove last ' | '
        spans.push(" ".into());

        Line::from(spans)
    }
}
