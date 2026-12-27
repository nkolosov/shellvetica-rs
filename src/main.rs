use shellvetica::{terminal, Session, Shellvetica};
use std::{
    env, fs,
    io::{self, BufRead, IsTerminal, Read, Write},
    process,
};

fn usage() {
    eprintln!(
        r#"Shellvetica-RS — execute the original Shellvetica OpenType font

USAGE:
  shellvetica --font /path/to/Shellvetica.ttf --interactive
  shellvetica --font /path/to/Shellvetica.ttf --text '$ help \\'
  shellvetica --font /path/to/Shellvetica.ttf --session < session.txt

OPTIONS:
  --font PATH        Original Shellvetica TTF/OTF file (required)
  --text TEXT        Shape one complete session buffer
  --session          Read a complete session from stdin
  --interactive      Append commands to a persistent session (Ctrl-D to quit)
  --feature TAG=VAL  Enable/override an OpenType feature (repeatable)
  --trace            Print glyph diagnostics instead of terminal graphics
  --help             Show this help

Terminal rendering uses ANSI true-colour half-block characters.
Shellvetica Enter convention: a space followed by backslash."#
    );
}

fn main() {
    let mut font = None;
    let mut text = None;
    let mut session = false;
    let mut interactive = false;
    let mut trace = false;
    let mut features = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" | "-f" => font = args.next(),
            "--text" | "-t" => text = args.next(),
            "--session" => session = true,
            "--interactive" | "-i" => interactive = true,
            "--trace" => trace = true,
            "--feature" => match args.next() {
                Some(v) => features.push(v),
                None => {
                    eprintln!("--feature requires TAG=VAL");
                    process::exit(2);
                }
            },
            "--help" | "-h" => {
                usage();
                return;
            }
            _ => {
                eprintln!("unknown option: {arg}");
                usage();
                process::exit(2);
            }
        }
    }
    let modes = usize::from(text.is_some()) + usize::from(session) + usize::from(interactive);
    if modes != 1 {
        eprintln!("choose exactly one of --text, --session, or --interactive");
        usage();
        process::exit(2);
    }
    let font_path = font.unwrap_or_else(|| {
        eprintln!("error: --font is required; see assets/README.md");
        process::exit(2);
    });
    let bytes = fs::read(&font_path).unwrap_or_else(|e| {
        eprintln!("cannot read font {font_path}: {e}");
        process::exit(2);
    });
    let mut engine = Shellvetica::from_bytes(bytes).unwrap_or_else(|e| {
        eprintln!("cannot load Shellvetica font: {e}");
        process::exit(2);
    });
    for feature in features {
        engine.set_feature(&feature).unwrap_or_else(|e| {
            eprintln!("{e}");
            process::exit(2);
        });
    }
    if let Some(source) = text {
        emit(&engine, &source, trace, false);
    } else if session {
        let mut source = String::new();
        io::stdin().read_to_string(&mut source).unwrap_or_else(|e| {
            eprintln!("stdin: {e}");
            process::exit(1);
        });
        emit(&engine, &source, trace, false);
    } else {
        repl(&engine, trace);
    }
}

fn emit(engine: &Shellvetica, source: &str, trace: bool, clear: bool) {
    match engine.shape(source) {
        Ok(result) => display_result(&result, trace, clear),
        Err(e) => {
            eprintln!("shaping failed: {e}");
            process::exit(1);
        }
    }
}

fn display_result(result: &shellvetica::ShapeResult, trace: bool, clear: bool) {
    if !trace && io::stdout().is_terminal() {
        let (columns, rows) = terminal_size::terminal_size()
            .map(|(width, height)| (width.0 as u32, height.0 as u32))
            .unwrap_or((80, 24));
        match terminal::render(result, columns, rows.saturating_sub(2)) {
            Ok(image) => {
                if clear {
                    print!("\x1b[2J\x1b[H");
                }
                print!("{image}");
                println!(
                    "\x1b[0m[{} glyphs | {}×{} terminal raster]",
                    result.glyph_count,
                    columns,
                    rows.saturating_sub(2) * 2
                );
            }
            Err(error) => {
                eprintln!("terminal renderer failed ({error}); falling back to glyph trace");
                print_trace(result);
            }
        }
    } else {
        print_trace(result);
    }
}

fn print_trace(result: &shellvetica::ShapeResult) {
    println!("glyphs: {}", result.glyph_count);
    println!("{}", result.glyph_stream);
}

fn repl(engine: &Shellvetica, trace: bool) {
    let stdin = io::stdin();
    let mut session = Session::new();
    println!("Shellvetica-RS · original font execution mode");
    println!("Type a command without the $ prompt. Ctrl-D exits.");
    loop {
        print!("shellvetica> ");
        if io::stdout().flush().is_err() {
            break;
        }
        let mut line = String::new();
        match stdin.lock().read_line(&mut line) {
            Ok(0) | Err(_) => break,
            _ => {}
        }
        let command = line.trim_end_matches(['\\r', '\\n']);
        // The host must not reserve command names. Every entered line is
        // appended to the source buffer and interpreted only by font shaping.
        if let Err(error) = session.append_command(command) {
            eprintln!("invalid input: {error}");
            continue;
        }
        match session.shape(engine) {
            Ok(result) => display_result(&result, trace, true),
            Err(e) => eprintln!("shaping failed: {e}"),
        }
    }
}
