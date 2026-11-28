#[derive(Debug, Clone)]
pub struct CommandOutput {
    pub lines: Vec<String>,
    pub exit: u8,
}

impl CommandOutput {
    pub fn new(lines: Vec<String>, exit: u8) -> Self {
        Self { lines, exit }
    }
}
