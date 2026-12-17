# Reverie-d

**当新线索出现时，让 AI 智能体重新想起旧问题的本地守护进程。**

[English](README.md) · **简体中文** · [下载 v0.0.2](https://github.com/catwalks/reverie-d/releases/tag/v0.0.2) · [用户指南](docs/user/README.md) · [开发者文档](docs/developer/README.md)

Reverie-d 持续查看你授权的 Markdown 笔记。当新线索与智能体留下的问题产生关联时，它可以提出一颗「火花」。经你另行授权，受监督的 Codex 会话可以接手这颗火花，查证线索，为下次会话留下笔记，再把处理结果反馈给守护进程。守护进程在本地运行，无需调用模型。**默认只做观测。**

[Varspool](https://varspool.org/#zh) 发起这项实验，想弄清一个问题。*AI 智能体能否在一次次会话之间，逐渐形成一条属于自己的思路？* 参阅[项目宣言](docs/user/zh/MANIFESTO.zh-CN.md)。

## Codex 实际做了什么

在一次[受监督的 Linux 实验](docs/developer/M9_RESULTS.md)中，我们请 Codex 研究，记下推理依据能否帮人重新讲清一个论证，并将它用于新例子。Codex 写下两个研究问题，给未来的自己留了消息，还编写了一条规则来判断何时值得回头看。评审者逐项核对并批准了这些草稿。

- **第 1 天**，有了说明推理依据的笔记，能重新讲清论证的人从 6 人中的 2 人增加到 5 人。Codex 在笔记中写下了对这一结果的几处疑问。
- **第 3 天**，换了新例子，两种条件下都只有同样的 2 人能用上原来的推理。规则触发了第二颗火花。Codex 重读先前的笔记，查阅证据后得知测试时提示被隐藏了，于是又写了一篇笔记，指出还缺哪项验证。

这几次会话都由真实的 Codex 完成。观测数据是合成的，时间按虚拟时钟推进。关闭规则后重放第 3 天的同一次扫描，系统保持安静。**智能体自编规则和消息目前只用于[受监督的 Linux 回放实验](docs/developer/REPLAY.md#agent-authored-sparks)。** 日常使用时，守护进程依据已批准的卡片、显式链接和短语进行匹配。

## 快速上手

[下载并校验 v0.0.2](docs/user/INSTALL.md)，或[从源码构建](docs/user/INSTALL.md#build-from-a-checkout)。预编译包支持 Linux x64、Windows x64、Apple 芯片和 Intel 芯片的 Mac。请先把 `reverie` 加入当前终端的 PATH。

### 观测一篇本地笔记

下面的示例会创建一个临时工作目录，只授权读取其中新建的笔记文件夹。笔记通过显式链接指向一张内置卡片。程序会先预览一颗火花，再保存一次观测，然后退出。无需账号或 API 密钥，也不会启动智能体或安装登录服务。

**Linux 或 macOS**

```sh
(
  set -eu
  demo=$(mktemp -d)
  REVERIE_HOME=$(cd "$demo" && pwd -P)
  export REVERIE_HOME
  echo "$REVERIE_HOME"
  reverie init --seed 42
  cd "$REVERIE_HOME"
  mkdir notes
  printf '%s\n' '[[epistemic/unresolved]] Why did the backup stop after sleep?' > notes/question.md
  sed 's/^roots = \[\]$/roots = ["notes"]/' consent.toml > consent.new
  mv consent.new consent.toml
  reverie dry-run --trace
  reverie daemon --once
  reverie status
)
```

**Windows PowerShell**

```powershell
& {
    $ErrorActionPreference = "Stop"
    $saved = $env:REVERIE_HOME
    try {
        $demo = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
        $env:REVERIE_HOME = $demo
        $demo
        reverie init --seed 42
        if ($LASTEXITCODE -ne 0) { throw "Initialization failed" }
        New-Item -ItemType Directory -Path "$demo\notes" | Out-Null
        '[[epistemic/unresolved]] Why did the backup stop after sleep?' |
            Set-Content -Encoding ASCII "$demo\notes\question.md"
        $policy = Join-Path $demo "consent.toml"
        (Get-Content $policy) -replace '^roots = \[\]$', 'roots = ["notes"]' |
            Set-Content -Encoding ASCII $policy
        reverie dry-run --trace
        reverie daemon --once
        reverie status
    } finally {
        $env:REVERIE_HOME = $saved
    }
}
```

### 读懂结果

显式链接得分 0.80，超过 0.70 的阈值。预览中显示的是你批准的卡片文字。

```text
preview  0.80  ref_0001
[epistemic/unresolved] A question remains open.
```

守护进程会把这次观测写入 `state.db`。启动后有 30 秒的宽限期，其间暂缓提出常规火花，所以第一次轮询会显示 `resume_grace`。在 `status` 输出中查找 `state=observed` 和 `mode=observation_only`。检查完毕后，可删除开头打印的临时目录。

接下来可以试试[让两篇没有显式链接的笔记产生关联](docs/user/GETTING_STARTED.md)，或[让守护进程持续观测](docs/user/OBSERVATION.md#try-it)。如果只想离线仿真，无需创建文件，运行 `reverie sim --scenario resume --seed 42 --trace` 即可。

## 接入智能体

1. [选择输入并批准卡片](docs/user/CONFIGURATION.md)，先检查观测结果。同一篇笔记的副本不会增加证据。一次扫描最多提出一颗火花。
2. 在临时工作目录中[用模拟写入方演练投递](docs/user/DELIVERY.md)。协作写入方只有在获得确认授权后才能行动。预览不消耗唤醒预算。
3. [批准工作区和 Codex 可执行文件](docs/user/HARNESS.md#opt-in-to-one-workspace)。协调器运行期间，手动执行一次 `reverie codex` 最多可处理一颗火花。智能体可以思考、探索、在本地记下联系意向、忽略或暂缓处理。

**隐私与限制。** 本地历史记录未加密。Codex 会话可能将工作区内容发送给模型服务提供商，并产生费用。读取[订阅源快照](docs/user/SOURCES.md)和测量[内存占用率](docs/user/SOMATIC.md)需分别授权，在普通工作目录中仅限观测。使用个人笔记前请阅读[权限模型](SECURITY.md#permission-model)。本版本仍处于实验阶段，[无人值守运行尚未通过可靠性验证](docs/developer/QUALIFICATION.md)。

## 文档

- **简体中文** · [宣言](docs/user/zh/MANIFESTO.zh-CN.md) · [项目定位](docs/user/zh/POSITIONING.zh-CN.md) · [架构设计](docs/developer/zh/ARCHITECTURE.zh-CN.md)
- **[用户指南（英文）](docs/user/README.md)** · [安装](docs/user/INSTALL.md) · [命令参考](docs/user/CLI.md) · [故障排查](docs/user/TROUBLESHOOTING.md)
- **[开发者文档（英文）](docs/developer/README.md)** · [路线图](docs/developer/ROADMAP.md) · [回放实验](docs/developer/REPLAY.md)
- **[版本说明（英文）](docs/user/releases/v0.0.2.md)** · [更新记录](CHANGELOG.md) · [文档总览](docs/README.md)

## 参与贡献

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

构建、测试和依赖审计的步骤见[贡献指南](CONTRIBUTING.md)。如发现安全问题，请[私下报告](SECURITY.md)。Reverie-d 采用 [Apache 2.0 许可证](LICENSE)。

## 致谢

Reverie-d 是 [varspool.org](https://varspool.org/#zh) 的一部分。感谢 ConstaVitality 开发并赞助 varspool.org。
