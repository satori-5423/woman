<h1 align="center">woman — AI 手册页翻译工具</h1>

<p align="center"><a href="README.md">English</a> | <strong>中文</strong></p>

**woman** 是 `man` 的替代命令，可通过大语言模型（LLM）将英文手册页翻译成目标语言。在非英语语言环境下，它会定位原始英文手册页，将 roff 源码发送给兼容 OpenAI 格式的对话补全 API，缓存译文并通过 `man` 显示。译文保留原始章节结构和 groff 宏。

## 功能特性

- **语言环境检测**：检测系统语言环境，仅在非英语环境下触发翻译。
- **自动翻译**：翻译正文，同时保留命令名、选项、语法和示例。
- **提供商预设**：内置 OpenAI 兼容、DeepSeek、Ollama 和 OpenCode Go 配置及默认值。
- **纯文本缓存**：将译文以未压缩文件保存，重复查询时可直接读取。
- **CJK 排版**：在段落宏后插入 `.na`，并在 CJK 标点处拆分过长行，避免 groff 输出中出现多余空格。
- **Fish 补全**：附带 Fish shell 的命令补全文件。

## 安装

### Arch Linux

```bash
curl -O https://raw.githubusercontent.com/satori-5423/woman/main/PKGBUILD
makepkg -si
```

### 从源码构建

#### 前置依赖

- Rust 工具链（可通过 `rustup` 安装）
- `man` 命令（man-db 或兼容实现）
- 云端提供商的 API 密钥，或本地 Ollama 服务

#### 构建步骤

```bash
git clone https://github.com/satori-5423/woman.git
cd woman
cargo build --release
cp target/release/woman ~/.local/bin/woman
```

请确保 `~/.local/bin` 已加入 `PATH`。

#### Shell 补全（Fish）

```bash
cp completions/woman.fish ~/.config/fish/completions/
```

## 配置

woman 的配置文件位于 `~/.local/share/woman/config.json`。

### 设置提供商、模型和 API 密钥

```bash
# 列出可用模型
woman model list

# 选择提供商：openai、deepseek、ollama 或 opencode-go
woman model set-provider deepseek

# 设置当前模型
woman model set-model <model-name>

# 设置 API 密钥
woman model set-key your-api-key-here

# 可选：覆盖提供商的默认 API 基础 URL
woman model set-url https://your-api.example/v1
```

切换提供商会将自定义 API URL 重置为新提供商的默认地址。如有需要，切换后请重新设置自定义 URL。

### 提供商

| 提供商 | ID | 默认 API URL | 凭据 | 说明 |
| --- | --- | --- | --- | --- |
| OpenAI 兼容 | `openai` | `https://api.openai.com/v1` | 需要 API 密钥 | 适用于实现所需接口的任意服务 |
| DeepSeek | `deepseek` | `https://api.deepseek.com/v1` | 需要 API 密钥 | 支持 DeepSeek 思考模式和推理强度设置 |
| Ollama | `ollama` | `http://127.0.0.1:11434/v1` | 可选 | 使用 Ollama 的 OpenAI 兼容接口 |
| OpenCode Go | `opencode-go` | `https://opencode.ai/inference/go/openai/v1` | API 密钥或 OpenCode CLI 登录 | 使用 OpenAI Chat Completions 接口 |

选择 OpenCode Go 时，如果 woman 中没有保存 API 密钥，会通过 `opencode auth export` 读取 OpenCode CLI 的当前凭据。需要安装 `opencode` 命令并已登录。也可以通过 `woman model set-key` 设置个人 API 密钥。

### DeepSeek 选项

以下设置仅在提供商为 `deepseek` 时生效：

```bash
woman model set-thinking enabled        # 或：disabled
woman model set-effort low              # low | high | max
```

### 查看当前配置

```bash
woman model show
```

示例输出：

```text
Provider:     deepseek
Active Model: <model-name>
API URL:      https://api.deepseek.com/v1
API Key:      sk-••••••••abcd
Thinking:     disabled
```

### API 兼容性

所有提供商都使用相对于基础 URL 的以下 OpenAI 格式接口：

- `POST /chat/completions`：用于翻译
- `GET /models`：用于 `woman model list`

存在 API 密钥时，请求通过 `Authorization: Bearer <api-key>` 认证。Ollama 无需密钥。DeepSeek 仅在提供商为 `deepseek` 时添加思考模式相关字段。OpenCode Go 请求会通过 `User-Agent` 标识 woman，并附带 `x-opencode-session` 请求头。

## 开发

### 运行测试

```bash
cargo test
```

## 许可证

<p><a href="LICENSE">MIT 许可证</a></p>
