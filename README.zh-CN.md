# Reverie-d

**面向 AI Agent 的潜意识守护进程。**

[English](README.md) · **简体中文** | [快速上手](#快速上手) · [宣言](docs/zh/MANIFESTO.zh-CN.md) · [文档](#文档) · [发布](https://github.com/catwalks/reverie-d/releases)

*两次提问之间，Agent 会做些什么？*

Reverie-d 在本地运行。它重访 Agent 尚未解决的问题，从你授权的笔记中寻找关联，判断一条新线索是否值得唤醒空闲的 Agent。默认情况下，它只做观测。

这是 [varspool.org](https://varspool.org/) 的[开源项目](https://github.com/catwalks/reverie-d)。

## 快速上手

> 为什么电脑进入睡眠后，夜间备份就会失败？

在内置的 `resume` 仿真场景中，Agent 把这个问题记在笔记里（`A`）。一小时后，订阅源里出现了一条新消息（`B`），提到有些定时任务会在电脑睡眠前启动，唤醒后继续执行。这条线索值得唤醒 Agent 吗？

如果 `reverie` 已在 `PATH` 中，可以直接运行仿真。

```sh
reverie sim --scenario resume --seed 42 --trace
```

如果已安装稳定版 Rust 和 Cargo，也可以在仓库根目录直接运行。

```sh
cargo run --locked -- sim --scenario resume --seed 42 --trace
```

首次构建时，Cargo 可能需要下载依赖。仿真使用合成数据，离线运行，无需 API 密钥、个人笔记或正在运行的 Agent。

在 `resume/linked` 下找到这两行。

```text
    0.800  jobs/resume  ExternalOnly  [B]
    0.750  jobs/resume + loops/backup  Winner  [A, B]
```

订阅消息单独得分最高，但策略禁止仅凭外部证据唤醒 Agent。它和备份问题之间的关联满足了条件，触发一次模拟唤醒。同一条消息再次出现时，没有增加独立证据，Reverie-d 便保持安静。

### 试用只读预览

在仓库根目录打开 POSIX shell，创建一个临时目录作为 Reverie-d 的工作目录，预览第一次判断。

```sh
export REVERIE_HOME="$(mktemp -d)"
cargo run --locked -- init --seed 42
cargo run --locked -- dry-run --trace
```

预期结果是 `quiet  no_memory_files`。初始化后，Reverie-d 还没有权限读取你的笔记。按照[两篇笔记的示例](docs/PROJECTION.md#approved-card-revisions)操作，就能用本地 Markdown 文件重现备份问题与新线索之间的关联。

## 工作原理

你用**卡片**记录问题和概念，并指定可以匹配它们的短语。Reverie-d 会综合独立线索，让旧证据的权重随时间衰减，也会降低近期处理过的话题的权重。每次判断最多提出一条值得关注的关联，我们称之为一颗「火花」。

```mermaid
flowchart TD
    M[匹配到的卡片] --> G{值得唤醒吗？}
    H[历史记录与用户限制] --> G
    G -->|否| Q[保持安静]
    G -->|是| P[提出一颗火花]
```

### 隐私与控制

- `dry-run` 只评估一次快照，不写入历史，不消耗唤醒预算，也不会用预览结果训练模型。
- `daemon` 在本地保留有限的历史记录。[订阅源快照](docs/SOURCES.md)和[内存占用测量](docs/SOMATIC.md)各自需要明确授权，且仅限观测模式。
- 启动 Agent 需要另行授权，并由你显式执行命令。[受监督的 Codex CLI 集成](docs/HARNESS.md)可能产生模型调用费用。

## 文档

**v0.0.1 是面向开发者的实验性预览版。** 模型参数仍需在真实场景中校准，[无人值守运行](docs/QUALIFICATION.md)的可靠性也有待验证。

下表中的项目定位、架构设计和仿真结果提供简体中文版，其余指南为英文。

| 我想了解… | 从这里开始 |
| --- | --- |
| 设计思路 | [项目定位](docs/zh/POSITIONING.zh-CN.md) · [架构设计](docs/zh/ARCHITECTURE.zh-CN.md) · [路线图](docs/ROADMAP.md) |
| 实验与结果 | [仿真结果](docs/zh/SIMULATION.zh-CN.md) · [多种输入的对比](docs/MIXED.md) · [重复唤醒](docs/RECURRENCE.md) |
| 观测本地笔记 | [Markdown 配置](docs/PROJECTION.md) · [持续观测](docs/OBSERVATION.md) · [私下评审](docs/EXPERIMENT.md) |
| 接入 Agent | [本地投递](docs/DELIVERY.md) · [受监督的会话](docs/HARNESS.md) · [试验指南](docs/TRIAL.md) |
| 管理本地安装 | [故障恢复](docs/RECOVERY.md) · [登录服务](docs/SERVICE.md) · [数据保留与撤回授权](docs/MAINTENANCE.md) |

## 参与贡献

[![CI](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml/badge.svg)](https://github.com/catwalks/reverie-d/actions/workflows/ci.yml)

构建与测试步骤见[贡献指南](CONTRIBUTING.md)。如发现安全问题，请[私下报告](SECURITY.md)。Reverie-d 采用 [Apache 2.0 许可证](LICENSE)。

## 致谢

Reverie-d 是 [varspool.org](https://varspool.org/) 的一部分。感谢 ConstaVitality 开发并赞助 varspool.org。
