use crossterm::event::KeyEvent;

use crate::App;
use anyhow::Result;

pub mod editing;
pub mod main;

pub struct KeyBinding {
    /// Whether this key event should be matched given the current mode
    pub matches: fn(KeyEvent) -> bool,
    /// Update App given the key event
    pub update: fn(&mut App, KeyEvent) -> Result<()>,
    /// An optional description for bottom help text
    pub description: Option<[&'static str; 2]>,
}
