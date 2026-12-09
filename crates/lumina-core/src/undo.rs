pub type UndoFn = Box<dyn FnOnce() + Send>;

pub struct UndoEntry {
    pub label: String,
    action: Option<UndoFn>,
}

impl UndoEntry {
    pub fn new<F: FnOnce() + Send + 'static>(label: impl Into<String>, f: F) -> Self {
        Self { label: label.into(), action: Some(Box::new(f)) }
    }
}

pub struct UndoManager {
    stack: Vec<UndoEntry>,
    max_entries: usize,
}

impl Default for UndoManager {
    fn default() -> Self { Self::new(50) }
}

impl UndoManager {
    pub fn new(max_entries: usize) -> Self {
        Self { stack: Vec::new(), max_entries: max_entries.max(1) }
    }

    pub fn push(&mut self, entry: UndoEntry) {
        if self.stack.len() >= self.max_entries {
            self.stack.remove(0);
        }
        self.stack.push(entry);
    }

    pub fn can_undo(&self) -> bool { !self.stack.is_empty() }

    pub fn undo(&mut self) -> Option<String> {
        let mut entry = self.stack.pop()?;
        if let Some(f) = entry.action.take() {
            f();
        }
        Some(entry.label)
    }

    pub fn clear(&mut self) { self.stack.clear(); }
}