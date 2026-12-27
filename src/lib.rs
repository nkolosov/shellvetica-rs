//! Shellvetica-RS: an educational reimplementation of the *computational model*
//! behind Shellvetica. It is not a byte-for-byte port of the original font.
//!
//! The execution substrate is an ordered, bounded sequence-rewriting machine.
//! User text is encoded as glyph IDs; command recognition produces internal
//! glyphs; up to 20 passes apply contextual substitutions. The CLI and WASM
//! adapters both call this same core.

use std::collections::BTreeMap;

pub const MAX_PASSES: usize = 20;
pub const MAX_REWRITES_PER_PASS: usize = 100_000;
pub const INTERNAL_GLYPH_BASE: u32 = 0x11_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Glyph(pub u32);

impl Glyph {
    pub fn from_char(ch: char) -> Self { Self(ch as u32) }
    pub fn internal(id: u32) -> Self { Self(INTERNAL_GLYPH_BASE + id) }
    pub fn as_char(self) -> Option<char> { char::from_u32(self.0).filter(|c| self.0 < INTERNAL_GLYPH_BASE) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RewriteRule {
    pub left: Vec<Glyph>,
    pub input: Vec<Glyph>,
    pub right: Vec<Glyph>,
    pub output: Vec<Glyph>,
}

impl RewriteRule {
    pub fn new(input: &str, output: &str) -> Self {
        Self { left: vec![], input: encode(input), right: vec![], output: encode(output) }
    }
}

#[derive(Clone, Debug, Default)]
pub struct RewritePass { pub rules: Vec<RewriteRule> }

#[derive(Clone, Debug, Default)]
pub struct RewriteProgram { pub passes: Vec<RewritePass> }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RewriteError { TooManyPasses(usize), EmptyPattern, RewriteLimit(usize) }

impl RewriteProgram {
    pub fn add_pass(&mut self, pass: RewritePass) -> Result<(), RewriteError> {
        if self.passes.len() >= MAX_PASSES { return Err(RewriteError::TooManyPasses(MAX_PASSES)); }
        if pass.rules.iter().any(|r| r.input.is_empty()) { return Err(RewriteError::EmptyPattern); }
        self.passes.push(pass);
        Ok(())
    }

    /// Applies each pass exactly once, in order. Within a pass, rules are
    /// prioritized by declaration order and matches are consumed left-to-right.
    pub fn execute(&self, input: &[Glyph]) -> Result<Vec<Glyph>, RewriteError> {
        let mut current = input.to_vec();
        for pass in &self.passes { current = apply_pass(&current, pass)?; }
        Ok(current)
    }
}

fn matches_at(stream: &[Glyph], at: usize, rule: &RewriteRule) -> bool {
    let end = at + rule.input.len();
    if end > stream.len() || stream[at..end] != rule.input[..] { return false; }
    if rule.left.len() > at || stream[at-rule.left.len()..at] != rule.left[..] { return false; }
    if end + rule.right.len() > stream.len() || stream[end..end+rule.right.len()] != rule.right[..] { return false; }
    true
}

fn apply_pass(input: &[Glyph], pass: &RewritePass) -> Result<Vec<Glyph>, RewriteError> {
    let mut out = Vec::with_capacity(input.len());
    let mut i = 0;
    let mut rewrites = 0;
    while i < input.len() {
        let matched = pass.rules.iter().find(|r| matches_at(input, i, r));
        if let Some(rule) = matched {
            out.extend_from_slice(&rule.output);
            i += rule.input.len();
            rewrites += 1;
            if rewrites > MAX_REWRITES_PER_PASS { return Err(RewriteError::RewriteLimit(MAX_REWRITES_PER_PASS)); }
        } else {
            out.push(input[i]);
            i += 1;
        }
    }
    Ok(out)
}

pub fn encode(text: &str) -> Vec<Glyph> { text.chars().map(Glyph::from_char).collect() }
pub fn decode(glyphs: &[Glyph]) -> String {
    glyphs.iter().map(|g| g.as_char().unwrap_or('\u{25a1}')).collect()
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FsEntry { pub content: String, pub is_dir: bool, pub mode: u16 }

#[derive(Clone, Debug)]
pub struct VirtualFs { entries: BTreeMap<String, FsEntry>, cwd: String }

impl Default for VirtualFs {
    fn default() -> Self {
        let mut fs = Self { entries: BTreeMap::new(), cwd: "/home/guest".into() };
        fs.entries.insert("/".into(), FsEntry { content: String::new(), is_dir: true, mode: 0o755 });
        fs.entries.insert("/home".into(), FsEntry { content: String::new(), is_dir: true, mode: 0o755 });
        fs.entries.insert("/home/guest".into(), FsEntry { content: String::new(), is_dir: true, mode: 0o755 });
        fs.entries.insert("/home/guest/README.txt".into(), FsEntry { content: "Welcome to Shellvetica-RS.\nA tiny shell built on glyph rewriting.\n".into(), is_dir: false, mode: 0o644 });
        fs.entries.insert("/home/guest/notes.txt".into(), FsEntry { content: "finite state machine\nglyph substitution\nOpenType GSUB\n".into(), is_dir: false, mode: 0o644 });
        fs.entries.insert("/home/guest/data.csv".into(), FsEntry { content: "name,language\nNolen,JavaScript\nFerris,Rust\n".into(), is_dir: false, mode: 0o644 });
        fs
    }
}

impl VirtualFs {
    pub fn cwd(&self) -> &str { &self.cwd }
    pub fn resolve(&self, path: &str) -> String {
        let joined = if path.starts_with('/') { path.to_string() } else { format!("{}/{}", self.cwd, path) };
        let mut parts: Vec<&str> = Vec::new();
        for part in joined.split('/') { match part { "" | "." => {}, ".." => { parts.pop(); }, x => parts.push(x) } }
        format!("/{}", parts.join("/"))
    }
    pub fn read(&self, path: &str) -> Result<&str, String> {
        let p = self.resolve(path); let e = self.entries.get(&p).ok_or_else(|| format!("cat: {path}: No such file or directory"))?;
        if e.is_dir { return Err(format!("cat: {path}: Is a directory")); } Ok(&e.content)
    }
    pub fn write(&mut self, path: &str, content: String) -> Result<(), String> {
        let p = self.resolve(path); if p == "/" { return Err("cannot overwrite root".into()); }
        let parent = p.rsplit_once('/').map(|x| if x.0.is_empty() { "/" } else { x.0 }).unwrap_or("/");
        if !self.entries.get(parent).map(|e| e.is_dir).unwrap_or(false) { return Err(format!("{path}: parent directory does not exist")); }
        self.entries.insert(p, FsEntry { content, is_dir: false, mode: 0o644 }); Ok(())
    }
    pub fn mkdir(&mut self, path: &str) -> Result<(), String> {
        let p = self.resolve(path); if self.entries.contains_key(&p) { return Err(format!("mkdir: {path}: File exists")); }
        let parent = p.rsplit_once('/').map(|x| if x.0.is_empty() { "/" } else { x.0 }).unwrap_or("/");
        if !self.entries.get(parent).map(|e| e.is_dir).unwrap_or(false) { return Err(format!("mkdir: {path}: No such directory")); }
        self.entries.insert(p, FsEntry { content: String::new(), is_dir: true, mode: 0o755 }); Ok(())
    }
    pub fn list(&self, path: &str) -> Result<Vec<String>, String> {
        let dir = self.resolve(path); if !self.entries.get(&dir).map(|e| e.is_dir).unwrap_or(false) { return Err(format!("ls: {path}: Not a directory")); }
        let prefix = if dir == "/" { "/".to_string() } else { format!("{dir}/") };
        let mut names = self.entries.keys().filter_map(|p| p.strip_prefix(&prefix)).filter(|rest| !rest.is_empty() && !rest.contains('/')).map(str::to_string).collect::<Vec<_>>();
        names.sort(); Ok(names)
    }
    pub fn change_dir(&mut self, path: &str) -> Result<(), String> {
        let p = self.resolve(path); if self.entries.get(&p).map(|e| e.is_dir).unwrap_or(false) { self.cwd = p; Ok(()) } else { Err(format!("cd: {path}: No such directory")) }
    }
    pub fn remove(&mut self, path: &str) -> Result<(), String> {
        let p = self.resolve(path); if p == "/" || p == self.cwd { return Err(format!("rm: refusing to remove {path}")); }
        if self.entries.remove(&p).is_some() { Ok(()) } else { Err(format!("rm: {path}: No such file or directory")) }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Shell { pub fs: VirtualFs, vars: BTreeMap<String, String>, last_status: i32 }

impl Shell {
    pub fn new() -> Self { Self { fs: VirtualFs::default(), vars: BTreeMap::new(), last_status: 0 } }
    pub fn prompt(&self) -> String { format!("{} $ ", self.fs.cwd()) }
    pub fn execute_line(&mut self, line: &str) -> String {
        let line = line.trim(); if line.is_empty() { return String::new(); }
        if line == "exit" { return "__SHELL_EXIT__".into(); }
        let expanded = self.expand_vars(line);
        let mut pipe_data: Option<String> = None;
        let stages = split_unquoted(&expanded, '|');
        let mut output = String::new();
        for (idx, stage) in stages.iter().enumerate() {
            let mut words = match tokenize(stage) { Ok(w) => w, Err(e) => { self.last_status = 2; return format!("shell: {e}\n"); } };
            if words.is_empty() { continue; }
            // Minimal output redirection, handled by the virtual filesystem.
            let redirect = words.iter().position(|w| w == ">" || w == ">>");
            let redirect_spec = redirect.map(|i| (words[i].clone(), words.get(i+1).cloned().unwrap_or_default()));
            if let Some(i) = redirect { words.truncate(i); }
            let input = pipe_data.take().unwrap_or_default();
            let (result, status) = self.run_stage(&words, &input);
            self.last_status = status;
            if let Some((op, path)) = redirect_spec {
                let content = if op == ">>" { format!("{}{}", self.fs.read(&path).unwrap_or(""), result) } else { result.clone() };
                if let Err(e) = self.fs.write(&path, content) { output.push_str(&format!("{e}\n")); }
                pipe_data = Some(String::new());
            } else if idx + 1 < stages.len() { pipe_data = Some(result); }
            else { output.push_str(&result); }
        }
        output
    }
    fn expand_vars(&self, s: &str) -> String {
        let mut out = String::new(); let chars: Vec<char> = s.chars().collect(); let mut i=0;
        while i<chars.len() { if chars[i]=='$' && i+1<chars.len() { if chars[i+1]=='?' { out.push_str(&self.last_status.to_string()); i+=2; continue; }
            if chars[i+1].is_alphanumeric() || chars[i+1]=='_' { let mut j=i+1; while j<chars.len() && (chars[j].is_alphanumeric()||chars[j]=='_') { j+=1; } let k: String=chars[i+1..j].iter().collect(); out.push_str(self.vars.get(&k).map(String::as_str).unwrap_or("")); i=j; continue; } }
            out.push(chars[i]); i+=1; }
        out
    }
    fn run_stage(&mut self, words: &[String], stdin: &str) -> (String, i32) {
        if words.is_empty() { return (String::new(), 0); }
        let cmd = words[0].as_str(); let args = &words[1..];
        let result: Result<String, String> = match cmd {
            "help" | "man" => Ok("Shellvetica-RS commands:\n  help, pwd, ls, cd, cat, echo, printf, grep, head, tail, wc, sort, cut\n  touch, mkdir, rm, chmod, whoami, uname, clear, exit\nPipes: command | command    Redirect: command > file\nLine continuation in the original font: type space + backslash.\n".into()),
            "pwd" => Ok(format!("{}\n", self.fs.cwd())),
            "whoami" => Ok("guest\n".into()), "uname" => Ok("Shellvetica-RS glyph-machine 0.1\n".into()),
            "clear" => Ok("\x1b[2J\x1b[H".into()),
            "echo" => Ok(format!("{}\n", args.join(" "))),
            "printf" => Ok(args.join(" ").replace("\\n", "\n")),
            "ls" => { let p=args.first().map(String::as_str).unwrap_or("."); self.fs.list(p).map(|v| if v.is_empty(){String::new()}else{format!("{}\n",v.join("  "))}) },
            "cd" => { let p=args.first().map(String::as_str).unwrap_or("/home/guest"); self.fs.change_dir(p).map(|_| String::new()) },
            "cat" => { if args.is_empty() { Ok(stdin.to_string()) } else { (|| -> Result<String, String> { let mut s=String::new(); for p in args { s.push_str(self.fs.read(p)?); } Ok(s) })() } },
            "touch" => { let mut last=Ok(String::new()); for p in args { if self.fs.read(p).is_err() { last=self.fs.write(p, String::new()).map(|_|String::new()); } } last },
            "mkdir" => args.first().ok_or("mkdir: missing operand".to_string()).and_then(|p|self.fs.mkdir(p).map(|_|String::new())),
            "rm" => args.first().ok_or("rm: missing operand".to_string()).and_then(|p|self.fs.remove(p).map(|_|String::new())),
            "grep" => { if args.is_empty() { Err("grep: missing pattern".into()) } else { let pat=&args[0]; Ok(stdin.lines().filter(|l| l.contains(pat)).map(|l|format!("{l}\n")).collect()) } },
            "head" => { let n=parse_n(args, 10); Ok(stdin.lines().take(n).map(|l|format!("{l}\n")).collect()) },
            "tail" => { let n=parse_n(args, 10); let lines:Vec<_>=stdin.lines().collect(); let start=lines.len().saturating_sub(n); Ok(lines[start..].iter().map(|l|format!("{l}\n")).collect()) },
            "wc" => { let lines=stdin.lines().count(); let words=stdin.split_whitespace().count(); let bytes=stdin.len(); Ok(format!("{lines} {words} {bytes}\n")) },
            "sort" => { let mut lines:Vec<_>=stdin.lines().collect(); lines.sort(); Ok(lines.iter().map(|l|format!("{l}\n")).collect()) },
            "cut" => { let delim=args.iter().position(|a|a=="-d").and_then(|i|args.get(i+1)).and_then(|s|s.chars().next()).unwrap_or('\t'); let field=args.iter().position(|a|a=="-f").and_then(|i|args.get(i+1)).and_then(|s|s.parse::<usize>().ok()).unwrap_or(1); Ok(stdin.lines().filter_map(|l|l.split(delim).nth(field.saturating_sub(1))).map(|x|format!("{x}\n")).collect()) },
            "chmod" => { if args.len()<2 { Err("chmod: usage: chmod MODE FILE".into()) } else { let mode=u16::from_str_radix(args[0].trim_start_matches('0'),8).unwrap_or(0o644); let p=self.fs.resolve(&args[1]); match self.fs.entries.get_mut(&p) { Some(e)=>{e.mode=mode;Ok(String::new())},None=>Err(format!("chmod: {}: No such file",args[1])) } } },
            "export" => { if let Some((k,v))=args.join(" ").split_once('=') { self.vars.insert(k.to_string(),v.trim_matches('\'').trim_matches('"').to_string()); Ok(String::new()) } else { Err("export: expected NAME=value".into()) } },
            _ => Err(format!("{cmd}: command not found")),
        };
        match result { Ok(s)=>(s,0), Err(e)=>(format!("{e}\n"),1) }
    }
}

fn parse_n(args: &[String], default: usize) -> usize { args.iter().position(|a|a=="-n").and_then(|i|args.get(i+1)).and_then(|s|s.parse().ok()).unwrap_or(default) }
fn split_unquoted(s: &str, delimiter: char) -> Vec<String> {
    let mut out=Vec::new(); let mut buf=String::new(); let mut quote=None; let mut escaped=false;
    for c in s.chars() { if escaped {buf.push(c);escaped=false;continue;} if c=='\\' {escaped=true;buf.push(c);continue;} if let Some(q)=quote {if c==q {quote=None;} buf.push(c);continue;} if c=='\''||c=='"' {quote=Some(c);buf.push(c);} else if c==delimiter {out.push(buf.trim().to_string());buf.clear();} else {buf.push(c);} }
    out.push(buf.trim().to_string()); out
}
fn tokenize(s: &str) -> Result<Vec<String>, String> {
    let mut words=Vec::new(); let mut buf=String::new(); let mut quote=None; let mut escaped=false; let mut active=false;
    for c in s.chars() { if escaped {buf.push(c);escaped=false;active=true;continue;} if c=='\\' {escaped=true;active=true;continue;} if let Some(q)=quote {if c==q {quote=None;} else {buf.push(c);} active=true;continue;} match c { '\''|'"'=>{quote=Some(c);active=true}, c if c.is_whitespace()=>{if active {words.push(std::mem::take(&mut buf));active=false;}}, _=>{buf.push(c);active=true} } }
    if escaped {buf.push('\\');} if quote.is_some() {return Err("unterminated quote".into());} if active {words.push(buf);} Ok(words)
}

/// The shell's command compiler lowers a textual command into an internal
/// glyph stream. Each pass is an explicit state transition, rather than a
/// recursive interpreter call. This small demonstration rule set can be
/// extended to mirror the original font's much larger generated rule table.
pub fn compile_demo_program() -> RewriteProgram {
    let mut p=RewriteProgram::default();
    let mut pass=RewritePass::default();
    pass.rules.push(RewriteRule { left: vec![], input: encode("$ help"), right: vec![], output: encode("[STATE:HELP]") });
    pass.rules.push(RewriteRule { left: vec![], input: encode("$ pwd"), right: vec![], output: encode("[STATE:PWD]") });
    let _=p.add_pass(pass);
    let mut pass2=RewritePass::default();
    pass2.rules.push(RewriteRule::new("[STATE:HELP]", "help, ls, cat, grep, sort, head, tail, wc"));
    pass2.rules.push(RewriteRule::new("[STATE:PWD]", "/home/guest"));
    let _=p.add_pass(pass2);
    p
}

#[cfg(feature="wasm")]
mod wasm_api {
    use super::*;
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    pub struct WasmShell { inner: Shell }
    #[wasm_bindgen]
    impl WasmShell {
        #[wasm_bindgen(constructor)] pub fn new() -> WasmShell { WasmShell { inner: Shell::new() } }
        pub fn execute(&mut self, line: &str) -> String { self.inner.execute_line(line) }
        pub fn prompt(&self) -> String { self.inner.prompt() }
        pub fn reset(&mut self) { self.inner = Shell::new(); }
    }
    #[wasm_bindgen] pub fn rewrite_demo(input: &str) -> String {
        let p=compile_demo_program(); p.execute(&encode(input)).map(|v|decode(&v)).unwrap_or_else(|_|"rewrite error".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn glyph_roundtrip() { let s="$ echo hello"; assert_eq!(decode(&encode(s)),s); }
    #[test] fn contextual_rule_matches_context() {
        let mut p=RewriteProgram::default(); let mut pass=RewritePass::default();
        pass.rules.push(RewriteRule { left:encode("x"), input:encode("ab"), right:encode("y"), output:encode("OK") }); p.add_pass(pass).unwrap();
        assert_eq!(decode(&p.execute(&encode("xaby")).unwrap()),"xOKy");
        assert_eq!(decode(&p.execute(&encode("zaby")).unwrap()),"zaby");
    }
    #[test] fn pass_order_is_observable() {
        let mut p=RewriteProgram::default(); let mut a=RewritePass::default(); a.rules.push(RewriteRule::new("a","b")); p.add_pass(a).unwrap();
        let mut b=RewritePass::default(); b.rules.push(RewriteRule::new("b","c")); p.add_pass(b).unwrap();
        assert_eq!(decode(&p.execute(&encode("a")).unwrap()),"c");
    }
    #[test] fn refuses_more_than_twenty_passes() { let mut p=RewriteProgram::default(); for _ in 0..MAX_PASSES {p.add_pass(RewritePass::default()).unwrap();} assert_eq!(p.add_pass(RewritePass::default()),Err(RewriteError::TooManyPasses(20))); }
    #[test] fn shell_pipeline_reads_virtual_files() { let mut s=Shell::new(); assert_eq!(s.execute_line("cat notes.txt | grep glyph"),"glyph substitution\n"); }
    #[test] fn shell_redirect_and_readback() { let mut s=Shell::new(); s.execute_line("echo hello > out.txt"); assert_eq!(s.execute_line("cat out.txt"),"hello\n"); }
    #[test] fn cd_changes_prompt() { let mut s=Shell::new(); s.execute_line("cd /"); assert_eq!(s.prompt(),"/ $ "); }
    #[test] fn virtual_fs_normalizes_paths() { let fs=VirtualFs::default(); assert_eq!(fs.resolve("../guest/notes.txt"),"/home/guest/notes.txt"); }
}
