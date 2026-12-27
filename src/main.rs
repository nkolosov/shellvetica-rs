use shellvetica::{Session, Shellvetica};
use std::{
    env, fs,
    io::{self, BufRead, Read, Write},
    process,
};

fn usage() {
    eprintln!(
        r#"Shellvetica-RS — execute the original Shellvetica OpenType font

USAGE:
  shellvetica --font /path/to/Shellvetica.ttf --interactive
  shellvetica --font /path/to/Shellvetica.ttf --text '$ help \'
  shellvetica --font /path/to/Shellvetica.ttf --session < session.txt

OPTIONS:
  --font PATH        Original Shellvetica TTF/OTF file (required)
  --text TEXT        Shape one complete session buffer
  --session          Read a complete session from stdin
  --interactive      Append commands to a persistent session (Ctrl-D to quit)
  --feature TAG=VAL  Enable/override an OpenType feature (repeatable)
  --help             Show this help

Shellvetica Enter convention: a space followed by backslash."#
    );
}

fn main() {
    let mut font = None;
    let mut text = None;
    let mut session = false;
    let mut interactive = false;
    let mut features = Vec::new();
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--font" | "-f" => font = args.next(),
            "--text" | "-t" => text = args.next(),
            "--session" => session = true,
            "--interactive" | "-i" => interactive = true,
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
        emit(&engine, &source);
    } else if session {
        let mut source = String::new();
        io::stdin().read_to_string(&mut source).unwrap_or_else(|e| {
            eprintln!("stdin: {e}");
            process::exit(1);
        });
        emit(&engine, &source);
    } else {
        repl(&engine);
    }
}

fn emit(engine: &Shellvetica, source: &str) {
    match engine.shape(source) {
        Ok(result) => {
            println!("glyphs: {}", result.glyph_count);
            println!("{}", result.glyph_stream);
        }
        Err(e) => {
            eprintln!("shaping failed: {e}");
            process::exit(1);
        }
    }
}

fn repl(engine: &Shellvetica) {
    let stdin = io::stdin();
    let mut session = Session::new();
    println!("Shellvetica-RS · original font execution mode");
    println!("Type a command without the $ prompt. Ctrl-D exits; :q quits.");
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
        let command = line.trim_end_matches(['\r', '\n']);
        if command == ":quit" || command == ":q" {
            break;
        }
        if let Err(error) = session.append_command(command) {
            eprintln!("invalid command: {error}");
            continue;
        }
        match session.shape(engine) {
            Ok(result) => {
                println!("[{} glyphs]", result.glyph_count);
                println!("{}", result.glyph_stream);
            }
            Err(e) => eprintln!("shaping failed: {e}"),
        }
    }
}
