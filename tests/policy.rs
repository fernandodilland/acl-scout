//! How observations become rules.
use acl_scout::{Access, Denied, MonitorLine, Observer, Warning};
use proptest::prelude::*;

fn patterns(keys: &[&str]) -> Vec<String> {
    let policy = keys
        .iter()
        .map(|k| ["GET", k])
        .collect::<Observer>()
        .policy();
    policy
        .keys()
        .iter()
        .map(|k| k.pattern().to_owned())
        .collect()
}

#[test]
fn identifiers_become_wildcards() {
    for id in [
        "7",
        "2026-12-29",
        "550e8400-e29b-41d4-a716-446655440000",
        "5f4dcc3b5aa765d61d8327deb882cf99",
        "01ARZ3NDEKTSV4RRFFQ69G5FAV",
        "ana@example.com",
        "{42}",
    ] {
        assert_eq!(
            patterns(&[&format!("user:{id}:cart")]),
            ["user:*:cart"],
            "{id}"
        );
    }
}

#[test]
fn names_are_kept() {
    for name in ["cart", "v2", "facade", "deadbeef", "monthly-summary-table"] {
        assert_eq!(patterns(&[&format!("app:{name}")]), [format!("app:{name}")]);
    }
}

#[test]
fn a_segment_with_many_values_becomes_a_wildcard() {
    let names: Vec<_> = ('a'..='i').map(|c| format!("user:{c}{c}:name")).collect();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    assert_eq!(patterns(&names[..8]).len(), 8);
    assert_eq!(patterns(&names), ["user:*:name"]);
}

#[test]
fn broader_rules_replace_narrower_ones_only_with_enough_access() {
    let commands = [
        vec!["GET", "a:1"],
        vec!["GET", "a:1:name"],
        vec!["SET", "a:2:mail", "x"],
    ];
    let policy = Observer::from_iter(&commands).policy();
    let rules: Vec<_> = policy.keys().iter().map(ToString::to_string).collect();
    assert_eq!(rules, ["%R~a:*", "%W~a:*:mail"]);
}

#[test]
fn unstructured_keys_are_reported_instead_of_silently_allowing_everything() {
    assert_eq!(patterns(&["12345"]), ["12345"]);
    let keys: Vec<_> = (0..9).map(|i| ["GET".to_owned(), format!("{i}")]).collect();
    let policy = Observer::from_iter(&keys).policy();
    assert_eq!(policy.keys()[0].pattern(), "*");
    assert_eq!(policy.warnings(), [Warning::WholeKeyspace]);
}

#[test]
fn risky_things_are_reported() {
    let policy = Observer::from_iter(&[
        vec!["FLUSHALL"],
        vec!["JSON.GET", "doc:1"],
        vec!["SORT", "l", "BY", "w_*"],
        vec!["PSUBSCRIBE", "a b*"],
    ])
    .policy();
    assert_eq!(
        policy.warnings(),
        [
            Warning::DangerousCommand("flushall".into()),
            Warning::DangerousCommand("sort".into()),
            Warning::SortReadsEverything,
            Warning::UnknownCommand("json.get".into()),
            Warning::UnsupportedChannelPattern("a b*".into()),
        ]
    );
    assert_eq!(policy.keys()[0].to_string(), "%R~*");
    assert!(policy.warnings().iter().all(|w| !w.to_string().is_empty()));
}

#[test]
fn logging_in_needs_no_permission_and_leaves_no_trace() {
    let mut observer = Observer::new();
    observer.record(&["AUTH", "app", "secret"]);
    observer.record(&["HELLO", "3", "AUTH", "app", "secret"]);
    observer.record(&[""; 0]);
    assert_eq!(observer.policy().to_string(), "resetchannels -@all");
    assert!(!format!("{observer:?}").contains("secret"));
}

#[test]
fn a_command_name_cannot_smuggle_in_other_rules() {
    let policy = Observer::from_iter([["X +@all ~*\n", "y"]]).policy();
    let rules: Vec<_> = policy.rules().collect();
    assert_eq!(rules.len(), 3);
    assert!(!rules[2].contains(char::is_whitespace), "{}", rules[2]);
}

#[test]
fn check_explains_what_is_missing() {
    let policy = Observer::from_iter(&[
        vec!["GET", "a:1"],
        vec!["SET", "b:1", "v"],
        vec!["PUBLISH", "news", "v"],
        vec!["PSUBSCRIBE", "n*"],
    ])
    .policy();
    assert_eq!(
        policy.check(&["GET", "b:1"]),
        Err(Denied::Key(b"b:1".to_vec()))
    );
    assert_eq!(
        policy.check(&["PUBLISH", "x", "v"]),
        Err(Denied::Channel(b"x".to_vec()))
    );
    assert_eq!(
        policy.check(&["PSUBSCRIBE", "ne*"]),
        Err(Denied::Channel(b"ne*".to_vec()))
    );
    assert_eq!(policy.check(&["AUTH", "x"]), Ok(()));
    assert_eq!(policy.keys()[1].access(), Access::Write);
}

#[test]
fn monitor_lines_are_parsed_or_rejected() {
    let line = r#"1.5 [0 lua] "set" "k\\\"\x00\n" "" "é""#;
    let line: MonitorLine = line.parse().unwrap();
    assert_eq!(line.client(), "lua");
    assert_eq!(
        line.args(),
        [&b"set"[..], b"k\\\"\0\n", b"", "é".as_bytes()]
    );
    for bad in [
        "",
        "OK",
        "1.5 [0 lua]",
        r#"1.5 [0 lua] "a"#,
        r#"1.5 [0 lua] "a"b"#,
        r#"x [0 a] "b""#,
    ] {
        assert!(bad.parse::<MonitorLine>().is_err(), "{bad}");
    }
}

fn command() -> impl Strategy<Value = Vec<String>> {
    let name = prop::sample::select(vec![
        "GET",
        "SET",
        "DEL",
        "MSET",
        "XREAD",
        "EVAL",
        "ZUNIONSTORE",
        "SORT",
        "PUBLISH",
        "SUBSCRIBE",
        "GEORADIUS",
        "BITFIELD",
        "MIGRATE",
        "LMPOP",
        "NOPE",
    ]);
    let argument = prop_oneof![
        "[a-c]{1,3}(:[a-c0-9]{1,3}){0,3}",
        "[0-3]",
        prop::sample::select(vec![
            "STREAMS".to_owned(),
            "STORE".into(),
            "KEYS".into(),
            "GET".into()
        ]),
        ".{0,6}",
    ];
    (name, prop::collection::vec(argument, 0..7))
        .prop_map(|(name, args)| std::iter::once(name.to_owned()).chain(args).collect())
}

proptest! {
    #[test]
    fn whatever_was_observed_is_allowed(commands in prop::collection::vec(command(), 0..40)) {
        let policy = Observer::from_iter(&commands).policy();
        for command in commands.iter().filter(|c| c[0] != "PSUBSCRIBE") {
            prop_assert_eq!(policy.check(command), Ok(()), "{:?} with {}", command, policy);
        }
        for rule in policy.rules() {
            prop_assert!(!rule.contains(|c: char| c.is_whitespace() || c.is_control()), "{rule:?}");
        }
    }

    #[test]
    fn parsing_monitor_output_never_panics(line in ".{0,80}") {
        let _ = line.parse::<MonitorLine>();
        let _ = format!("1.0 [0 a] \"{line}").parse::<MonitorLine>();
    }
}
