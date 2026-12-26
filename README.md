<h1 align="center">woman — AI Man Page Translation Tool</h1>

<p align="center"><strong>English</strong> | <a href="README.zh-CN.md">中文</a></p>

**woman** is a drop-in replacement for `man` that translates English man pages into your language with a large language model (LLM). In a non-English locale, it locates the original page, sends the roff source to an OpenAI-compatible chat completions API, caches the translated page, and displays it through `man`. The translated source preserves the original section structure and groff macros.

## Features

- **Locale-aware**: Detects the system locale and only translates in non-English environments.
- **Automatic translation**: Translates page content while leaving commands, flags, syntax, and examples intact.
- **Provider presets**: Includes OpenAI-compatible, DeepSeek, Ollama, and OpenCode Go configurations with sensible defaults.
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
- API key for a cloud provider, or a local Ollama instance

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

### Set Provider, Model, and API Key

```bash
# List available models
woman model list

# Select a provider: openai, deepseek, ollama, opencode-go, or opencode
woman model set-provider deepseek

# Set the active model
woman model set-model <model-name>

# Set the API key
woman model set-key your-api-key-here

# Optional: remove the stored API key
woman model clear-key

# Optional: override the provider's default API base URL
woman model set-url https://your-api.example/v1
```

Changing providers resets the active model, API key, API URL, and DeepSeek options to defaults.

### Providers

| Provider | ID | Default API URL | Credentials |
| --- | --- | --- | --- |
| OpenAI-compatible | `openai` | `https://api.openai.com/v1` | API key required |
| DeepSeek | `deepseek` | `https://api.deepseek.com/v1` | API key required |
| Ollama | `ollama` | `http://127.0.0.1:11434/v1` | Optional |
| OpenCode Go | `opencode-go` | `https://opencode.ai/inference/go/openai/v1` | API key or OpenCode CLI login |
| OpenCode | `opencode` | OpenCode CLI | OpenCode CLI login or free models |

The `opencode` provider calls `opencode run` and deletes the temporary OpenCode session after each translation.

### DeepSeek Options

These settings only apply when the provider is `deepseek`:

```bash
woman model set-thinking enabled        # or: disabled
woman model set-effort low              # low | high | max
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

HTTP providers use these OpenAI-format endpoints relative to the base URL:

- `POST /chat/completions` for translation
- `GET /models` for `woman model list`

Requests use `Authorization: Bearer <api-key>` when a key is present. Ollama works without a key. DeepSeek adds its optional thinking fields only for the `deepseek` provider.

## Development

### Running Tests

```bash
cargo test
```

## License

<p><a href="LICENSE">MIT License</a></p>
