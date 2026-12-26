<h1 align="center">woman — AI Man Page Translation Tool</h1>

<p align="center"><strong>English</strong> | <a href="README.zh-CN.md">中文</a></p>

**woman** is a drop-in replacement for `man` that translates English man pages into your language with a large language model (LLM). In a non-English locale, it locates the original page, sends the roff source to an OpenAI-compatible chat completions API, caches the translated page, and displays it through `man`. The translated source preserves the original section structure and groff macros.

## Features

- **Locale-aware**: Detects the system locale and only translates in non-English environments.
- **Automatic translation**: Translates page content through an OpenAI-compatible API while leaving commands, flags, syntax, and examples intact.
- **OpenAI-compatible API**: Uses the standard `/chat/completions` and `/models` endpoints. Set a custom base URL to use OpenAI or another compatible service.
- **Plain-text cache**: Stores translated pages as uncompressed files for fast repeated access.
- **CJK formatting**: Inserts `.na` after paragraph macros and wraps long lines at CJK punctuation to avoid unwanted spacing in groff output.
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
- API key for an OpenAI-compatible service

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

## Configuration

woman reads its configuration from `~/.local/share/woman/config.json`.

### Set Model and API Key

```bash
# List available models
woman model list

# Set the active model
woman model set-model <model-name>

# Set the API key
woman model set-key your-api-key-here

# Optional: set a custom OpenAI-compatible API base URL
# Defaults to https://api.openai.com/v1
woman model set-url https://your-api.example/v1
```

### API Compatibility

The configured base URL uses these endpoints:

- `POST /chat/completions` for translation
- `GET /models` for `woman model list`

Requests use the OpenAI chat completions format with `Authorization: Bearer <api-key>`. Streaming responses and non-streaming JSON responses are both supported.

### View Current Configuration

```bash
woman model show
```

Example output:

```text
Active Model: <model-name>
API URL:      https://api.openai.com/v1
API Key:      sk-••••••••abcd
```

## Development

### Running Tests

```bash
cargo test
```

## License

<p><a href="LICENSE">MIT License</a></p>
