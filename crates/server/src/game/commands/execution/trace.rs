use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use crate::log;

const INDENT: &str = "    ";

pub struct Tracer {
    path: PathBuf,
    out: String,
    last_indent: u32,
    waiting_for_result: bool,
}

impl Tracer {
    pub fn new(path: PathBuf) -> Tracer {
        Tracer {
            path,
            out: String::new(),
            last_indent: 0,
            waiting_for_result: false,
        }
    }

    fn indent_and_save(&mut self, depth: u32) {
        self.print_indent(depth);
        self.last_indent = depth;
    }

    fn print_indent(&mut self, depth: u32) {
        for _ in 0..=depth {
            self.out.push_str(INDENT);
        }
    }

    fn new_line(&mut self) {
        if self.waiting_for_result {
            self.out.push('\n');
            self.waiting_for_result = false;
        }
    }

    pub fn line(&mut self, text: &str) {
        self.out.push_str(text);
        self.out.push('\n');
    }

    pub fn on_command(&mut self, depth: u32, command: &str) {
        self.new_line();
        self.indent_and_save(depth);
        let _ = write!(self.out, "[C] {command}");
        self.waiting_for_result = true;
    }

    pub fn on_return(&mut self, depth: u32, command: &str, result: i32) {
        if self.waiting_for_result {
            let _ = writeln!(self.out, " -> {result}");
            self.waiting_for_result = false;
        } else {
            self.indent_and_save(depth);
            let _ = writeln!(self.out, "[R = {result}] {command}");
        }
    }

    pub fn on_call(&mut self, depth: u32, function: &str, size: usize) {
        self.new_line();
        self.indent_and_save(depth);
        let _ = writeln!(self.out, "[F] {function} size={size}");
    }

    pub fn on_error(&mut self, message: &str) {
        self.new_line();
        self.indent_and_save(self.last_indent + 1);
        let _ = write!(self.out, "[E] {message}");
    }

    pub fn on_message(&mut self, message: &str) {
        self.new_line();
        self.print_indent(self.last_indent + 1);
        let _ = writeln!(self.out, "[M] {message}");
    }

    pub fn close(self) {
        if let Err(error) = fs::write(&self.path, self.out) {
            log::warn(&format!("Tracing failed\n{error}"));
        }
    }
}

impl crate::game::Game {
    pub(in crate::game) fn trace(&self, record: impl FnOnce(&mut Tracer)) {
        if let Some(tracer) = self.trace.borrow_mut().as_mut() {
            record(tracer);
        }
    }

    pub(in crate::game) fn is_tracing(&self) -> bool {
        self.trace.borrow().is_some()
    }

    pub(in crate::game) fn start_trace(&self, tracer: Tracer) {
        *self.trace.borrow_mut() = Some(tracer);
    }

    pub(super) fn close_trace(&self) {
        if let Some(tracer) = self.trace.borrow_mut().take() {
            tracer.close();
        }
    }
}
