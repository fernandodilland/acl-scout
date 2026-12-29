//! The command-line program.
use std::{
    io::Write,
    process::{Command, Output, Stdio},
};

fn run(args: &[&str], input: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_acl-scout"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The program may exit without reading, which closes the pipe.
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

const LOG: &str = "OK
1.0 [0 10.0.0.7:5000] \"get\" \"user:1\"
1.1 [0 10.0.0.8:5000] \"flushall\"
1.2 [0 lua] \"incr\" \"hits\"
";

#[test]
fn prints_rules_for_the_chosen_client() {
    let output = run(&["--user", "web", "--client", "10.0.0.7:"], LOG);
    assert!(output.status.success());
    let rules = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        rules,
        "user web on resetchannels -@all +get +incr ~hits %R~user:*\n"
    );
}

#[test]
fn warnings_do_not_mix_with_the_rules() {
    let output = run(&[], LOG);
    assert!(
        !String::from_utf8(output.stdout)
            .unwrap()
            .contains("warning")
    );
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("`flushall` is a dangerous command")
    );
}

#[test]
fn mistakes_are_explained() {
    for args in [
        &["--nope"][..],
        &["--user"],
        &["--user", "a b"],
        &["--separator", "::"],
        &[],
    ] {
        let output = run(args, "OK\n");
        assert!(!output.status.success(), "{args:?}");
        assert!(output.stderr.starts_with(b"error: "), "{args:?}");
    }
    assert!(run(&["--help"], "").status.success());
}
