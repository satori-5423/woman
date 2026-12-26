use woman::man::args as man_args;

fn parse(args: &[&str]) -> man_args::ParsedArgs {
    let args: Vec<String> = args.iter().map(|arg| (*arg).to_string()).collect();
    man_args::parse(&args)
}

#[test]
fn separates_options_from_page_operands() {
    let parsed = parse(&["-P", "cat", "-T", "ps", "--pager=less", "1", "ls"]);
    assert_eq!(parsed.forwarded, ["-P", "cat", "-T", "ps", "--pager=less"]);
    assert!(!parsed.bypass);
    assert!(!parsed.path_only);
}

#[test]
fn handles_clustered_and_attached_short_values() {
    let parsed = parse(&["-aP", "less", "ls"]);
    assert_eq!(parsed.forwarded, ["-aP", "less"]);

    let parsed = parse(&["-Pcat", "ls"]);
    assert_eq!(parsed.forwarded, ["-Pcat"]);

    let parsed = parse(&["-s", "1", "ls"]);
    assert_eq!(parsed.forwarded, ["-s", "1"]);
}

#[test]
fn detects_bypass_options() {
    for args in [
        &["-h"][..],
        &["--help"],
        &["-V"],
        &["--version"],
        &["-k", "ls"],
        &["--apropos"],
        &["-f"],
        &["--whatis"],
        &["-K"],
        &["--global-apropos"],
        &["-l"],
        &["--local-file"],
        &["--usage"],
        &["-?"],
        &["-kh"],
    ] {
        assert!(parse(args).bypass, "args: {args:?}");
    }

    for args in [
        &["ls"][..],
        &["1", "ls"],
        &["-P", "cat", "ls"],
        &["-aw", "ls"],
        &["--", "-h"],
    ] {
        assert!(!parse(args).bypass, "args: {args:?}");
    }
}

#[test]
fn does_not_treat_option_values_as_flags() {
    let parsed = parse(&["-Tlatin1", "ls"]);
    assert_eq!(parsed.forwarded, ["-Tlatin1"]);
    assert!(!parsed.bypass);

    let parsed = parse(&["-P", "-help", "ls"]);
    assert_eq!(parsed.forwarded, ["-P", "-help"]);
    assert!(!parsed.bypass);
}

#[test]
fn detects_and_strips_path_options() {
    for args in [
        &["-w", "ls"][..],
        &["--path", "ls"],
        &["--where", "ls"],
        &["--location", "ls"],
    ] {
        let parsed = parse(args);
        assert!(parsed.path_only, "args: {args:?}");
        assert!(!parsed.forwarded.contains(&args[0].to_string()));
    }

    let parsed = parse(&["-aw", "ls"]);
    assert!(parsed.path_only);
    assert_eq!(parsed.forwarded, ["-a"]);
}

#[test]
fn parses_retranslate_option() {
    let parsed = parse(&["--retranslate", "-w", "ls"]);
    assert!(parsed.retranslate);
    assert!(parsed.path_only);
    assert!(parsed.forwarded.is_empty());

    let parsed = parse(&["--", "--retranslate"]);
    assert!(!parsed.retranslate);
    assert_eq!(parsed.forwarded, ["--"]);

    let lookup = man_args::lookup_args(&[
        "--retranslate".to_string(),
        "-w".to_string(),
        "ls".to_string(),
    ]);
    assert_eq!(lookup, ["-w", "ls"]);

    let lookup = man_args::lookup_args(&["--".to_string(), "--retranslate".to_string()]);
    assert_eq!(lookup, ["--", "--retranslate"]);
}

#[test]
fn preserves_long_value_options_and_end_of_options() {
    let parsed = parse(&["--pager", "less", "--manpath=/tmp/man", "--", "-ls"]);
    assert_eq!(
        parsed.forwarded,
        ["--pager", "less", "--manpath=/tmp/man", "--"]
    );
}
