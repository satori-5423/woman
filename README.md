<h1 align="center">woman — AI Man Page Translation Tool</h1>

<p align="center"><strong>English</strong> | <a href="README.zh-CN.md">中文</a></p>

**woman** is a drop-in replacement for `man` that translates English man pages into your language with a large language model (LLM). In a non-English locale, it locates the original page, extracts text segments from headings, prose, macro arguments, tags, and preformatted lines, sends them with the relevant roff source (the full page for small pages, or bounded chunks with matching excerpts for large pages) to the configured provider, reassembles the roff structure in code, caches the translated page, and displays it through `man`. The translated source preserves the original section structure and groff macros.

## Features

- **Locale-aware**: Detects the system locale and only translates in non-English environments.
- **Automatic translation**: The model decides for each segment whether to translate it or keep commands, flags, syntax, examples, and layout unchanged.
- **Format-preserving translation**: Sends text segments together with the original roff as read-only context, splitting large pages into bounded chunks with matching source excerpts and a shared terminology glossary. Segments the model omits are kept byte-for-byte, and code reassembles roff macros, escapes, tables, code blocks, and layout.
- **Provider presets**: Includes OpenAI-compatible, DeepSeek, Ollama, OpenCode Go, and OpenCode configurations with sensible defaults.
- **Plain-text cache**: Stores translated pages as uncompressed files for fast repeated access.
- **CJK formatting**: Avoids excessive spacing in justified CJK text and wraps long lines at CJK punctuation.
- **Localized CLI messages**: Uses gettext-style PO catalogs embedded at build time.
- **Fish completions**: Includes a command-line completion file for the Fish shell.

## Installation

### Arch Linux

```bash
curl -O https://raw.githubusercontent.com/satori-5423/woman/main/PKGBUILD
makepkg -si
```

### Build from Source

#### Prerequisites

- Rust toolchain (install via `rustup`)
- `man` command (man-db or a compatible implementation)
- API key for a cloud provider, or a local Ollama instance
- libsecret (`secret-tool`) for storing API keys in the system keyring

#### Build Steps

```bash
git clone https://github.com/satori-5423/woman.git
cd woman
cargo build --release
cp target/release/woman ~/.local/bin/woman
```

Make sure `~/.local/bin` is in your `PATH`.

#### Shell Completions (Fish)

```bash
cp completions/woman.fish ~/.config/fish/completions/
```

## Help

`woman --help` opens woman's built-in manual page in `man`. Chinese locales show the Chinese page; all other locales show the English page. The same help is available for model commands, for example `woman model --help` or `woman model set-key --help`.

```bash
woman --help
woman --version
```

## Retranslating Pages

Cached translations are reused by default. Use `--retranslate` to ignore the cache, translate again, and overwrite the cached page:

```bash
woman --retranslate ls
woman --retranslate -w ls
```

## Configuration

woman reads its configuration from `~/.config/woman/config.json` and creates a default file when it does not exist. API keys are stored in the system keyring through `secret-tool`, not in the configuration file. Existing plaintext `api_key` fields are moved to the keyring automatically.

### Set Provider, Model, and API Key

```bash
# List available models
woman model list

# Select a provider: openai, deepseek, ollama, opencode-go, or opencode
woman model set-provider deepseek

# Set the active model
woman model set-model <model-name>

# Store the API key in the system keyring (read from stdin)
printf '%s' "$API_KEY" | woman model set-key

# Optional: override the provider's default API base URL
woman model set-url https://your-api.example/v1
```

`woman model list` caches the fetched model IDs for Fish completion of `woman model set-model`.

Changing providers resets the active model, API URL, thinking options, and Ollama context to defaults. Keyring entries are kept per provider.

### Providers

| Provider | ID | Default API URL | Credentials |
| --- | --- | --- | --- |
| OpenAI-compatible | `openai` | `https://api.openai.com/v1` | API key required |
| DeepSeek | `deepseek` | `https://api.deepseek.com/v1` | API key required |
| Ollama | `ollama` | `http://127.0.0.1:11434/v1` | Optional |
| OpenCode Go | `opencode-go` | `https://opencode.ai/inference/go/openai/v1` | API key or OpenCode CLI login |
| OpenCode | `opencode` | OpenCode CLI | OpenCode CLI login or free models |

The `opencode` provider calls `opencode run` and deletes the temporary OpenCode session after each translation.

### Thinking Options

These settings apply when the provider is `deepseek` or `opencode-go`:

```bash
woman model set-thinking enabled        # or: disabled
woman model set-effort low              # low | high | max
```

### Ollama Options

Ollama requests use the native `/api/chat` endpoint with a default context length of 16384 and thinking output disabled. Increase the context length for long pages:

```bash
woman model set-context 32768
```

### View Current Configuration

```bash
woman model show
```

Example output:

```text
Provider:     deepseek
Active Model: <model-name>
API URL:      https://api.deepseek.com/v1
API Key:      sk-••••••••abcd
Thinking:     disabled
```

### API Compatibility

OpenAI-compatible HTTP providers use these endpoints relative to the base URL:

- `POST /chat/completions` for translation
- `GET /models` for `woman model list`

Ollama uses `POST /api/chat` for translation and `GET /v1/models` for model listing. Requests use `Authorization: Bearer <api-key>` when a key is present.

## Development

### Running Tests

```bash
cargo test
```

### Translations

CLI messages are defined with `tr(...)` and `tr_args(...)` and translated through
gettext-style catalogs in `po/`:

- `po/woman.pot`: message template
- `po/zh_CN.po`: Simplified Chinese translations

The catalogs are embedded into the binary at build time. To regenerate the
template after changing message strings, run:

```bash
scripts/update-translations.sh
```

To regenerate the template and merge changes into existing PO files, run:

```bash
scripts/update-translations.sh --merge
```

The script requires `xgettext` and `msgmerge` from GNU gettext.

## License

<p><a href="LICENSE">MIT License</a></p>
