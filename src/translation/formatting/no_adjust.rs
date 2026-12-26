use super::roff::{
    is_na_line, is_paragraph_macro, is_tag_next_line_macro, is_th_line, protected_lines,
};

pub fn insert_no_adjust(roff: &str) -> String {
    let lines: Vec<&str> = roff.lines().collect();
    let protected = protected_lines(&lines);
    let mut result = String::with_capacity(roff.len() + 256);
    let mut th_seen = false;
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];
        if protected[i] {
            result.push_str(line);
            result.push('\n');
            i += 1;
            continue;
        }

        if !th_seen && is_th_line(line) {
            th_seen = true;
            result.push_str(line);
            result.push('\n');
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                result.push_str(".na\n");
            }
            i += 1;
            continue;
        }

        if is_paragraph_macro(line) {
            if is_tag_next_line_macro(line) {
                // The tag comes from the next input line. Directives before the
                // tag have no effect because the tag trap restores adjustment.
                let mut j = i + 1;
                while j < lines.len() && is_na_line(lines[j]) {
                    j += 1;
                }
                if j < lines.len() && !protected[j] {
                    result.push_str(line);
                    result.push('\n');
                    result.push_str(lines[j]);
                    result.push('\n');
                    if j + 1 >= lines.len() || !is_na_line(lines[j + 1]) {
                        result.push_str(".na\n");
                    }
                    i = j + 1;
                    continue;
                }
            }

            result.push_str(line);
            result.push('\n');
            if i + 1 >= lines.len() || !is_na_line(lines[i + 1]) {
                result.push_str(".na\n");
            }
            i += 1;
            continue;
        }

        result.push_str(line);
        result.push('\n');
        i += 1;
    }

    result
}
