pub fn strip_markdown_code_blocks(content: &str) -> String {
    let trimmed = content.trim();

    if let (true, Some(nl)) = (trimmed.starts_with("```"), trimmed.find('\n'))
        && trimmed.ends_with("```")
    {
        let code = &trimmed[nl + 1..trimmed.len() - 3];
        return code.trim().to_string();
    }

    if let Some(start_pos) = trimmed.find("```") {
        let after_ticks = &trimmed[start_pos..];
        if let Some(first_newline) = after_ticks.find('\n') {
            let code_start = start_pos + first_newline + 1;
            let remaining = &trimmed[code_start..];
            if let Some(end_pos) = remaining.rfind("```") {
                return remaining[..end_pos].trim().to_string();
            }
        }
    }

    trimmed.to_string()
}
