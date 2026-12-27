use std::io::{self, Write};
use shellvetica::Shell;

fn main() {
    let mut shell = Shell::new();
    println!("Shellvetica-RS 0.1 — glyph rewriting shell");
    println!("Educational faithful-model prototype. Type 'help' or 'exit'.");
    let stdin = io::stdin();
    loop {
        print!("{}", shell.prompt());
        if io::stdout().flush().is_err() { break; }
        let mut line = String::new();
        match stdin.read_line(&mut line) { Ok(0) | Err(_) => break, _ => {} }
        let result = shell.execute_line(line.trim_end_matches(|c| c == '\r' || c == '\n'));
        if result == "__SHELL_EXIT__" { break; }
        print!("{result}");
    }
}
