<h1 align="center">woman — AI Man Page Translation Tool</h1>

<p align="center"><strong>English</strong> | <a href="README.zh-CN.md">中文</a></p>

**woman** is a drop-in replacement for `man` that translates English man pages into your language with a large language model (LLM). In a non-English locale, it locates the original page, sends the roff source to a compatible chat completions API, caches the translated page, and displays it through `man`. The translated source preserves the original section structure and groff macros.

## Features

- **Locale-aware**: Detects the system locale and only translates in non-English environments.
- **Automatic translation**: Translates page content through an LLM API while leaving commands, flags, syntax, and examples intact.
- **Plain-text cache**: Stores translated pages as uncompressed files for fast repeated access.
- **CJK formatting**: Inserts `.na` after paragraph macros and wraps long lines at CJK punctuation to avoid unwanted spacing in groff output.
- **Fish completions**: Includes a command-line completion file for the Fish shell.
- **Provider interface**: Ships with a DeepSeek provider and allows other providers to be added through the `ModelProvider` trait.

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
- API key for a supported model provider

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

# Optional: set a custom API base URL
woman model set-url https://api.deepseek.com/v1

# Optional: thinking mode for models that support it
# Disabled by default because it increases latency and cost.
woman model set-thinking enabled        # or: disabled
woman model set-effort low              # low | high | max
```

### View Current Configuration

```bash
woman model show
```

Example output:

```text
Active Model: <model-name>
API URL:      https://api.deepseek.com/v1
API Key:      sk-••••••••abcd
Thinking:     disabled
```

## Development

### Running Tests

```bash
cargo test
```

### Adding a Model Provider

1. Create `src/models/<provider>.rs`.
2. Implement the `ModelProvider` trait.
3. Register the provider in `get_provider()` and add its name to `list_providers()` in `src/models/mod.rs`.

## License

<p><a href="LICENSE">MIT License</a></p>
