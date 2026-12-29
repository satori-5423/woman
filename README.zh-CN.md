<h1 align="center">woman — AI 手册页翻译工具</h1>

<p align="center"><a href="README.md">English</a> | <strong>中文</strong></p>

**woman** 是 `man` 的替代命令，可通过大语言模型（LLM）将英文手册页翻译成目标语言。在非英语语言环境下，它会定位原始英文手册页，提取标题、正文、宏参数、标签和原样输出行中的文本片段，连同相关 roff 源码（小页面为完整源码，大页面则拆分为带对应源码摘录的有限分块）发送给所配置的提供商，再由代码重新拼装 roff 结构、缓存译文并通过 `man` 显示。译文保留原始章节结构和 groff 宏。

## 功能特性

- **语言环境检测**：检测系统语言环境，仅在非英语环境下触发翻译。
- **自动翻译**：由模型逐片段判断是翻译，还是保留命令名、选项、语法、示例和排版结构。
- **保留格式的翻译**：将文本片段连同原始 roff 作为只读上下文交给模型，大页面会拆分为带对应源码摘录的有限分块，并在分块之间共享术语表；模型省略的片段按原字节保留，由代码重新拼装 roff 宏、转义、表格、代码块和布局。
- **提供商预设**：内置 OpenAI 兼容、DeepSeek、Ollama、OpenCode Go 和 OpenCode 配置及默认值。
- **纯文本缓存**：将译文以未压缩文件保存，重复查询时可直接读取。
- **CJK 排版**：避免两端对齐时 CJK 文本出现过大间距，并在 CJK 标点处拆分过长行。
- **本地化命令行消息**：使用构建时嵌入的 gettext 风格 PO 翻译目录。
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
- libsecret（`secret-tool`），用于将 API 密钥保存到系统密钥环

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

## 帮助

`woman --help` 会通过 `man` 打开 woman 内置手册页。中文语言环境显示中文页，其他语言环境显示英文页。模型命令也支持同样方式，例如 `woman model --help` 或 `woman model set-key --help`。

```bash
woman --help
woman --version
```

## 重新翻译

默认会复用已有的翻译缓存。使用 `--retranslate` 可以忽略缓存、重新翻译并覆盖缓存文件：

```bash
woman --retranslate ls
woman --retranslate -w ls
```

## 配置

woman 的配置文件位于 `~/.config/woman/config.json`，不存在时会自动创建默认配置。API 密钥通过 `secret-tool` 保存在系统密钥环中，不会写入配置文件；已有的明文 `api_key` 字段会自动迁移到密钥环。

### 设置提供商、模型和 API 密钥

```bash
# 列出可用模型
woman model list

# 选择提供商：openai、deepseek、ollama、opencode-go 或 opencode
woman model set-provider deepseek

# 设置当前模型
woman model set-model <model-name>

# 将 API 密钥保存到系统密钥环（从标准输入读取）
printf '%s' "$API_KEY" | woman model set-key

# 可选：覆盖提供商的默认 API 基础 URL
woman model set-url https://your-api.example/v1
```

`woman model list` 会缓存获取到的模型 ID，供 Fish 补全 `woman model set-model` 使用。

切换提供商会将当前模型、API URL、思考选项和 Ollama 上下文重置为默认值。系统密钥环中的密钥按提供商分别保留。

### 提供商

| 提供商 | ID | 默认 API URL | 凭据 |
| --- | --- | --- | --- |
| OpenAI 兼容 | `openai` | `https://api.openai.com/v1` | 需要 API 密钥 |
| DeepSeek | `deepseek` | `https://api.deepseek.com/v1` | 需要 API 密钥 |
| Ollama | `ollama` | `http://127.0.0.1:11434/v1` | 可选 |
| OpenCode Go | `opencode-go` | `https://opencode.ai/inference/go/openai/v1` | API 密钥或 OpenCode CLI 登录 |
| OpenCode | `opencode` | OpenCode CLI | OpenCode CLI 登录或免费模型 |

`opencode` 提供商会调用 `opencode run`，并在每次翻译完成后删除临时 OpenCode 会话。

### 思考选项

以下设置适用于 `deepseek` 或 `opencode-go` 提供商：

```bash
woman model set-thinking enabled        # 或：disabled
woman model set-effort low              # low | high | max
```

### Ollama 选项

Ollama 请求使用原生 `/api/chat` 接口，默认上下文长度为 16384，并关闭思考输出。处理较长手册页时可增大上下文长度：

```bash
woman model set-context 32768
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

OpenAI 兼容 HTTP 提供商使用相对于基础 URL 的以下接口：

- `POST /chat/completions`：用于翻译
- `GET /models`：用于 `woman model list`

Ollama 使用 `POST /api/chat` 翻译，并通过 `GET /v1/models` 获取模型列表。存在 API 密钥时，请求通过 `Authorization: Bearer <api-key>` 认证。

## 开发

### 运行测试

```bash
cargo test
```

### 翻译

命令行消息通过 `tr(...)` 和 `tr_args(...)` 标记，翻译文本保存在 `po/` 目录下的
gettext 风格翻译文件中：

- `po/woman.pot`：消息模板
- `po/zh_CN.po`：简体中文翻译

翻译目录会在构建时嵌入二进制文件。修改消息字符串后，可运行以下命令重新生成模板：

```bash
scripts/update-translations.sh
```

要重新生成模板并将更新合并到现有 PO 文件，可运行：

```bash
scripts/update-translations.sh --merge
```

该脚本需要 GNU gettext 中的 `xgettext` 和 `msgmerge`。

## 许可证

<p><a href="LICENSE">MIT 许可证</a></p>
