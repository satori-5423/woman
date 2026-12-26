<h1 align="center">woman — AI 手册页翻译工具</h1>

<p align="center"><a href="README.md">English</a> | <strong>中文</strong></p>

**woman** 是 `man` 的替代命令，可通过大语言模型（LLM）将英文手册页翻译成目标语言。在非英语语言环境下，它会定位原始英文手册页，将 roff 源码发送给兼容 OpenAI 格式的对话补全 API，缓存译文并通过 `man` 显示。译文保留原始章节结构和 groff 宏。

## 功能特性

- **语言环境检测**：检测系统语言环境，仅在非英语环境下触发翻译。
- **自动翻译**：通过兼容 OpenAI 格式的 API 翻译正文，同时保留命令名、选项、语法和示例。
- **OpenAI 兼容 API**：使用标准的 `/chat/completions` 和 `/models` 接口，可通过自定义基础 URL 接入 OpenAI 或其他兼容服务。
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
- 兼容 OpenAI 格式服务的 API 密钥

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

### 设置模型和 API 密钥

```bash
# 列出可用模型
woman model list

# 设置当前模型
woman model set-model <model-name>

# 设置 API 密钥
woman model set-key your-api-key-here

# 可选：设置自定义的 OpenAI 兼容 API 基础 URL
# 默认为 https://api.openai.com/v1
woman model set-url https://your-api.example/v1
```

### API 兼容性

配置的基础 URL 使用以下接口：

- `POST /chat/completions`：用于翻译
- `GET /models`：用于 `woman model list`

请求使用 OpenAI 对话补全格式，并通过 `Authorization: Bearer <api-key>` 认证。支持流式响应和普通 JSON 响应。

### 查看当前配置

```bash
woman model show
```

示例输出：

```text
Active Model: <model-name>
API URL:      https://api.openai.com/v1
API Key:      sk-••••••••abcd
```

## 开发

### 运行测试

```bash
cargo test
```

## 许可证

<p><a href="LICENSE">MIT 许可证</a></p>
