/// Build the translation system prompt for `locale`.
pub fn build_system_prompt(locale: &str) -> String {
    format!(
        "Translate an English Unix manual page into the language for locale \"{locale}\".\n\n\
         Translate all descriptive prose, including option descriptions and comments, into the target language. \
         Keep command names, option flags, syntax definitions, environment variable names, placeholders, and code examples unchanged unless they contain prose to translate.\n\n\
         Preserve the roff structure exactly, including macros such as .TH, .SH, .TP, .B, and .I. \
         Return only valid roff man page source, with no Markdown fences, commentary, or extra text."
    )
}
