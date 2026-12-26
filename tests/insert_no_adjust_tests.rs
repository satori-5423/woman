use woman::formatting::{break_long_cjk_lines, insert_no_adjust};

#[test]
fn test_insert_na_after_th() {
    let input = ".TH FD 1\n.SH NAME\nfd - find files\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".TH FD 1\n.na\n"),
        "should insert .na after .TH"
    );
}

#[test]
fn test_insert_na_idempotent_after_th() {
    let input = ".TH FD 1\n.na\n.SH DESC\n.na\n.P\n.na\ntext\n";
    let result = insert_no_adjust(input);
    assert_eq!(
        result, input,
        "should not double-insert .na after .TH, .SH or .P"
    );
}

#[test]
fn test_insert_na_fills_missing_after_p() {
    let input = ".TH FD 1\n.na\n.SH DESC\n.P\nsome paragraph text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains("\n.P\n.na\n"),
        "should insert .na after .P even if .TH already has it"
    );
    assert_eq!(
        result.matches(".TH FD 1\n.na\n").count(),
        1,
        "should not double-insert after .TH"
    );
}

#[test]
fn test_insert_na_after_p() {
    let input = ".TH FD 1\n.SH DESC\n.P\nsome paragraph text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".TH FD 1\n.na\n"),
        "should insert after .TH"
    );
    assert!(result.contains("\n.P\n.na\n"), "should insert after .P");
}

#[test]
fn test_insert_na_after_tp_with_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.TP\n.B -H, --hidden\nInclude hidden files.\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".TP\n"),
        ".TP macro line must be preserved, got:\n{}",
        result
    );
    assert!(
        result.contains(".B -H, --hidden\n.na\n"),
        "should insert .na after tag line following .TP"
    );
}

#[test]
fn test_insert_na_multiple_paragraphs() {
    let input = ".TH FD 1\n.SH DESC\n.P\nfirst paragraph\n.P\nsecond paragraph\n.TP\n.B -f\nthird paragraph\n";
    let result = insert_no_adjust(input);
    let na_count = result.matches("\n.na\n").count();
    assert_eq!(
        na_count, 5,
        "should have .na after .TH, .SH and each paragraph macro"
    );
}

#[test]
fn test_insert_na_after_sh_and_ss() {
    let input = ".TH FD 1\n.SH NAME\nfd\n.SS Subsection\ntext\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".SH NAME\n.na\n"),
        "should insert .na after .SH, got:\n{}",
        result
    );
    assert!(
        result.contains(".SS Subsection\n.na\n"),
        "should insert .na after .SS, got:\n{}",
        result
    );
}

#[test]
fn test_na_and_spaces_after_section_heading() {
    let input = ".TH pacat 1 User Manuals\n\
                 .SH DESCRIPTION\n\
                 \\fIpacat\\f1  是一个简单的工具，用于在                        PulseAudio 音频服务器上播放或捕获原始或编码的音频文件。\n";
    let normalized = woman::formatting::normalize_text_spaces(input);
    let with_na = woman::formatting::insert_no_adjust(&normalized);

    assert!(
        with_na.contains(".SH DESCRIPTION\n.na\n"),
        "missing .na after .SH DESCRIPTION, got:\n{}",
        with_na
    );
    assert!(
        with_na.contains("用于在 PulseAudio"),
        "multi-space run not collapsed, got:\n{}",
        with_na
    );
    assert!(
        !with_na.contains("用于在                        PulseAudio"),
        "big spaces still present, got:\n{}",
        with_na
    );
}

#[test]
fn test_insert_na_after_th_with_tab() {
    let input = ".TH\tFD 1\n.SH NAME\nfd\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".TH\tFD 1\n.na\n"),
        "should insert .na after .TH separated by tab, got:\n{}",
        result
    );
}

#[test]
fn test_insert_na_after_tp_with_tab_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.TP\n.B\t-H, --hidden\nInclude hidden files.\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".TP\n"),
        ".TP macro line must be preserved, got:\n{}",
        result
    );
    assert!(
        result.contains(".B\t-H, --hidden\n.na\n"),
        "should insert .na after tag line separated by tab, got:\n{}",
        result
    );
}

#[test]
fn test_insert_na_after_tp_with_font_escape_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.TP\n\\fB--format\\f1=格式\nbody text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains("\\fB--format\\f1=格式\n.na\n"),
        "should insert .na after the non-macro tag line, got:\n{}",
        result
    );
    assert!(
        !result.contains(".TP\n.na\n"),
        "must not insert .na before the tag, got:\n{}",
        result
    );
}

#[test]
fn test_insert_na_after_bare_ip_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.IP\n\\fBfoo\\f1\nbody text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains("\\fBfoo\\f1\n.na\n"),
        "should insert .na after the bare .IP tag, got:\n{}",
        result
    );
}

#[test]
fn test_insert_na_after_ip_with_marker() {
    let input = ".TH FD 1\n.SH OPTIONS\n.IP \\fB-f\\f1 2\nbody text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains(".IP \\fB-f\\f1 2\n.na\n"),
        "should insert .na right after .IP with marker, got:\n{}",
        result
    );
}

#[test]
fn test_insert_na_after_hp_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.HP\nHPtag line\nbody text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains("HPtag line\n.na\n"),
        "should insert .na after the .HP tag line, got:\n{}",
        result
    );
}

#[test]
fn test_na_moves_after_tag() {
    let input = ".TH FD 1\n.SH OPTIONS\n.TP\n.na\n\\fB--format\\f1=格式\nbody text\n";
    let result = insert_no_adjust(input);
    assert_eq!(
        result,
        ".TH FD 1\n.na\n.SH OPTIONS\n.na\n.TP\n\\fB--format\\f1=格式\n.na\nbody text\n"
    );
}

#[test]
fn test_break_hard_long_unbreakable_line() {
    let long = "a".repeat(200);
    let input = format!(".TH FD 1\n.SH NAME\n{}\n", long);
    let result = break_long_cjk_lines(&input);
    let text_lines: Vec<&str> = result
        .lines()
        .filter(|l| !l.starts_with('.') && !l.is_empty())
        .collect();
    assert!(
        text_lines.len() >= 2,
        "200-char run should be broken into multiple lines, got:\n{}",
        result
    );
    for line in &text_lines {
        assert!(
            line.chars().count() <= 77,
            "broken line too long: {} chars: {:?}",
            line.chars().count(),
            line
        );
    }
}

#[test]
fn test_insert_na_without_th() {
    let input = ".SH NAME\n.P\nsome text\n";
    let result = insert_no_adjust(input);
    assert!(
        result.contains("\n.P\n.na\n"),
        "should insert after .P even without .TH"
    );
}

#[test]
fn test_break_short_line_unchanged() {
    let input = ".TH FD 1\n.SH NAME\nshort line\n";
    let result = break_long_cjk_lines(input);
    assert_eq!(result, input, "short line should be unchanged");
}

#[test]
fn test_break_long_cjk_line() {
    let input = ".TH FD 1\n.SH DESCRIPTION\n.P\n这是一个非常长的中文句子，它包含了逗号和句号。用来测试断行功能是否正常工作。\n";
    let result = break_long_cjk_lines(input);
    let body_start = result.find("这是一个").unwrap();
    let body = &result[body_start..];
    assert!(
        body.contains('\n'),
        "long CJK line should be broken: got:\n{}",
        result
    );
}

#[test]
fn test_break_preserves_macros() {
    let input = ".TH FD 1\n.na\n.SH OPTIONS\n.TP\n.B -H, --hidden\nThis is a description that might be somewhat long but is in English so it has spaces for breaking naturally okay.\n";
    let result = break_long_cjk_lines(input);
    assert!(result.contains(".TH FD 1\n"), ".TH should be preserved");
    assert!(result.contains(".na\n"), ".na should be preserved");
    assert!(result.contains(".SH OPTIONS\n"), ".SH should be preserved");
    assert!(result.contains(".TP\n"), ".TP should be preserved");
    assert!(
        result.contains(".B -H, --hidden\n"),
        ".B should be preserved"
    );
}

#[test]
fn test_break_empty_and_macro_only() {
    let input = ".TH FD 1\n.na\n.SH NAME\n.P\n.na\n";
    let result = break_long_cjk_lines(input);
    assert_eq!(result, input);
}
