//! Profile the actual REPL execution pattern against the original font.
//!
//! Usage:
//!   SHELLVETICA_FONT=./Shellvetica-1.ttf cargo run --release --example session_profile -- 20 help
//!
//! Each row appends one command to the same Session and reshapes the complete
//! accumulated buffer, matching the interactive CLI. Stop before the font's
//! documented long-session memory limit; the default maximum is 20 commands.

use shellvetica::{Session, Shellvetica};
use std::{
    env,
    error::Error,
    fs,
    time::Instant,
};

fn main() -> Result<(), Box<dyn Error>> {
    let font_path = env::var("SHELLVETICA_FONT")
        .map_err(|_| "set SHELLVETICA_FONT to the original Shellvetica TTF path")?;
    let mut args = env::args().skip(1);
    let max_commands = args
        .next()
        .map(|value| value.parse::<usize>())
        .transpose()?
        .unwrap_or(20);
    let command = args.next().unwrap_or_else(|| "help".to_owned());

    if max_commands == 0 {
        return Err("max command count must be greater than zero".into());
    }
    if command.contains('\r') || command.contains('\n') {
        return Err("profile command must be a single line".into());
    }

    let engine = Shellvetica::from_bytes(fs::read(font_path)?)?;
    let mut session = Session::new();

    println!("commands,source_bytes,glyph_count,total_x_advance,shape_ms");
    for count in 1..=max_commands {
        session.append_command(&command)?;
        let started = Instant::now();
        let result = session.shape(&engine)?;
        let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;

        println!(
            "{},{},{},{},{:.3}",
            count,
            session.source().len(),
            result.glyph_count,
            result.total_x_advance,
            elapsed_ms
        );
    }

    Ok(())
}
