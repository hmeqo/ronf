use std::io;

use crossterm::{
    ExecutableCommand,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};

/// RAII terminal session: whichever steps were entered are undone on drop,
/// including when the constructor fails after enabling raw mode.
pub struct TerminalSession {
    raw: bool,
    alternate: bool,
}

impl TerminalSession {
    pub fn enter() -> io::Result<Self> {
        let mut session = Self {
            raw: false,
            alternate: false,
        };
        enable_raw_mode()?;
        session.raw = true;
        io::stdout().execute(EnterAlternateScreen)?;
        session.alternate = true;
        Ok(session)
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        if self.alternate {
            let _ = io::stdout().execute(LeaveAlternateScreen);
        }
        if self.raw {
            let _ = disable_raw_mode();
        }
    }
}
