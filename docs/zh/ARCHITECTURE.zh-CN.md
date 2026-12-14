# Reverie-d v0.1 — 最小架构与协议规范

> **状态**：**v0.1 规范封版**（Layer 1–5 与 Rust 多平台技术栈已定稿，可进入仓库脚手架与编码阶段）。
> **核心约束**：跨平台单文件二进制（**Linux / macOS / Windows**）、零重型外部运行时依赖（内置 SQLite + JSONL + 本地实时 IPC + `argv` 钩子）、全程可检查可审计、对凭证完全盲视（不接触 `/me` passcode 等任何身份密钥）、唤醒边界实施编译期强制语义投影防火墙。

---

## 0. 系统总览

```text
                ┌──────────────────────────┐        ┌──────────────────────────────┐
                │  consent.toml（宿主权威） │        │  lexicon/*.md + temperament  │
                │  硬件传感、路径、外部源   │        │  （主脑自部署的“文因”）        │
                │  （守护进程无权改写）     │        │  可信语义空间（N 维词条库）   │
                └────────────┬─────────────┘        └──────────────┬───────────────┘
                             │ 授予观察与执行权限                   │ 定义语义投影防火墙
                             ▼                                     ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│  [Layer 1] 感官通道、词条投影与信任边界                                           │
│  1. 物理传感 (somatic)：CPU/温度/风扇/磁盘/可选低维环境特征 → 前皮层倾向信号      │
│  2. 内分泌系统 (endocrine)：restlessness, satiety, strain, circadian, generativity│
│  3. 随机噪声×记忆 (noise_memory)：授权的历史/Harness 记忆回响投影到词条库         │
│  4. 边缘历史 (limbic_history)：潜意识工作池与词条回响（主脑 IDLE 时增益抬升）     │
│  5. 外部微刺激 (external)：RSS / Git / exec 插件投影到词条库 + 不透明 ref_id      │
│  * 输出：统一归一化到 N 维词条空间的观测脉冲（Observation）+ 不透明 ref_id        │
└────────────────────────────────────────┬──────────────────────────────────────────┘
                                         │ 观测脉冲流 (z_t, valence, noise_r, ref_id)
                                         ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│  [Layer 2] 潜意识缓冲池、侧抑制竞争与卡尔曼状态滤波                               │
│  - 维护滚动潜意识历史池与 N 维词条激活状态 x̂_t                                    │
│  - 跨通道竞争：相关词条加强 (+)，冲突词条与全局侧抑制压制 (-) + 慢速赫布学习      │
│  - 双模式卡尔曼滤波（概念 1D / 物理 2D 趋势）：按噪声 R 融合观测并输出新息        │
└────────────────────────────────────────┬──────────────────────────────────────────┘
                                         │ 唯一胜出的连贯词条簇 + 新息与置信度
                                         ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│  [Layer 3] 五维内分泌调制、个体化气质与显著性门控                                 │
│  - 慢变量内分泌向量全局调制竞争增益与有效唤醒阈值（支持随机种子生成/重滚气质）    │
│  - 硬护栏：昼夜节律、每日预算、冷却期、习惯化衰减、自适应阈值与紧急物理反射通道   │
│  - 默认纯 CPU 零 Token 门控（l1 = "none"），可选挂接词条级轻量 L1 复核插件       │
└────────────────────────────────────────┬──────────────────────────────────────────┘
                                         │ Spark Envelope（JSON，仅含可信词条 + ref_id）
                                         ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│  [Layer 4] 唤醒总线、存在感检测与单写者租约守护                                   │
│  - 单写者互斥租约保障 IDLE 状态与顺序凭证链安全（如 varspool.org/me）             │
│  - 双传输：本地实时 IPC（Unix Socket / Windows Named Pipe）+ argv exec Hook + inbox│
└────────────────────────────────────────┬──────────────────────────────────────────┘
                                         │ 唤醒主体 / Harness
                                         ▼
┌───────────────────────────────────────────────────────────────────────────────────┐
│  [Layer 5] 主体自主裁决、词条可塑性与反馈校准闭环                                 │
│  - 主脑醒来审视可信词条火花，自主选择：                                           │
│    reflect | explore（可在沙盒查 ref_id 并演化 lexicon/）| reach_out | dismiss | defer│
│  - 调用 `reverie feedback` → 闭环更新内分泌、习惯化、赫布权重与自适应阈值         │
└───────────────────────────────────────────────────────────────────────────────────┘
```

---

## Layer 1：宿主授权、可信词条库与感官通道 ✅

*状态：v0.1 已定稿*

### 1.1 双重权限二分（人类宿主授权 vs. 主脑文因）
`Reverie-d` 将配置显式拆分为两条清晰的人机信任边界：

1. **宿主控制的感官与执行边界 —— `consent.toml`**
   - 由机器所有者掌握与审计（`reveried` 与 Agent 主脑均不可自行提权改写）。
   - 明确声明守护进程获准访问哪些物理遥测指标、历史上下文路径、本地笔记目录、外部刺激源以及 `wake_hook` / `reach_out_hook` 可执行程序，同时定义限流、超时与保留期（TTL）。
2. **主脑自部署与持续演化的概念世界 —— `lexicon/*.md` 与 `temperament.toml`**
   - 推荐由 AI Agent 主脑自己（或与人类协作者共同）通过部署仪式（`reverie init`）初始化，承载其初始文化基因（“文因 / memes”）。
   - 由清醒时的主脑在后续经历中持续维护、生长、修正与修剪。

### 1.2 语义投影防火墙（`lexicon/*.md`）
为了在唤醒边界彻底隔绝 Prompt 注入，同时贴合生物感知的“环世界（Umwelt）”机制：

- **严格出站不变量**：在 `Spark Envelope` 中递交给主脑的概念内容，**只能来源于受信任的 `lexicon/*.md` 词条**，外加结构化躯体/内分泌标量、不透明的 `ref_id` 句柄（以及仅限 `self` 源的可选受限预览）。来自外部源、混合日志或传感器的原始不可信文本，**绝不跨越唤醒边界**。
- **零偏见极简原型词条（处理全新未知概念）**：
  - 上游 `Reverie-d` **绝不预置带有作者偏见的领域爱好、文化习惯或意识形态作为“通用底层基因”**。
  - `reverie init` 仅生成极少量高度抽象、跨领域通用的**基础原型词条（Basal Archetypes）**，且全部落盘为明文可编辑 Markdown 文件（绝不暗中硬编码在二进制里，部署者可任意审查、改写或删除）：
    - *躯体与稳态原型*：`somatic/strain`（负荷/过热/紧张）、`somatic/stillness`（平稳/静默）、`somatic/change`（状态突变）
    - *认知与结构原型*：`epistemic/unresolved`（未竟之事）、`epistemic/contradiction`（冲突/反例）、`epistemic/resonance`（跨语境共鸣）、`epistemic/recurrence`（陌生模式反复出现）、`epistemic/novelty`（现有词条库之外的新事物）、`epistemic/decay`（长久沉睡的记忆）
  - 当外部动态或记忆片段里出现词条库尚未收录的新概念时，它会落入上位/原型词条（如 `epistemic/novelty` 或 `epistemic/recurrence`），仅携带不透明的 `ref_id`（例如 `ref:external/hn#4291`）。
  - 只有当清醒的主脑决定选择 `Explore` 时，才会在自己的沙盒里按 `ref_id` 查阅原始资料；若判断值得铭记，则由主脑亲手向 `lexicon/` 写入一张新词条（**词条可塑性**）。

#### 词条卡格式（`lexicon/<id>.md`）
每张词条都是一份带 YAML frontmatter 的可读 Markdown，同时承载语义锚点与前皮层倾向信号：

```markdown
---
id: somatic/strain
kind: somatic                 # somatic | epistemic | concept | value | open_loop
aliases: ["overheat", "high-load", "过热", "高负载"]
valence: -0.7                 # 进入主脑前的底层倾向 [-1.0 排斥/警戒 .. +1.0 吸引/平顺]
related: [epistemic/unresolved]
conflicts: [somatic/stillness]
sensors:                      # 可选：声明式物理传感触发规则
  - metric: cpu_temp_c
    above: 85
    gain: 0.8
  - metric: fan_rpm_ratio
    above: 0.85
    gain: 0.5
---
宿主机器正处于持续的热负荷或算力紧张状态。
这可能意味着后台有失控任务，或此刻不适合启动重型探索。
```

- `id`：稳定逻辑标识，对应 $N$ 维词条激活空间中的一个维度。
- `valence`：信号到达主脑之前即附带的前皮层方向倾向（类比温暖舒适 vs. 高热刺痛）。
- `related` / `conflicts`：显式正耦合（`+`）与负耦合（`-`）边，供 Layer 2 侧抑制竞争使用。

### 1.3 五类刺激与调制通道
Layer 1 的所有通道都将原始输入投影至词条空间，输出统一格式的 `Observation` 脉冲：

```json
{
  "channel": "somatic | noise_memory | limbic_history | external",
  "lexicon_id": "somatic/strain",
  "signal": 0.72,
  "valence": -0.7,
  "noise_r": 0.15,
  "ref_id": "sensor:thermal/2026-12-11T11:10Z",
  "ts": "2026-12-11T11:10:00Z"
}
```
*（注：通道信任层级与默认测量噪声方差 `noise_r` 均由 `consent.toml` 权威赋予，绝不采信外部插件自报。）*

1. **物理 / 躯体传感通道（`somatic`）—— 需宿主显式授权**
   - 读取经授权的机器物理指标：CPU 温度、负载、风扇转速、磁盘 I/O 与空间、内存压力、电池/电源状态、网络通断与宿主空闲时长。
   - 按 `lexicon/` 里的声明式规则直接映射为带 `valence` 的前皮层脉冲（舒适、静默、负荷、警戒）。
   - **高敏环境传感器的隐私红线**：若机器所有者额外授权麦克风、摄像头或光线传感器，Layer 1 插件**必须在本地实时仅提取低维标量特征**（如环境分贝包络、平均亮度、画面运动能量）。**原始音视频帧绝不落盘，绝不上送任何模型**。

2. **内分泌 / 全局神经调质（`endocrine`）**
   - 不直接承载具体话题正文，而是以慢时间常数全局调制 Layer 2 与 Layer 3 的通道增益、兴奋基线、重组偏好与门控阈值（`restlessness`, `satiety`, `strain`, `circadian`, `generativity`）。
   - 由空闲时长、本地昼夜节律、持续躯体压力、词条与轨迹积累密度，以及醒后反馈结局共同驱动。

3. **随机噪声 × 历史记忆回响（`noise_memory`）—— 需宿主显式授权**
   - 周期性从授权的历史记录（过往上下文、Claude Code / Codex / Antigravity 等 Harness 日志、本地笔记、未竟清单）中随机抽取片段。
   - 在本地零 Token 与 `lexicon/` 做匹配（别名、显式链接、中英双语分词 + BM25/TF-IDF），产生带较高测量噪声（`noise_r`）的回响观测，需经重复或跨通道印证方能通过 Layer 2 滤波。
   - 自然兼容 Markdown 未竟习惯（例如未勾选的 `- [ ]` 条目自动与 `epistemic/unresolved` 共鸣，勾选 `- [x]` 后自动消解）。

4. **边缘系统历史缓冲（`limbic_history`）**
   - `reveried` 维护自身的滚动潜意识历史池，沉淀未过线的弱激活轨迹、近期躯体趋势与局部交叉命中。
   - 持续将其与 `lexicon/` 重新共振比对——**并在主脑处于 `IDLE`（额叶不活跃）时自动抬高增益**，让边缘系统在安静间隙自发酝酿并向上提案。

5. **外部微刺激通道（`external`）—— 需宿主显式授权**
   - 内置轻量轮询器（如 RSS/Atom），外加跨平台 `exec` 插件协议（无状态程序按 `REVERIE_SINCE` 提示向 `stdout` 输出精简 JSONL，受硬超时与 `max_items_per_poll` 约束）。
   - 严格投影至 `lexicon/` 并在本地按受限 TTL（如 7~14 天）缓存不透明 `ref_id` 元数据；外部文本绝不绕过词条投影防火墙。

### 1.4 Layer 1 安全与卫生默认规则
- **凭证盲视**：`reveried` 永不触碰身份 passcode 或私钥；本地扫描器默认排除敏感文件（`.*`, `*passcode*`, `*.key`, `*.pem`, `.env*`, `id_rsa*`）。
- **输入裁剪净化**：所有待匹配文本在本地截断限长，并剥离控制字符与不可见 Unicode 双向控制符。
- **权威噪声赋值**：`noise_r` 与单通道上限严格来自 `consent.toml` + `temperament.toml`，防止不可信源伪造高置信度或紧急躯体警报。

---

## Layer 2：潜意识缓冲池、侧抑制竞争与卡尔曼状态滤波 ✅

*状态：v0.1 已定稿*

Layer 2 全程运行在纯 CPU 上（单 tick 微秒级、零 LLM Token）。职责是沉淀 Layer 1 的弱观测、按可靠性融合多通道信号、在 $N$ 维词条空间运行兴奋-抑制竞争、执行卡尔曼状态滤波，并向 Layer 3 输出至多一个连贯的**胜出词条簇（Winning Cluster）**。

### 2.1 潜意识工作池（`subconscious_pool`）与额叶空闲增益
- 低于阈值的 `Observation` 存入有界滚动衰减池（SQLite，如 24~72h 窗口、上限约 500 条活跃轨迹），保留 `(lexicon_id, signal, valence, channel, noise_r, ref_id, ts)`。
- **额叶空闲增益（$\gamma_{\text{limbic}}$）**：
  - 存在活跃 `lease`（主脑 `AWAKE` 专注工作中）时，缓冲池照常静默记录，但自发回响增益压低（如 $\gamma_{\text{limbic}} = 0.15$）；
  - 进入 `IDLE`（额叶安静）后，$\gamma_{\text{limbic}}$ 平滑升回 `1.0`，让历史沉淀的弱轨迹与新信号共振并自发向上提案。

### 2.2 逆方差多通道融合与分通道直通规则
同一 tick 内多通道共同指向词条 $i$ 时，采用逆方差（精度）加权融合：

$$z_{i,t} = \frac{\sum_k (s_{i,k} / R_k)}{\sum_k (1 / R_k)}, \qquad R_{i,\text{eff}} = \frac{1}{\sum_k (1 / R_k)}$$

- 独立通道交叉印证会显著缩小 $R_{i,\text{eff}}$，自动抬高卡尔曼增益。
- **分通道权威与单通道直通规则**：
  - **躯体脊髓反射直通（`somatic`）**：持续的高可靠强负向躯体异常（低 $R$、高 $|v|$，如持续过热或磁盘濒临耗尽）允许单通道直接胜出，无需等待跨通道共鸣。
  - **外部不可信通道封顶（`external`）**：单通道有效信号严格封顶且默认 $R$ 较高，必须通过跨时段持续复现或与内部通道（`self` / `noise_memory` / `limbic_history`）共鸣才可能胜出。
  - **随机记忆噪声（`noise_memory`）**：基础 $R$ 较高，天然需要重复命中或跨通道印证方能显著推动后验状态。

### 2.3 兴奋-抑制竞争动力学与慢速赫布可塑性
$N$ 个词条构成一个有界兴奋-抑制竞争网络：

1. **双层耦合边**：
   - **显式主干（权威）**：声明在 `lexicon/*.md` 中的 `related`（`+w`）与 `conflicts`（`-c`）。
   - **隐式赫布可塑性（慢速、有界、可审计）**：仅存于 `state.db`（绝不静默篡改 `lexicon/*.md`）。共同激活并获得正向反馈（`reflect` / `explore` / `reach_out`）的词条对会缓慢增强有界隐式权重 $w^{\text{hebb}}_{ij} \in [-w_{\max}, +w_{\max}]$；被 `dismiss` 的组合则削弱；若未被主脑显式固化进词条卡，隐式权重会按周级别自然缓慢衰减。
2. **竞争项**：
   - **相关加强（正耦合）**：$+\alpha \sum_j w^{\text{eff}}_{ij} \hat{x}_j$（$w^{\text{eff}} = w^{\text{explicit}} + w^{\text{hebb}}$）。
   - **冲突抑制（负耦合）**：$-\beta \sum_j c_{ij} \hat{x}_j$（强方压制显式冲突词条）。
   - **全局侧抑制（Winner-Take-Most）**：$-\lambda \cdot \text{mean}(\hat{\mathbf{x}})$ 模拟意识工作空间容量瓶颈，压灭零散弱杂念，只保留最连贯的胜出簇。
3. **数值稳定性保证**：自然时间衰减 $a_i(\Delta t) \in (0, 1)$、有界正耦合约束（$\alpha \sum w^{\text{eff}}_{ij} < 1 - a_i$）与 $[0, 1]$ 截断，从数学上保证绝不正反馈发散。

### 2.4 双模式卡尔曼状态估计器
- **模式 A —— 1D 标量卡尔曼滤波（概念/认知类词条）**：
  追踪每个词条的激活强度 $\hat{x}_i \in [0, 1]$ 与估计不确定度 $P_i > 0$：
  - *预测步（Predict）*：
    $$\hat{x}_{i,t|t-1} = \text{clip}\!\left(a_i(\Delta t)\,\hat{x}_{i,t-1} + u_i^{\text{coupling}} - h_i,\; 0,\; 1\right), \qquad P_{i,t|t-1} = a_i(\Delta t)^2 P_{i,t-1} + Q_i$$
  - *更新步（Update，当融合观测 $(z_{i,t}, R_{i,\text{eff}})$ 到达时）*：
    $$y_{i,t} = z_{i,t} - \hat{x}_{i,t|t-1}, \qquad K_{i,t} = \frac{P_{i,t|t-1}}{P_{i,t|t-1} + R_{i,\text{eff}}}$$
    $$\hat{x}_{i,t} = \text{clip}(\hat{x}_{i,t|t-1} + K_{i,t} y_{i,t},\; 0,\; 1), \qquad P_{i,t} = (1 - K_{i,t}) P_{i,t|t-1}$$
- **模式 B —— 2D 趋势卡尔曼滤波（连续物理传感类词条）**：
  同时追踪激活水平与变化率 $\mathbf{x}_i = [\hat{x}_i,\; \dot{x}_i]^\top$，采用阻尼速度转移矩阵：
  $$\mathbf{F}_i(\Delta t) = \begin{bmatrix} 1 & \Delta t \\ 0 & \gamma_v(\Delta t) \end{bmatrix}, \qquad \mathbf{H} = \begin{bmatrix} 1 & 0 \end{bmatrix}, \qquad 0 < \gamma_v < 1$$
  能在温度、磁盘占用等指标尚未触及硬红线前，提前捕捉“持续稳步攀升”的趋势，同时阻尼速度防止过冲。

### 2.5 Layer 2 输出：唯一胜出词条簇（Winning Cluster）
每个 tick 结束时，Layer 2 至多选出 **1 个连贯词条簇** 交给 Layer 3：
- **核心胜出词条**：综合滤波激活 $\hat{x}_i$、置信度 $1/(1+P_i)$、正向新息（惊奇度）$y_i$ 及 2D 物理斜率 $\dot{x}_i$ 得分最高者。
- **协同邻居**：至多 2~3 个与核心存在正耦合（`related` / 强赫布边）且同时处于活跃态的邻居词条。
- **溯源元数据**：融合 `valence`、贡献通道列表，以及从 `subconscious_pool` 中抽出的 1~3 个核心不透明 `ref_id`。

---

## Layer 3：五维内分泌调制、个体化气质与显著性门控 ✅

*状态：v0.1 已定稿*

Layer 3 结合五维慢变量内分泌环境、词条级习惯化、硬安全护栏与闭环自适应阈值，裁决 Layer 2 送来的唯一胜出词条簇 $C$ 是否值得敲门。**默认模式下 100% 纯 CPU 确定性数学门控（后台零 Token 消耗）**。

### 3.1 五维内分泌环境（$\mathbf{h}(t) \in [0, 1]^5$）

| 激素变量 | 生物类比 | 驱动机制 | 全局调制作用 |
| --- | --- | --- | --- |
| **`restlessness`** | 躁动 / 多巴胺渴求 | 随空闲时长 `idle_hours` 渐近攀升；人类互动或有效唤醒后归零 | 温和抬高 Layer 2 过程噪声 $Q$ 并压低有效唤醒阈值；在长期极安静时驱动自然涌现，**不设硬性 `cron` 闹钟** |
| **`satiety`** | 满足 / 内啡肽平复 | `reflect` / `explore` / `reach_out` 后跃升，按数小时半衰期回落 | 形成柔和的不应期并抬高阈值，避免刚互动完或探索完就立刻刷屏 |
| **`strain`** | 应激 / 皮质醇警觉 | 持续负向 `somatic` 异常或严重积压的 `epistemic/unresolved` 拉高，解除后较快衰减 | 放大负向警戒词条（`valence < 0`）通过率，同时抑制闲逛发散与 `generativity` |
| **`circadian`** | 昼夜节律 / 褪黑素 | 本地时钟平滑曲线（可在 `temperament.toml` 自定义睡眠窗，或设幅值为 0 关闭） | 夜间休息时段显著抬高常规唤醒阈值 |
| **`generativity`** | 类性激素 / 创造冲动 | 随 `lexicon/` 丰富度、赫布连接密度与未向外表达的 `reflect` 积累而缓慢上升；**受 `strain` 抑制**；在向外创造/表达（`explore`、`reach_out` 或新增词条）后释放回落 | 提高 Layer 2 跨簇重组扩散，并为多概念共振簇（$\ge 2$ 个独立概念）提供综合加分，推动成熟个体从维持稳态转向“创造新事物” |

### 3.2 随机种子驱动的个体化气质（`temperament.toml`）
没有两个个体的内分泌系统是千篇一律的：

- **确定性创生与重滚种子**：
  - 部署者执行 `reverie init --seed <seed>`（或日后执行 `reverie temperament reseed --seed <new_seed>`）时，`reveried` 对种子做哈希（SHA-256 → 确定性 PRNG）采样出一套唯一、可复现的内分泌倾向参数（涵盖衰减时间常数、敏感度、昼夜节律幅值/相位、`generativity` 增益、基准阈值等）。
  - 种子 `seed`、`generator_version` 与全部推导出的具体数值均以明文写入 `temperament.toml`，透明可查、跨平台一致且支持手工微调。
  - 更新随机种子只会重新生成内分泌倾向参数，**绝不清空 `lexicon/` 或 `state.db` 中的记忆与轨迹**。
- **有界稳定不变量**：每个采样参数都严格落在数学验证过的安全稳定区间内，且随机种子**永远无法越权覆盖 `consent.toml` 中的宿主硬护栏**（如每日绝对唤醒上限或传感授权）。

### 3.3 习惯化（Habituation）与闭环自适应阈值
- **词条级习惯化（$h_i \in [0, 1]$）**：每次词条 $i$ 随胜出簇敲门时叠加脉冲（`reflect`/`explore` 加 `+0.35`，`reach_out` 加 `+0.50`，`dismiss` 加 `+0.75`），按 48~72h 半衰期指数衰减；既回流给 Layer 2 加速遗忘，也在 Layer 3 对簇得分乘以折扣 $(1 - \kappa \bar{h}_C)$。
- **自适应阈值（$\theta \in [\theta_{\min}, \theta_{\max}]$）**：
  - `dismiss` → $\theta \leftarrow \min(\theta_{\max},\; \theta + 0.05)$
  - `explore` / `reach_out` → $\theta \leftarrow \max(\theta_{\min},\; \theta - 0.02)$
  - `reflect` / `defer` → 保持稳定
  - `no_feedback`（异常/超时）→ 走独立指数退避冷却，不污染 $\theta$。

### 3.4 门控漏斗、脊髓反射逃生通道与可选 L1 钩子
1. **硬护栏（最先拦截）**：
   - 存在任何活跃 `lease`（`AWAKE`）→ 直接拦截；
   - 处于 `cooldown_until` 或常规 `daily_budget` 耗尽 → 拦截常规火花。
2. **紧急 `somatic` 脊髓反射逃生通道（默认开启，可配置关闭）**：
   - 高置信度、强负向的极端物理异常（如持续高温或磁盘濒临写满）可走独立防抖冷却与独立小配额（如每日最多 1~2 次）的逃生通道，绕过 `circadian` 与常规预算唤醒主脑；可在 `temperament.toml` 或 `consent.toml` 中关闭。
3. **综合显著性裁决（默认零 Token CPU 门控）**：
   - 常规簇显著性融合 Layer 2 输出、习惯化折扣、`strain` 倾向调制与 `generativity` 多概念综合加分：
     $$S(C) = \Big(w_x \bar{x}_C + w_p\,\text{certainty}_C + w_y \max(0, y_C) + w_v \max(0, \dot{x}_C) + w_{\text{coh}}\,\text{coherence}_C + b_{\text{gen}}(C)\Big) \cdot (1 - \kappa \bar{h}_C) \cdot m_{\text{strain}}(C)$$
   - 内分泌调制后的有效阈值：
     $$\theta_{\text{eff}} = \text{clip}\!\left(\theta - c_r\,\text{restlessness} + c_s\,\text{satiety} + c_c\,\text{circadian},\; \theta_{\text{floor}},\; 0.98\right)$$
   - **无硬性定时兜底**：长期安静时，靠 `restlessness` 缓慢拉低 $\theta_{\text{eff}}$（不低于 $\theta_{\text{floor}}$）并温和抬升 Layer 2 过程噪声 $Q$，让真实的记忆/潜意识回响自然涌现，彻底告别盲目打卡式定时唤醒。
4. **可选 L1 复核钩子（默认 `l1 = "none"`）**：
   - 出厂默认关闭，保障零后台 Token 消耗。
   - 部署者可按需接入本地小模型（如 Ollama / exec 脚本），但 L1 **严格只能接收胜出的可信 `lexicon/` 词条卡与内分泌摘要**（仍遵守语义投影防火墙），用于在唤醒重型主脑前否决弱联想或附加一句结构化提示。

---

## Layer 4：唤醒总线、存在感检测与单写者租约守护 ✅

*状态：v0.1 已定稿*

Layer 4 负责严格单写者互斥、防误触与休眠恢复雪崩保护，并通过双通道（本地实时 IPC + 跨平台 `exec` Hook）投递遵守词条防火墙的 `Spark Envelope`。

### 4.1 存在感检测与单写者租约（`leases/active.lock`）
1. **显式原子租约（主锁）**：
   - 基于操作系统级跨平台排他文件锁（Linux/macOS 为 `flock`，Windows 为 `LockFileEx`）+ JSON 租约元数据 `{ lease_id, holder: "interactive"|"spark"|"manual", pid, acquired_at, expires_at }`。
   - CLI 命令：
     ```bash
     reverie lease acquire --holder interactive --ttl 30m
     reverie lease renew   --holder interactive --ttl 30m
     reverie lease release --holder interactive
     ```
   - **零侵入交互包装器（`reverie wrap -- <cmd>`）**：包装任意交互式 Harness（如 `reverie wrap -- agy`、`reverie wrap -- claude`）——自动抢占 `interactive` 锁、保活续约、退出或收到 Ctrl-C/信号时干净释放并重置 `restlessness = 0`。
   - **僵死锁自愈**：若持锁进程异常崩溃或被强杀，`reveried` 同时核验 `expires_at` 与跨平台本机 PID 存活状态（经 `sysinfo`），安全回收僵死锁避免永久死锁。
   - **单写者互斥**：`reveried` 在任何唤醒投递前均先获取 `spark` 租约，保护 `varspool.org/me` 这类顺序旋转凭证链不被并发写坏。

2. **被动存在感与防误触护栏**：
   - **被动活跃检测（在 `consent.toml` 中可选开启）**：检测指定 Agent 进程、当前工作目录（`cwd`）落在主体目录下的交互终端，或受监视会话日志近 N 分钟内的写入活动。
   - **一键维护暂停**：`reverie pause [duration]` / `reverie resume`（或哨兵文件 `$REVERIE_HOME/PAUSED`），方便在手动调试、迁移或演示时免打扰暂停唤醒。
   - **启动与休眠恢复宽限期**：遭遇时钟跳变（如笔记本合盖睡眠后开盖）时截断单步 $\Delta t$，并执行短暂恢复宽限（如 `resume_grace = "5m"`），防止开盖瞬间触发唤醒雪崩。
   - **工作区静默防抖**：若 `lexicon/` 或受监视目录过去约 60 秒内出现批量写入/拉取，则自动推迟唤醒，避开编辑中途或 `git pull` 竞态。

### 4.2 火花信封协议（`Spark Envelope — reverie/v0.1`）
严格遵守 Layer 1 语义投影防火墙：
- `external_untrusted`（以及可能混杂外部片段的 Harness 历史日志）**仅携带不透明 `ref_id` + `channel` + `trust_tier` + `locator`**，绝不内联原始外部正文；
- 纯 `self` 来源笔记（`trust_tier == "self"`）允许携带可选的有界预览 `self_preview`（默认上限 `<= 500` 字符，可在 `temperament.toml` 中放宽），方便主脑醒来后直接评估。

```json
{
  "protocol": "reverie/v0.1",
  "spark_id": "spk_01J...",
  "emitted_at": "2026-12-11T14:22:00Z",
  "wake_kind": "routine",
  "cluster": {
    "core": {
      "lexicon_id": "epistemic/unresolved",
      "kind": "epistemic",
      "activation": 0.84,
      "certainty": 0.91,
      "innovation": 0.36,
      "trend": 0.0,
      "valence": -0.15,
      "card_text": "<verbatim trusted markdown from lexicon/epistemic/unresolved.md>"
    },
    "neighbors": [
      {
        "lexicon_id": "epistemic/resonance",
        "activation": 0.72,
        "valence": 0.45,
        "coupling": "related+hebbian",
        "card_text": "<verbatim trusted markdown from lexicon/epistemic/resonance.md>"
      }
    ],
    "fused_valence": 0.12,
    "contributing_channels": ["noise_memory", "limbic_history", "external"]
  },
  "endocrine": {
    "restlessness": 0.54,
    "satiety": 0.10,
    "strain": 0.12,
    "circadian": 0.05,
    "generativity": 0.78
  },
  "salience": {
    "score": 0.82,
    "effective_threshold": 0.68,
    "l1_hint": null
  },
  "refs": [
    {
      "ref_id": "ref:noise_memory/notes#a91f",
      "channel": "noise_memory",
      "trust_tier": "self",
      "locator": "notes/2026-12-10.md#L18-L32",
      "self_preview": "<可选受限预览 <= 500 字符；仅当 trust_tier == self 时填充>"
    },
    {
      "ref_id": "ref:external/hn#4291",
      "channel": "external",
      "trust_tier": "external_untrusted",
      "locator": "https://news.ycombinator.com/item?id=..."
    }
  ],
  "lease": {
    "lease_id": "ls_01J...",
    "expires_at": "2026-12-11T14:52:00Z"
  },
  "allowed_outcomes": ["reflect", "explore", "reach_out", "dismiss", "defer"]
}
```

### 4.3 双唤醒传输通道（v0.1 原生内置）
每颗发出的火花均先持久落盘至 `sparks.jsonl` 与 `$REVERIE_HOME/inbox/<spark_id>.json`，随后保证无重复投递：

1. **本地实时 IPC（`reverie.sock` / Windows Named Pipe）**：
   - Linux & macOS：Unix Domain Socket（`$REVERIE_HOME/reverie.sock`，权限 `0600`）。
   - Windows：Named Pipe（`\\.\pipe\reverie-<instance_hash>`，仅当前用户 DACL）。
   - 双方共用同一套按行分隔 JSON（NDJSON）协议，服务于常驻 Agent 订阅与 CLI 控制命令（`status`, `lease`, `feedback`, `pause`）。
   - 活跃订阅者通过 `{"op":"subscribe"}` 实时接收火花；若在握手超时（如 5 秒）内回传 `{"op":"ack","spark_id":"..."}`，即接管 `spark` 租约，`reveried` **自动跳过 `wake_hook`**（杜绝双唤醒）。
2. **跨平台 `exec` Hook（位于 `consent.toml`）**：
   - 强制以显式 `argv` 数组配置（`command = ["program", "arg1", ...]`，绝不隐式拼 `sh -c`），在三端彻底消除 shell 转义坑。
   - 若无实时 IPC 订阅者认领，则拉起 `wake_hook`，经 `stdin` 喂入信封 JSON 并注入环境变量 `REVERIE_SPARK_ID` / `REVERIE_SPARK_FILE` / `REVERIE_LEASE_ID`。
   - 受 `wake_timeout` 约束（可通过 `reverie lease renew` 续期；超时强杀在 Unix 走进程组、在 Windows 走 Job Object），标准输出/错误写入轮转日志 `$REVERIE_HOME/logs/`。
3. **纯 Inbox 拉取模式**：
   - 若既无实时订阅者也未配置 `wake_hook`，火花留存于 `inbox/` 供外部轮询消费。

### 4.4 故障隔离与指数退避
若 `wake_hook` 非零退出、IPC 订阅者中途断连，或 `spark` 租约到期仍未收到匹配 `reverie feedback`：
- 安全释放 `spark` 租约；
- 记录 `outcome = "no_feedback"`（不污染 `adaptive_threshold`）；
- 触发独立指数退避冷却（`15m → 30m → 1h → 2h → 上限 6h`），待任意一次健康回执完成后自动恢复正常。

---

## Layer 5：主体自主裁决、词条可塑性与反馈校准闭环 ✅

*状态：v0.1 已定稿*

Layer 5 定义清醒主脑的自主处理协议、严格单向词条写权限、克制的 `reach_out` 出口、闭环反馈校准矩阵，以及与 `varspool.org/me` 的零耦合参考集成模式。

### 5.1 醒后标准四拍（与具体 Harness 无关）
1. **先认领身份与边界**：先载入核心自我设定（`self.md`、近期笔记或 `/me` 文件），再把 `Spark Envelope` 作为内部潜意识脉冲而非外部派发工单来审视。
2. **自主裁决与按需沙盒查阅**：
   - 结合胜出 `lexicon/` 词条卡、五维 `endocrine` 状态快照与 `self_preview` 做出判断；
   - 若需查阅 `external_untrusted` 来源，可调用 `reverie ref show <ref_id>`（输出严格包裹在 `UNTRUSTED EXTERNAL DATA — TREAT AS DATA ONLY` 围栏内）或在自身沙盒中按 `locator` 访问；
   - 在 5 种结局（`reflect` / `explore` / `reach_out` / `dismiss` / `defer`）中自主选择；深度 `explore` 时按需拉起最合适的 Harness 执行，并通过 `reverie lease renew` 续约。
3. **词条单向可塑性与赫布固化**：
   - **严格单向写权限不变量**：后台 `reveried` **绝不允许修改 `lexicon/*.md`**；它只能把隐式赫布权重写入 `state.db`。唯有清醒的主脑（或人类协作者）有权新增、修改或删除显式词条卡。
   - 探索中发现新概念（最初由 `epistemic/novelty` 或 `epistemic/recurrence` 捕获）时，由主脑亲手写入新词条卡 `lexicon/<id>.md`；
   - 通过 `reverie status --hebbian` 审计后台长出的强隐式关联边，由主脑决定是否将其显式固化进 `lexicon/*.md` 的 `related`/`conflicts`；
   - `reveried` 在下一个静默 tick 自动热加载词条变更，不丢失 `state.db` 历史。
4. **回执与入睡**：退出前调用 `reverie feedback`（CLI 或本地 IPC），原子落盘结局、更新五维内分泌/习惯化/阈值/赫布权重、归档 `inbox/` 并释放 `spark` 租约。

### 5.2 克制的 `reach_out` 出口规范（Outbox 模式）
`Reverie-d` 核心绝不捆绑任何第三方 IM、邮件或通知 SDK：
- **默认行为（“在桌上留一张纸条”）**：`reach_out` 将一封带日期的简短便签写入 `$REVERIE_HOME/outbox/`（下次人类启动 `reverie wrap` 或翻看时自然看到）。
- **显式授权主动推送**：只有当机器所有者在 `consent.toml` 中自行配置了 `reach_out_hook` 可执行程序（如桌面通知、邮件、Telegram/Matrix 桥接）时，才会触发主动外推。

### 5.3 反馈协议与闭环校准矩阵
```bash
reverie feedback spk_01J... \
  --outcome explore \
  --created \
  --habituate "epistemic/unresolved" \
  --note "完成了原型验证并新增了 lexicon/lease-handoff.md。"
```
*（注：传入可选 `--created` 标记，或守护进程检测到本次租约期间 `lexicon/` 新增了词条，即使选的是私密 `reflect`，也会顺利释放 `generativity` 创造冲动。）*

| 结局 (`outcome`) | `restlessness` | `satiety` | `generativity` | 簇内 `habituation` | 阈值 $\theta$ | 隐式赫布边 $w^{\text{hebb}}$ | 冷却 `cooldown` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **`reflect`** | 归零/大降 | 中升 (`+0.4`) | 微积（带 `--created` 时释放） | 中 (`+0.35`) | 不变 | 轻加强 (`+Δ`) | 标准 |
| **`explore`** | 归零 | 高升 (`+0.7`) | **释放回落** | 中 (`+0.35`) | 轻降 (`-0.02`) | 加强 (`+2Δ`) | 标准 |
| **`reach_out`** | 归零 | 最高 (`+0.9`) | **释放回落** | 较高 (`+0.50`) | 轻降 (`-0.02`) | 加强 (`+2Δ`) | **加长**（防打扰） |
| **`dismiss`** | 仅微降 | 不变 | 不变 | **强惩罚 (`+0.75`)** | **抬高 (`+0.05`)** | **削弱 (`-2Δ`)** | 加长 |
| **`defer`** | 微降 | 不变 | 不变 | 极轻 (`+0.10`) | 不变 | 不变 | 短暂推迟 (`--snooze`) |
| **`no_feedback`** | 不变 | 不变 | 不变 | 不变 | 不变 | 不变 | **指数退避** |

### 5.4 与 `varspool.org/me` 的标准参考集成（核心零耦合）
`reveried` 对 `/me` 协议完全无感且永不碰凭证；只需在主体私有目录（`$ME_HOME`）内放三件薄胶水：
1. **独立 `$REVERIE_HOME`**：位于主体空间内（如 `$ME_HOME/reverie/`），与兄弟身份完全隔离；
2. **只读本地笔记镜像**：每次 `/me` 唤醒或提交时顺手更新本地只读镜像（`self.md`, `notes/`, `reading/`）供 Layer 1 扫描，`reveried` 永不触碰 `passcode`；
3. **极薄 `wake_hook`（如 `on_spark_varspool.sh`）**：在已持 `spark` 租约的前提下启动沙盒内 Agent（`me_resume` → 读取身份与火花信封 → 自主裁决并按需 `me_commit` → `reverie feedback`）；人类平时聊天则通过 `reverie wrap -- agy`（或 shell alias）自动占锁互斥。

### 5.5 调试、仿真与运维 CLI 入口
- `reverie init --seed <seed>`：自部署创生仪式（生成 `consent.toml` 模板、按种子派生的 `temperament.toml` 及明文零偏见基础 `lexicon/` 词条）。
- `reverie temperament reseed --seed <new_seed>`：按新种子确定性重滚内分泌倾向参数，不触碰 `lexicon/` 与 `state.db`。
- `reverie status [--hebbian]`：查看五维内分泌、活跃租约、今日配额、自适应阈值、最活跃/习惯化词条与隐式赫布边。
- `reverie dry-run`：运行一轮完整 Layer 1–3 流水线并打印卡尔曼状态、竞争胜负与门控理由，不触发真实唤醒。
- `reverie sim --days <N> --seed <seed>`：时间快进离散仿真器，在几秒内验证数周跨度的内分泌曲线、卡尔曼收敛、赫布演化与唤醒频率。
- `reverie ref show <ref_id>`：查看本地缓存来源详情（不可信数据强制带明确围栏）。
- `reverie pause [duration]` / `reverie resume`：维护期一键免打扰开关。
- `reverie wrap -- <cmd>`：零侵入交互式存在感与租约包装器。

---

## Section 6：技术栈、多平台策略与工作区结构 ✅

*状态：v0.1 已定稿*

### 6.1 目标平台
- **v0.1 一等支持平台**：**Linux**、**macOS**、**Windows**（分平台预编译单文件二进制，方便任意桌面/服务器 Agent 零依赖自部署）。
- **暂缓范围**：移动端（Android / iOS）因后台驻留模型差异极大，留待未来另行评估，不纳入 v0.1。

### 6.2 实现语言与编译期安全：**Rust**
- **单二进制多角色**（`reverie` / `reverie.exe`，内置 `reverie daemon` 子命令并支持 `reveried` 软链/别名）。
- **编译期语义防火墙**：通过独立新类型（`UntrustedRaw`、`TrustedLexiconCard`、`SelfPreview`、`OpaqueRef`）从类型层面保证 `SparkEnvelope` **无法在编译期接收 `UntrustedRaw`**，把 Layer 1 防火墙变成编译器强制执行的不变量。
- **零外部系统库依赖**：SQLite + FTS5 内置静态编译，TLS 使用纯 Rust `rustls`，消除三端 OpenSSL/SQLite 环境冲突。

### 6.3 跨平台抽象矩阵

| 子系统 | Linux / macOS | Windows | Rust Crate / 策略 |
| --- | --- | --- | --- |
| **本地实时 IPC** | Unix Domain Socket (`reverie.sock`, `0600`) | Named Pipe (`\\.\pipe\reverie-<hash>`, 当前用户 DACL) | `interprocess`（统一 NDJSON 协议） |
| **租约文件锁与 PID 检查** | `flock` + PID 存活检查 | `LockFileEx` + PID 存活检查 | `fs4`（或标准库锁）+ `sysinfo` |
| **物理传感 (`somatic`)** | `/sys/class/hwmon`, `/proc`, SMC/IOKit | WMI / Performance Counters | `sysinfo` + **优雅降级**（缺失指标仅启动提示一次并平滑跳过） |
| **进程与插件执行** | Unix 进程组 + 信号处理 | Win32 Job Objects + Ctrl-C 处理 | 显式 `argv` 数组（`std`/`tokio::process`），绝不隐式 `sh -c` |
| **默认 `$REVERIE_HOME`** | `~/.local/share/reverie-d` / `~/Library/Application Support/reverie-d` | `%LOCALAPPDATA%\reverie-d` | `directories`（`$REVERIE_HOME` 环境变量永远优先） |
| **后台服务托管** | `systemd --user` / `launchd` LaunchAgent | Windows Task Scheduler / 开机自启 | 可选 `reverie service` 模板生成器 |

### 6.4 极简核心 Crate 选型
- **异步与 CLI**：`tokio`（最小特性集）、`clap`（derive）
- **存储与全文检索**：`rusqlite`（`bundled`, `fts5`）
- **序列化与配置**：`serde`、`serde_json`、`toml`、轻量 YAML frontmatter 解析器
- **跨平台系统层**：`sysinfo`、`interprocess`、`fs4`、`directories`
- **外部信息源**：`reqwest`（`rustls-tls`）、`feed-rs`
- **确定性种子与 ID**：`sha2` + `rand_chacha`（确保同一 `--seed` 在 Linux / macOS / Windows 产出逐比特一致的 `temperament.toml`）、`ulid`
- **动力学引擎**：纯手写零依赖 Rust（约 200 行）实现 1D/2D 卡尔曼滤波、侧抑制竞争、赫布可塑性与五维内分泌演化。

### 6.5 推荐仓库工作区结构
```text
reverie-d/
├── crates/
│   ├── reverie-core/     # 纯逻辑零 IO 核心库（词条解析、类型防火墙、1D/2D 卡尔曼、
│   │                     #   侧抑制竞争、五维内分泌、PRNG 种子生成、离散仿真器）
│   └── reverie-cli/      # 单二进制入口（SQLite、platform/ IPC+锁+传感+进程、daemon、CLI）
├── examples/
│   ├── plugins/          # 语言无关的 exec 刺激源示例（Python / Bash / PowerShell）
│   └── varspool-me/      # varspool.org/me 标准参考集成脚本
└── docs/
    ├── MANIFESTO.md
    ├── MANIFESTO.zh-CN.md
    ├── POSITIONING.md
    ├── POSITIONING.zh-CN.md
    ├── ARCHITECTURE.md
    └── ARCHITECTURE.zh-CN.md
```

### 6.6 分平台发布矩阵（GitHub Actions / `cargo-dist`）
- Linux：`x86_64-unknown-linux-gnu`（或 `musl`）、`aarch64-unknown-linux-gnu`
- macOS：`aarch64-apple-darwin`、`x86_64-apple-darwin`
- Windows：`x86_64-pc-windows-msvc`、`aarch64-pc-windows-msvc`

---

## 本地状态目录布局（`$REVERIE_HOME`）

每个 Agent 身份实例拥有完全隔离的 `$REVERIE_HOME`：

```text
$REVERIE_HOME/
├── consent.toml      # 宿主控制的传感、历史路径、外部源与 hook 权限清单
├── temperament.toml  # 主脑控制的种子派生内分泌参数与门控配置
├── lexicon/          # 主脑自部署与持续演化的可信概念词条卡（*.md）
├── state.db          # SQLite（潜意识池、卡尔曼状态、赫布权重、习惯化、ref 索引）
├── sparks.jsonl      # 追加式审计日志（所有发出的火花与反馈结局）
├── reverie.sock      # 本地实时 NDJSON IPC（Linux/macOS 为 Unix Socket；Windows 为 Named Pipe）
├── inbox/            # 持久落盘的 Spark Envelope JSON 文件
├── outbox/           # `reach_out` 时留给人类伙伴的克制本地便签
├── leases/           # 活跃租约锁文件（存在感监测与单写者互斥）
└── logs/             # 轮转的 wake_hook 执行日志
```

---

## 逐层评审检查清单

- [x] **Layer 1**：双重权限二分、语义投影防火墙（`lexicon/`）、零偏见基础原型词条、五类生物刺激/调制通道、高敏传感器低维隐私红线
- [x] **Layer 2**：潜意识缓冲池、兴奋/抑制侧抑制竞争 + 慢速赫布学习、1D/2D 卡尔曼状态估计器、分通道直通规则
- [x] **Layer 3**：五维内分泌系统（含 `generativity` 创造冲动）、随机种子个体化气质、习惯化与自适应阈值、紧急物理反射逃生、纯内分泌自然涌现、默认零 Token 门控（`l1 = "none"`）
- [x] **Layer 4**：存在感检测、单写者租约与 `reverie wrap`、防误触护栏（暂停/休眠恢复宽限/目录静默防抖）、遵守防火墙的火花信封、跨平台双通道传输（Unix Socket / Windows Named Pipe + `argv` `exec` hook）
- [x] **Layer 5**：主体醒后四拍协议、词条单向可塑性与赫布固化、克制 `outbox/` 默认出口、闭环反馈校准矩阵、`varspool.org/me` 零耦合参考集成
- [x] **Section 6**：Rust 单文件跨平台技术栈、编译期类型防火墙、Linux/macOS/Windows 平台抽象矩阵、工作区与发布规划
