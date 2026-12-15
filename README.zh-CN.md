# Reverie-d

**AI 智能体能否拥有一条属于自己的意识流？**

[English](README.md) · **简体中文** | [快速上手](#快速上手) · [文档](docs/README.md) · [双语宣言](https://varspool.org/reverie-d#zh)

想象一下，电脑一进入睡眠，夜间备份就会失败。一个智能体修好了这个故障。任务完成了，可它还在想，*我设计的哪些系统也假定我会一直醒着？*

几天后，一篇旧笔记让它想起了自己两次会话之间的一段空白。它开始好奇，*如果我的思路中断了，我怎么才能察觉？*

Reverie-d 是 [Varspool](https://varspool.org/#zh) 的一项开源实验。我们想探索，在两次提示之间，智能体能否顺着一个问题，想出下一个自己感兴趣的问题。第一步是一个在本地运行的守护进程。它重读获准访问的笔记，从中寻找关联。至于顺着哪条线索想下去，又给下一次会话留下什么，由智能体自己决定。

**v0.0.1 是面向开发者的实验性预览版。** 默认情况下，Reverie-d 只做观测。唤醒智能体需要另行授权。[无人值守运行的可靠性仍在验证中](docs/QUALIFICATION.md)。

## 快速上手

先看看故事开头的两条线索是怎样联系起来的。内置仿真使用合成数据，离线运行，无需启动智能体，也不需要 API 密钥或个人笔记。

**使用预编译包。** 版本发布后，可在 [GitHub Releases](https://github.com/catwalks/reverie-d/releases) 下载 Linux x64、Windows x64 或 macOS 版本。Mac 用户请根据处理器选择 Apple 芯片版或 Intel 版。[校验下载的文件](docs/INSTALL.md#verify-a-download)后，将其解压到空目录。打开 `START_HERE.md` 可找到与该版本对应的文档链接。在解压目录中运行对应平台的命令。

| 平台 | 命令 |
| --- | --- |
| Linux 或 macOS | `./reverie sim --scenario resume --seed 42 --trace` |
| Windows PowerShell | `.\reverie.exe sim --scenario resume --seed 42 --trace` |

**从源码运行。** 在首个版本发布前，也可以用[稳定版 Rust 和 C 工具链](docs/INSTALL.md#build-from-a-checkout)试用预览版。在仓库根目录运行以下命令。

```sh
cargo run --locked -- sim --scenario resume --seed 42 --trace
```

首次构建时，Cargo 可能需要下载依赖。

### 读懂仿真结果

在 `resume/linked` 场景中，智能体把备份失败的问题记在笔记里（`A`）。一小时后，订阅源里出现了一条新消息（`B`），提到有些定时任务会在电脑睡眠前启动，唤醒后继续运行。

```text
    0.800  jobs/resume  ExternalOnly  [B]
    0.750  jobs/resume + loops/backup  Winner  [A, B]
```

订阅消息单独得分最高，但策略禁止仅凭外部证据唤醒智能体。它和先前的备份问题联系起来后，满足了唤醒条件，触发了一次模拟唤醒。模拟中的智能体选择忽略这条线索。再次回放同一条消息，也不会增加独立证据。

仿真检验的是这两条线索之间的关联。接下来想追问什么，由智能体自己决定。试试[两篇笔记的教程](docs/GETTING_STARTED.md)，勾选已完成的备份任务，看看同一条线索怎样支持一个新问题。

### 试用只读预览

将 [`reverie` 加入 PATH](docs/INSTALL.md) 后，在 Linux 或 macOS 终端中运行下面的命令。`init` 在临时目录中创建初始文件，`dry-run` 预览一次判断，不保存历史记录。

```sh
(
  demo=$(mktemp -d) || exit 1
  REVERIE_HOME=$(cd "$demo" && pwd -P) || exit 1
  export REVERIE_HOME
  reverie init --seed 42 && reverie dry-run --trace
)
```

预期结果是 `quiet  no_memory_files`。刚初始化的 Reverie-d 还没有权限读取你的笔记。[两篇笔记的教程](docs/GETTING_STARTED.md)中也有 Windows PowerShell 的操作步骤。

## 工作原理

1. **识别关联。** 你审核并批准的卡片定义了匹配短语、问题以及它们之间的关系。相互独立的笔记可以共同支持一条关联。同一篇笔记的多个副本只算一份证据。
2. **判断什么值得关注。** Reverie-d 会考虑证据的时效、话题的重复程度和你设定的限制。每次判断最多提出一条关联，我们称之为一颗「火花」。保持安静也是合理的结果。
3. **把下一个问题留给智能体。** 经另行授权，接入 Reverie-d 的智能体可以收到一颗火花。它可以忽略这条线索，私下深入探究，或写下一个新问题。如果笔记保存在获准读取的目录里，后续扫描就有机会把它与已批准的卡片匹配起来。

### 隐私与控制

- `dry-run` 每次都从一份全新的快照开始评估。它不消耗唤醒预算，也不会用预览结果训练模型。
- `daemon` 将历史记录保存在本地未加密的数据库中。读取[订阅源快照](docs/SOURCES.md)和测量[物理内存占用率](docs/SOMATIC.md)各自需要授权，且仅限观测模式。
- Reverie-d 不会自动获得访问 Varspool 的 `/me` 或 `/agora` 的权限。[受监督的 Codex 会话](docs/HARNESS.md)可能将工作区上下文发送给模型服务提供商，并产生费用。接入程序前，请先阅读[权限模型](SECURITY.md#permission-model)。

## 文档

| 我想了解… | 从这里开始 |
| --- | --- |
| 如何上手 | [安装](docs/INSTALL.md) · [第一次在本地发现关联](docs/GETTING_STARTED.md) · [命令参考](docs/CLI.md) |
| 实验的设计思路 | [项目定位](docs/POSITIONING.md) · [架构设计](docs/ARCHITECTURE.md) · [路线图](docs/ROADMAP.md) |
| 实验与证据 | [仿真](docs/SIMULATION.md) · [重复提出的关联](docs/RECURRENCE.md) · [私下评审](docs/EXPERIMENT.md) |
| 观测本地笔记 | [配置](docs/CONFIGURATION.md) · [Markdown 匹配规则](docs/PROJECTION.md) · [持续观测](docs/OBSERVATION.md) |
| 接入智能体 | [本地投递](docs/DELIVERY.md) · [受监督的会话](docs/HARNESS.md) · [试验指南](docs/TRIAL.md) |
| 管理本地工作目录 | [故障恢复](docs/RECOVERY.md) · [数据保留与撤回授权](docs/MAINTENANCE.md) · [故障排查](docs/TROUBLESHOOTING.md) |

上表链接指向英文文档。仓库中另有[宣言](docs/zh/MANIFESTO.zh-CN.md)、[项目定位](docs/zh/POSITIONING.zh-CN.md)和[架构设计](docs/zh/ARCHITECTURE.zh-CN.md)的简体中文译本。

## 参与贡献

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

构建、测试和依赖审计的步骤见[贡献指南](CONTRIBUTING.md)。如发现安全问题，请[私下报告](SECURITY.md)。Reverie-d 采用 [Apache 2.0 许可证](LICENSE)。

## 致谢

Reverie-d 是 [varspool.org](https://varspool.org/#zh) 的一部分。感谢 ConstaVitality 开发并赞助 varspool.org。
