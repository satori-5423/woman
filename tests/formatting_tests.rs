use woman::translation::formatting::{
    break_long_cjk_lines, finalize_roff, insert_no_adjust, normalize_text_spaces,
    strip_markdown_code_blocks,
};

#[test]
fn finalize_preserves_code_fences_in_no_fill_blocks() {
    let input = ".TH TEST 1\n.nf\n```\ncode\n```\n.fi\nEnd of page.\n";
    let result = finalize_roff(input);
    assert!(result.contains("```\ncode\n```\n"));
    assert!(result.contains("End of page.\n"));
}

mod insert_no_adjust {
    use super::*;

    #[test]
    fn inserts_after_header_heading_and_paragraph_macros() {
        for header in [".TH FD 1", ".TH\tFD 1"] {
            let input = format!("{header}\n.SH NAME\nfd\n.SS Subsection\ntext\n.P\nbody\n");
            let result = insert_no_adjust(&input);

            for expected in [
                format!("{header}\n.na\n"),
                ".SH NAME\n.na\n".to_string(),
                ".SS Subsection\n.na\n".to_string(),
                ".P\n.na\n".to_string(),
            ] {
                assert!(
                    result.contains(&expected),
                    "missing {expected:?} in:\n{result}"
                );
            }
        }
    }

    #[test]
    fn accepts_tabs_after_macros() {
        let input = ".TH\tFD 1\n.SH\tNAME\n.P\tindented\nbody\n";
        let result = insert_no_adjust(input);

        for line in [".TH\tFD 1", ".SH\tNAME", ".P\tindented"] {
            assert!(
                result.contains(&format!("{line}\n.na\n")),
                "missing directive after {line:?} in:\n{result}"
            );
        }
    }

    #[test]
    fn preserves_existing_directives() {
        let input = ".TH FD 1\n.na\n.SH DESC\n.na\n.P\n.na\ntext\n";
        assert_eq!(insert_no_adjust(input), input);
    }

    #[test]
    fn fills_missing_directives_without_duplicates() {
        let input = ".TH FD 1\n.na\n.SH DESC\n.P\ntext\n";
        let result = insert_no_adjust(input);

        assert!(result.contains(".P\n.na\n"));
        assert_eq!(result.matches(".TH FD 1\n.na\n").count(), 1);
    }

    #[test]
    fn inserts_after_each_paragraph() {
        let input = ".TH FD 1\n.SH DESC\n.P\nfirst\n.P\nsecond\n.TP\n.B -f\nthird\n";
        let result = insert_no_adjust(input);
        assert_eq!(result.matches("\n.na\n").count(), 5);
    }

    #[test]
    fn inserts_after_next_line_tags() {
        let cases = [
            (".TP", ".B -H, --hidden"),
            (".TP", ".B\t-H, --hidden"),
            (".TP", "\\fB--format\\f1=格式"),
            (".TQ", "supplementary tag"),
        ];

        for (macro_name, tag) in cases {
            let input = format!(".TH FD 1\n.SH OPTIONS\n{macro_name}\n{tag}\nbody text\n");
            let result = insert_no_adjust(&input);
            assert!(
                result.contains(&format!("{tag}\n.na\n")),
                "missing directive after {tag:?} in:\n{result}"
            );
            assert!(!result.contains(&format!("{macro_name}\n.na\n")));
        }
    }

    #[test]
    fn inserts_after_untagged_ip_and_hp_paragraphs() {
        for macro_name in [".IP", ".HP"] {
            let input =
                format!(".TH FD 1\n.SH OPTIONS\n{macro_name}\nfirst body line\nsecond body line\n");
            let result = insert_no_adjust(&input);
            assert!(
                result.contains(&format!(
                    "{macro_name}\n.na\nfirst body line\nsecond body line\n"
                )),
                "macro: {macro_name}, result:\n{result}"
            );
            assert!(!result.contains("first body line\n.na\n"));
        }
    }

    #[test]
    fn inserts_after_inline_ip_marker() {
        let input = ".TH FD 1\n.SH OPTIONS\n.IP \\fB-f\\f1 2\nbody text\n";
        let result = insert_no_adjust(input);
        assert!(result.contains(".IP \\fB-f\\f1 2\n.na\n"));
    }

    #[test]
    fn moves_directive_after_tag() {
        let input = ".TH FD 1\n.SH OPTIONS\n.TP\n.na\n\\fB--format\\f1=格式\nbody text\n";
        let expected =
            ".TH FD 1\n.na\n.SH OPTIONS\n.na\n.TP\n\\fB--format\\f1=格式\n.na\nbody text\n";
        assert_eq!(insert_no_adjust(input), expected);
    }

    #[test]
    fn skips_protected_blocks() {
        let input = ".nf\nliteral line\n.PP\n.SH literal_heading\n.TP\nliteral_after_tp\n.fi\n.EX\nexample line\n.PP\nexample_after_pp\n.EE\n";
        assert_eq!(insert_no_adjust(input), input);
    }

    #[test]
    fn skips_protected_blocks_after_tag_macros() {
        for tag_macro in [".TP", ".HP", ".IP"] {
            for block in [
                ".nf\nline   spaced\n    indent   here\n.fi",
                ".TS\nallbox;\nl l.\nA\tB\n.TE",
                ".EX\nexample   line\n.EE",
                ".EQ\nx = y\n.EN",
            ] {
                let input = format!("{tag_macro}\n{block}\n");
                let result = insert_no_adjust(&input);
                assert_eq!(result, format!("{tag_macro}\n.na\n{block}\n"));
            }
        }
    }

    #[test]
    fn preserves_crlf_and_missing_final_newline() {
        let input = ".TH CR 1\r\n.SH NAME\r\ncrlf line";
        let expected = ".TH CR 1\r\n.na\r\n.SH NAME\r\n.na\r\ncrlf line";
        assert_eq!(insert_no_adjust(input), expected);
    }

    #[test]
    fn inserts_after_custom_paragraph_macros_without_editing_definitions() {
        let input = concat!(
            ".TH CUSTOM 1\n",
            ".SH DESCRIPTION\n",
            ".de bP\n",
            ".ie n  .IP \\(bu 4\n",
            ".el    .IP \\(bu 2\n",
            "..\n",
            ".de outer\n",
            ".bP\n",
            "..\n",
            ".PP\n",
            "first\n",
            ".bP\n",
            "second\n",
            ".outer\n",
            "third\n"
        );
        let result = insert_no_adjust(input);
        assert!(
            result.contains(".PP\n.na\nfirst\n.bP\n.na\nsecond\n.outer\n.na\nthird\n"),
            "result:\n{result}"
        );
        assert!(
            result.contains(".de bP\n.ie n  .IP \\(bu 4\n.el    .IP \\(bu 2\n..\n"),
            "definition changed:\n{result}"
        );
        assert!(
            result.contains(".de outer\n.bP\n..\n"),
            "definition changed:\n{result}"
        );

        let explicit_end = ".TH CUSTOM 1\n.SH TEST\n.de custom end_marker\n.IP \\(bu 2\n.end_marker\n.custom\nbody\n";
        let result = insert_no_adjust(explicit_end);
        assert!(result.contains(".custom\n.na\nbody\n"), "result:\n{result}");
        assert!(
            result.contains(".de custom end_marker\n.IP \\(bu 2\n.end_marker\n"),
            "definition changed:\n{result}"
        );
    }

    #[test]
    fn works_without_th_header() {
        let input = ".SH NAME\n.P\nsome text\n";
        assert!(insert_no_adjust(input).contains(".P\n.na\n"));
    }

    #[test]
    fn combines_with_space_normalization() {
        let input = ".TH pacat 1 User Manuals\n\
                     .SH DESCRIPTION\n\
                     \\fIpacat\\f1  是一个简单的工具，用于在                        PulseAudio 音频服务器上播放或捕获原始或编码的音频文件。\n";
        let normalized = normalize_text_spaces(input);
        let result = insert_no_adjust(&normalized);

        assert!(result.contains(".SH DESCRIPTION\n.na\n"));
        assert!(result.contains("用于在 PulseAudio"));
    }
}

mod break_long_cjk_lines {
    use super::*;

    #[test]
    fn leaves_short_and_control_only_input_unchanged() {
        for input in [
            ".TH FD 1\n.SH NAME\nshort line\n",
            ".TH FD 1\n.na\n.SH NAME\n.P\n.na\n",
        ] {
            assert_eq!(break_long_cjk_lines(input), input);
        }
    }

    #[test]
    fn hard_breaks_unbreakable_long_line() {
        let long = "a".repeat(200);
        let input = format!(".TH FD 1\n.SH NAME\n{long}\n");
        let result = break_long_cjk_lines(&input);
        let text_lines: Vec<&str> = result
            .lines()
            .filter(|line| !line.starts_with('.') && !line.is_empty())
            .collect();

        assert!(text_lines.len() >= 2);
        for line in text_lines {
            assert!(line.chars().count() <= 77, "line too long: {line:?}");
        }
    }

    #[test]
    fn preserves_quoted_roff_escapes() {
        let tag = "\\X'tty: link https://www.gnu.org/software/coreutils/manual/coreutils.html#ls-a'\\fB\\-a, \\-\\-all\\fP\\X'tty: link'";
        let input = format!(".TH FD 1\n.TP\n{tag}\ndo not ignore entries\n");
        let result = break_long_cjk_lines(&input);
        assert!(result.contains(&format!("{tag}\n")), "result:\n{result}");
    }

    #[test]
    fn preserves_protected_blocks() {
        let no_fill_wide = "very-long-code-line    with    spaces    that    keeps    alignment    because    it    is    in    no-fill    mode";
        let input = format!(
            ".TH TEST 1\n.TS\nallbox;\nl l.\nName\tValue\nalpha\tfirst\n.TE\n.nf\n{no_fill_wide}\n.fi\n"
        );
        assert_eq!(break_long_cjk_lines(&input), input);
    }

    #[test]
    fn wraps_long_cjk_lines_containing_roff_escapes() {
        let link =
            r"\X'tty: link https://example.com/Numeric-Modes.html'\fB数字模式\fP\X'tty: link'";
        let line = format!(
            "{link}{}",
            "由一到四位八进制数字组成，其值通过将值为四、二、一的位相加得到。省略的数字视为前导零。第一位选择设置用户标识和设置组标识属性。第二位选择文件所有者的权限，第三位选择文件所属组中其他用户的权限。"
        );
        let input = format!(".TH TEST 1\n.na\n.SH TEST\n{line}\n");
        let result = break_long_cjk_lines(&input);
        let body_lines: Vec<_> = result
            .lines()
            .filter(|line| !line.starts_with('.') && !line.is_empty())
            .collect();
        assert!(body_lines.len() > 1, "result:\n{result}");
        assert_eq!(result.matches(link).count(), 1, "result:\n{result}");
        for line in body_lines {
            let visible = line
                .replace("\\X'tty: link https://example.com/Numeric-Modes.html'", "")
                .replace("\\X'tty: link'", "")
                .replace("\\fB", "")
                .replace("\\fP", "")
                .replace("\\:\\c", "");
            let width: usize = visible
                .chars()
                .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1))
                .sum();
            assert!(width <= 60, "width {width}: {line:?}");
        }
    }

    #[test]
    fn wraps_before_overflowing_cjk_punctuation() {
        let line = format!("{}。", "中".repeat(33));
        let input = format!(".TH TEST 1\n.na\n.SH TEST\n{line}\n");
        let result = break_long_cjk_lines(&input);
        let body_lines: Vec<_> = result
            .lines()
            .filter(|line| !line.starts_with('.') && !line.is_empty())
            .collect();
        assert!(body_lines.len() >= 2, "result:\n{result}");
        let mut combined = String::new();
        for line in &body_lines {
            let visible = line.strip_suffix("\\:\\c").unwrap_or(line);
            let width: usize = visible
                .chars()
                .map(|ch| unicode_width::UnicodeWidthChar::width(ch).unwrap_or(1))
                .sum();
            assert!(width <= 60, "width {width}: {line:?}");
            combined.push_str(visible);
        }
        assert_eq!(combined, line);
        let second = body_lines[1]
            .strip_suffix("\\:\\c")
            .unwrap_or(body_lines[1]);
        assert!(!second.starts_with('。'), "punctuation alone: {result}");
    }

    #[test]
    fn escapes_control_characters_at_wrapped_line_start() {
        let line = format!("{} '[ugoa]*", "中".repeat(30));
        let input = format!(".TH TEST 1\n.na\n.SH TEST\n{line}\n");
        let result = break_long_cjk_lines(&input);
        assert!(result.contains("\n\\&'[ugoa]*\n"), "result:\n{result}");
    }

    #[test]
    fn does_not_split_inline_roff_escapes() {
        let line = format!("{}\\fB粗体\\fR{}", "文".repeat(37), "字".repeat(30));
        let input = format!(".TH TEST 1\n.na\n.SH TEST\n.na\n{line}\n");
        let result = break_long_cjk_lines(&input);
        assert_eq!(result.matches("\\fB").count(), 1, "result:\n{result}");
        assert_eq!(result.matches("\\fR").count(), 1, "result:\n{result}");
    }

    #[test]
    fn does_not_continue_after_final_wrapped_line() {
        let line = format!("{}。", "文".repeat(38));
        let input = format!(".TH TEST 1\n.SH TEST\n.na\n{line}\n.SH NEXT\n");
        let result = break_long_cjk_lines(&input);
        assert!(result.contains("。\n.SH NEXT"), "result:\n{result}");
        assert!(!result.contains("。\\:\\c\n.SH NEXT"), "result:\n{result}");
    }

    #[test]
    fn suppresses_visible_spaces_between_cjk_lines() {
        let input = ".TH TEST 1\n.na\n.SH TEST\n这是一个句子，\n下一行继续。\n";
        let expected = ".TH TEST 1\n.na\n.SH TEST\n这是一个句子，\\:\\c\n下一行继续。\n";
        assert_eq!(break_long_cjk_lines(input), expected);
    }

    #[test]
    fn suppresses_spaces_after_trailing_inline_roff_escapes() {
        let input = ".TH TEST 1\n.SH TEST\n这是一个包含 \\fB粗体\\fR\n\\fB下一行继续中文。\\fR\n";
        let expected =
            ".TH TEST 1\n.SH TEST\n这是一个包含 \\fB粗体\\fR\\:\\c\n\\fB下一行继续中文。\\fR\n";
        assert_eq!(break_long_cjk_lines(input), expected);

        let input =
            ".TH TEST 1\n.SH TEST\n这是一个包含 \\f[CR]颜色\\f[]\n\\f[CR]下一行继续中文。\\f[]\n";
        let expected = ".TH TEST 1\n.SH TEST\n这是一个包含 \\f[CR]颜色\\f[]\\:\\c\n\\f[CR]下一行继续中文。\\f[]\n";
        assert_eq!(break_long_cjk_lines(input), expected);
    }

    #[test]
    fn breaks_long_cjk_line() {
        let input = ".TH FD 1\n.SH DESCRIPTION\n.P\n这是一个非常长的中文句子，它包含了逗号和句号。用来测试断行功能是否正常工作。\n";
        let result = break_long_cjk_lines(input);
        let body = &result[result.find("这是一个").unwrap()..];
        assert!(body.contains('\n'));
    }

    #[test]
    fn preserves_macros() {
        let input = ".TH FD 1\n.na\n.SH OPTIONS\n.TP\n.B -H, --hidden\nThis is a description that might be somewhat long but is in English so it has spaces for breaking naturally okay.\n";
        let result = break_long_cjk_lines(input);

        for expected in [
            ".TH FD 1\n",
            ".na\n",
            ".SH OPTIONS\n",
            ".TP\n",
            ".B -H, --hidden\n",
        ] {
            assert!(result.contains(expected), "missing {expected:?}");
        }
    }
}

mod normalize_text_spaces {
    use super::*;

    #[test]
    fn collapses_spaces_tabs_and_preserves_indentation() {
        let cases = [
            (
                ".SH DESC\n这是  一个    有  很多 空格 的  句子。\n",
                ".SH DESC\n这是 一个 有 很多 空格 的 句子。\n",
            ),
            (
                "text\t\twith\ttabs   and\t spaces\n",
                "text with tabs and spaces\n",
            ),
            (
                "     pacat   is a   simple tool.\n",
                "     pacat is a simple tool.\n",
            ),
            ("text  with  spaces", "text with spaces"),
            (
                "这是一个普通的句子，没有多余空格。\n",
                "这是一个普通的句子，没有多余空格。\n",
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(normalize_text_spaces(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn preserves_macros_control_lines_and_blank_lines() {
        let cases = [
            (
                ".SH DESC\n\n.TP\n.B  -H,  --hidden\nText   here.\n",
                ".SH DESC\n\n.TP\n.B  -H,  --hidden\nText here.\n",
            ),
            (
                "'\" comment line\n.nf\ncode   with   spacing\n.fi\n",
                "'\" comment line\n.nf\ncode   with   spacing\n.fi\n",
            ),
        ];

        for (input, expected) in cases {
            assert_eq!(normalize_text_spaces(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn preserves_tables_and_no_fill_blocks() {
        let input = ".TH TEST 1\n.TS\nallbox;\nl l.\nName\tValue\nalpha\tfirst\n.TE\n.nf\nkey    value\n  indented    line\n.fi\n.EX\ncode    here\n.EE\n";
        assert_eq!(normalize_text_spaces(input), input);
    }

    #[test]
    fn preserves_escaped_spaces() {
        let cases = [
            ("Text with trailing\\ \n", "Text with trailing\\ \n"),
            ("C\\  D\n", "C\\  D\n"),
            ("A   B C\\  D\n", "A B C\\  D\n"),
        ];
        for (input, expected) in cases {
            assert_eq!(normalize_text_spaces(input), expected, "input: {input:?}");
        }
    }

    #[test]
    fn preserves_quoted_roff_escape_arguments_with_spaces() {
        for input in ["A\\h'    'B\n", "C\\w'   'D\n", "E\\A'foo   bar'F\n"] {
            assert_eq!(normalize_text_spaces(input), input);
        }
        assert_eq!(normalize_text_spaces("A\\h'2i'B   C\n"), "A\\h'2i'B C\n");
    }

    #[test]
    fn handles_empty_input() {
        assert_eq!(normalize_text_spaces(""), "");
    }
}

mod strip_markdown_code_blocks {
    use super::*;

    #[test]
    fn strips_wrapped_and_embedded_code_blocks() {
        let cases = [
            (
                "```groff\n.TH LS 1\n.SH NAME\nls\n```",
                ".TH LS 1\n.SH NAME\nls",
            ),
            (
                "Here is the translation:\n```\n.TH LS 1\n.SH NAME\nls\n```\nHope it helps!",
                ".TH LS 1\n.SH NAME\nls",
            ),
            (".TH LS 1\n.SH NAME\nls", ".TH LS 1\n.SH NAME\nls"),
            ("", ""),
            ("```\n```", ""),
        ];

        for (input, expected) in cases {
            assert_eq!(
                strip_markdown_code_blocks(input),
                expected,
                "input: {input:?}"
            );
        }
    }
}
