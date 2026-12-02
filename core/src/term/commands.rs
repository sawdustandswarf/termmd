//! Commands typed at the shell's prompt (DESIGN.md goal 8, PLAN.md M19):
//! where each starts, marked on its row, for moving command by command.
//!
//! A finished command's output can be folded out of view: the rows stay in the
//! grid as they are, and the view leaves them out ([`Terminal::folds`],
//! `render::view_lines`).
//!
//! A shell that sends `OSC 133` marks says where; otherwise the host guesses
//! that one starts where Enter is pressed while the shell itself holds the
//! terminal ([`Terminal::command_entered`]).

use std::ops::Range;

use super::Terminal;
use crate::grid::{CommandMark, LineNo};

impl Terminal {
    /// Enter was pressed while the shell, not a program it started, held the
    /// terminal: a command starts on the cursor's line. Ignored once the
    /// shell marks its own commands, and on the alternate screen.
    pub fn command_entered(&mut self) {
        if !self.shell_marks && !self.modes.alt_screen {
            self.mark_command(CommandMark { by_shell: false, status: None, folded: false });
        }
    }

    /// `OSC 133 ; A` (a prompt starts) marks a command's line; `D [; status]`
    /// (it ended) gives the last one its status. `B` and `C` change nothing.
    pub(super) fn shell_mark(&mut self, rest: &str) {
        if self.modes.alt_screen {
            return;
        }
        let mut parts = rest.split(';');
        match parts.next() {
            Some("A") => {
                self.shell_marks = true;
                self.mark_command(CommandMark { by_shell: true, status: None, folded: false });
            }
            Some("D") => {
                let status = parts.next().and_then(|s| s.parse().ok());
                let at = self.primary.line_no(self.cursor.y);
                if let Some(line) = self.command_before(at + 1)
                    && let Some(mark) = self.primary.row_at_line_mut(line).and_then(|r| r.command.as_mut())
                {
                    mark.status = status;
                }
            }
            _ => {}
        }
    }

    /// Mark the first row of the cursor's line.
    fn mark_command(&mut self, mark: CommandMark) {
        let g = &mut self.primary;
        let mut line = g.line_no(self.cursor.y);
        while line > g.first_line() && g.row_at_line(line - 1).is_some_and(|r| r.wrapped) {
            line -= 1;
        }
        if let Some(row) = g.row_at_line_mut(line) {
            row.command = Some(mark);
        }
    }

    /// The last line before `line` a command starts on.
    pub fn command_before(&self, line: LineNo) -> Option<LineNo> {
        let g = &self.primary;
        let end = line.min(g.first_line() + (g.history_len() + g.rows()) as LineNo);
        (g.first_line()..end).rev().find(|&n| g.row_at_line(n).is_some_and(|r| r.command.is_some()))
    }

    /// The first line after `line` a command starts on.
    pub fn command_after(&self, line: LineNo) -> Option<LineNo> {
        let g = &self.primary;
        let end = g.first_line() + (g.history_len() + g.rows()) as LineNo;
        (line.saturating_add(1).max(g.first_line())..end)
            .find(|&n| g.row_at_line(n).is_some_and(|r| r.command.is_some()))
    }

    /// What's marked on the row at `line`.
    pub fn command_at(&self, line: LineNo) -> Option<CommandMark> {
        self.primary.row_at_line(line)?.command
    }

    /// Every folded command: its line, and the lines of its output folded out
    /// of view: from after its own line (which may wrap) to the next
    /// command's, or for the last, to the cursor's (the prompt).
    pub fn folds(&self) -> Vec<(LineNo, Range<LineNo>)> {
        if !self.any_folded {
            return Vec::new();
        }
        self.outputs().into_iter().filter(|o| o.1).map(|(line, _, out)| (line, out)).collect()
    }

    /// Every command with output: its line, whether it's folded, and the
    /// lines of its output ([`Terminal::folds`]). None on the alternate
    /// screen.
    fn outputs(&self) -> Vec<(LineNo, bool, Range<LineNo>)> {
        if self.modes.alt_screen {
            return Vec::new();
        }
        let g = &self.primary;
        let end = g.first_line() + (g.history_len() + g.rows()) as LineNo;
        let marks: Vec<(LineNo, CommandMark)> =
            (g.first_line()..end).filter_map(|n| Some((n, g.row_at_line(n)?.command?))).collect();
        let cursor = g.line_no(self.cursor.y);
        let mut out = Vec::new();
        for (i, &(line, mark)) in marks.iter().enumerate() {
            let next = marks.get(i + 1).map_or(cursor, |m| m.0);
            let mut start = line;
            while start + 1 < next && g.row_at_line(start).is_some_and(|r| r.wrapped) {
                start += 1;
            }
            if start + 1 < next {
                out.push((line, mark.folded, start + 1..next));
            }
        }
        out
    }

    /// Fold every command, or when they're all folded already, open them
    /// all. Whether there was any to fold or open.
    pub fn toggle_all(&mut self) -> bool {
        let outputs = self.outputs();
        if outputs.is_empty() {
            return false;
        }
        self.fold_all(outputs.iter().any(|o| !o.1));
        true
    }

    /// Fold every command (`true`), or open them all.
    pub fn fold_all(&mut self, fold: bool) {
        let g = &mut self.primary;
        let end = g.first_line() + (g.history_len() + g.rows()) as LineNo;
        for n in g.first_line()..end {
            if let Some(mark) = g.row_at_line_mut(n).and_then(|r| r.command.as_mut()) {
                mark.folded = fold;
            }
        }
        self.any_folded = fold;
    }

    /// Fold (`Some(true)`), open (`Some(false)`) or toggle (`None`) the
    /// command `line` is in. Whether there was one.
    pub fn fold(&mut self, line: LineNo, how: Option<bool>) -> bool {
        let Some(at) = self.command_before(line + 1) else { return false };
        let Some(mark) = self.primary.row_at_line_mut(at).and_then(|r| r.command.as_mut()) else { return false };
        mark.folded = how.unwrap_or(!mark.folded);
        self.any_folded |= mark.folded;
        true
    }
}
