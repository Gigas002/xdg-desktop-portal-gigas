use std::collections::BTreeMap;
use std::path::Path;

use super::*;

fn settings(pairs: &[(&str, &str)]) -> PrintSettings {
    pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect()
}

#[test]
fn settings_round_trip_as_lines_and_unwritable_keys_are_left_out() {
    let s = settings(&[
        ("printer", "Laser 1"),
        ("n-copies", "2"),
        ("a=b", "x"),
        ("", "y"),
    ]);
    let text = format_settings(&s);
    assert_eq!(text, "n-copies=2\nprinter=Laser 1\n");
    let back = parse_settings(&text).unwrap().unwrap();
    assert_eq!(back, settings(&[("printer", "Laser 1"), ("n-copies", "2")]));
}

#[test]
fn a_value_may_hold_an_equals_sign_and_newlines_are_flattened() {
    let s = settings(&[("output-uri", "file:///a?b=c"), ("x", "1\n2")]);
    assert_eq!(format_settings(&s), "output-uri=file:///a?b=c\nx=1 2\n");
    let back = parse_settings("output-uri=file:///a?b=c\n")
        .unwrap()
        .unwrap();
    assert_eq!(back["output-uri"], "file:///a?b=c");
}

#[test]
fn no_settings_is_a_cancel_and_a_bad_line_is_an_error() {
    assert_eq!(parse_settings("\n\n").unwrap(), None);
    assert!(parse_settings("printer").is_err());
    assert!(parse_settings("=x").is_err());
}

#[test]
fn print_answers_are_nothing_or_cancel() {
    assert!(!parse_print_output("").unwrap());
    assert!(parse_print_output("cancel\n").unwrap());
    assert!(parse_print_output("done").is_err());
}

#[test]
fn the_invocation_names_the_mode_and_files() {
    let job = PrintJob {
        mode: PrintMode::Print,
        app_id: "org.test.App",
        title: "Doc",
        out: Path::new("/t/out"),
        settings: Path::new("/t/settings"),
        document: Some(Path::new("/t/doc")),
    };
    let inv = build_print_invocation("/s/print.sh".into(), job, false, &BTreeMap::new()).unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "print");
    assert_eq!(inv.env["XDP_GIGAS_FILE"], "/t/doc");
    assert_eq!(inv.env["XDP_GIGAS_SETTINGS_FILE"], "/t/settings");
    let prepare = PrintJob {
        mode: PrintMode::Prepare,
        document: None,
        ..job
    };
    let inv =
        build_print_invocation("/s/print.sh".into(), prepare, false, &BTreeMap::new()).unwrap();
    assert_eq!(inv.env["XDP_GIGAS_MODE"], "prepare");
    assert!(!inv.env.contains_key("XDP_GIGAS_FILE"));
    assert!(matches!(
        build_print_invocation("".into(), prepare, false, &BTreeMap::new()),
        Err(CoreError::EmptyScriptCommand)
    ));
}
