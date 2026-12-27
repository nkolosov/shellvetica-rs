use shellvetica::{decode, encode, RewritePass, RewriteProgram, RewriteRule, Shell};

#[test]
fn rewrite_engine_handles_multiple_rules_in_one_pass() {
    let mut p = RewriteProgram::default();
    let mut pass = RewritePass::default();
    pass.rules.push(RewriteRule::new("cat", "FELINE"));
    pass.rules.push(RewriteRule::new("dog", "CANINE"));
    p.add_pass(pass).unwrap();
    assert_eq!(decode(&p.execute(&encode("cat and dog")).unwrap()), "FELINE and CANINE");
}

#[test]
fn shell_supports_pipeline_and_virtual_file_reads() {
    let mut shell = Shell::new();
    assert_eq!(shell.execute_line("cat data.csv | grep Rust"), "Ferris,Rust\n");
}

#[test]
fn shell_does_not_touch_host_filesystem() {
    let mut shell = Shell::new();
    let out = shell.execute_line("cat /etc/passwd");
    assert!(out.contains("No such file or directory"));
}
