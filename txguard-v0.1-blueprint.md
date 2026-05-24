# txguard v0.1 — 项目蓝图

> **一句话定位**
> Conservative transaction preflight **linter** for EVM developers and AI agents.
>
> 看得懂的交易给明确结论;看不懂的交易明确标记为 Unknown;**绝不假装能判断所有风险。**

这份文档是在原始路线图 + 两轮评审反馈基础上整理出的最终版 v0.1 蓝图。核心原则只有一句:**对安全工具而言,可信边界比功能数量更重要。**

---

## 0. 设计原则(写在最前面,贯穿所有决策)

1. **追求判断可信度,不追求 decode 覆盖率。** v0.1 能 decode 的交易种类本来就不多,这是主动选择,不是缺陷。
2. **Unknown 就是 Unknown。** 未知 calldata 不乱猜,不强行套一个 severity。
3. **Severity 是上下文的函数,不是操作类型单独决定的。** `操作 × 目标可信度 × 金额/value × policy ⇒ severity`。
4. **组合升级是引擎的灵魂。** 单维度规则谁都会写;`unknown-target × unlimited-approval` 这类联合判断才是 txguard 区别于"又一个 decoder"的地方。
5. **砍掉所有 calldata 层面做不到的东西。** 不假装分析了合约内部行为。
6. **CLI 先行,但 core crate 与 JSON schema 为 MCP / Web 预留。**

---

## 1. v0.1 能力边界

### 做

| 功能 | 状态 | 说明 |
| --- | --- | --- |
| ERC20 decode | 做 | approve / transfer / transferFrom / permit |
| ERC721 decode | 做 | setApprovalForAll / transferFrom |
| Ownable decode | 做 | transferOwnership / renounceOwnership |
| Proxy admin decode | 做 | upgradeTo / upgradeToAndCall / changeAdmin |
| 用户传入 ABI | 做 | `--abi ./contract.json` |
| Policy file (TOML) | 做 | trusted / blocked / limits / rules |
| Address book | 做 | 命名地址,驱动可信度判断 |
| Context-aware severity | 做 | 含**组合升级机制**(见 §4) |
| `txguard explain` | 做 | **提前到 Week 1**,传播性最强 |
| JSON output | 做 | 给 CI / agent / 脚本,也为 MCP 预留 |
| Human output | 做 | 默认输出 |
| Unknown 明确标记 | 做 | 三层模型的核心价值 |

### 不做(明确写进 README)

| 功能 | 原因 |
| --- | --- |
| 在线 4byte fallback | selector 碰撞 + 参数仍需 ABI + 网络依赖,放 v0.2 |
| **ERC1155 decode** | batch 数组 + data 字段 decode 工作量不小,demo 几乎用不到,放 v0.2 |
| USD 计价 | 需要价格源/缓存/兜底,scope 膨胀,放接了价格源的版本 |
| full simulation | 复杂,放 v0.2 |
| delegatecall 检测 | **只看 calldata 做不到**,见 §4 说明 |
| MCP server | 先预留接口,v0.2 做 |
| wallet 集成 / browser extension | 太早 |

> **相比上一版的额外调整:** ERC1155 从"可以做"降为"不做",把这周精力还给 `explain` 和真实案例库——它们对 demo 质量的贡献远大于 ERC1155。

---

## 2. 输出模型:三层,但 v0.1 只显示两层

输出包含三个字段,但**注意 Confidence 的处理方式**:

| 字段 | 作用 | v0.1 处理 |
| --- | --- | --- |
| `Verdict` | 在当前 policy 下,工具建议你怎么做 | human + JSON 都显示 |
| `Severity` | 操作如果出事,后果多严重 | human + JSON 都显示 |
| `Confidence` | 工具对判断有多确定 | **只进 JSON,human output 暂不显示** |

### 为什么 Confidence 在 v0.1 暂时藏起来

在 v0.1 的能力边界内,Confidence 完全由 decode 状态决定:decode 成功 = HIGH,decode 失败 = LOW,中间没有灰度。一个永远只有两个值、且完全由另一字段推导出来的维度,在 human output 里是**冗余噪音**,与"减少噪音"的核心原则矛盾。

Confidence 真正有区分度,要等接入 4byte fallback(selector 碰撞 → 中等置信)或 simulation(状态推断可能失败)之后。所以:**schema 保留字段(为 v0.2 预留),v0.1 的人类可读输出不展示它。**

### Verdict 取值

`ALLOW` / `WARN` / `BLOCK` / `REVIEW_REQUIRED` / `UNKNOWN`

### Severity 取值

`INFO` / `LOW` / `MEDIUM` / `HIGH` / `CRITICAL`(decode 失败时为 `UNKNOWN`)

---

## 3. Verdict ↔ Severity 派生函数(必须写死)

> **这是上一版缺失、必须补上的部分。** 不定义映射函数,代码里会到处是"这里 Verdict 该填啥"的临时判断,最后自己都不自洽。

**职责切分:**

- **Severity** 由 `规则 + 上下文` 计算,**与 policy 无关** —— 描述"客观后果严重度"。
- **Verdict** 由 `Severity + policy` 计算 —— 描述"在你当前 policy 下,工具建议你停下来吗"。

**派生规则(按优先级从上到下匹配,命中即停):**

```text
1. 命中 blocked address / policy 显式 block        -> BLOCK
2. decode 失败 (unknown selector)                  -> REVIEW_REQUIRED
3. Severity == CRITICAL                             -> BLOCK
4. Severity in {HIGH, MEDIUM} 且 policy 未豁免      -> WARN
5. Severity in {INFO, LOW}                          -> ALLOW
```

这样 Verdict 就有了独立于 Severity 的存在理由:**同样是 HIGH 的 finding,policy 豁免了就是 ALLOW/WARN,policy 设为 block 就是 BLOCK。**

---

## 4. v0.1 规则列表

severity 列写的是**上下文相关的等级逻辑**,不是固定值。

| Rule ID | 触发条件 | 等级逻辑 |
| --- | --- | --- |
| `blocked-address` | `to` 或 spender/operator 命中 blocked list | **CRITICAL** |
| `unknown-selector` | selector 无法 decode | **UNKNOWN**,不给安全结论 |
| `unknown-target` | `to` 不在 address book 且无 ABI | **LOW**(单独时);见下方组合升级 |
| `erc20-approve-zero` | approve amount = 0(通常是 revoke) | INFO |
| `erc20-approve-finite` | 有限 approve | trusted=INFO,unknown=LOW/MEDIUM |
| `erc20-approve-unlimited` | 无限 approve | trusted=**LOW**,unknown=**HIGH**,blocked=CRITICAL |
| `erc20-transfer` | ERC20 transfer | 默认 INFO,目标 blocked → CRITICAL |
| `erc20-transfer-from` | ERC20 transferFrom | MEDIUM,涉及 blocked → CRITICAL |
| `erc721-approval-for-all` | setApprovalForAll(true) | trusted=LOW,unknown=HIGH |
| `erc721-revoke-approval-for-all` | setApprovalForAll(false) | INFO |
| `ownership-transfer` | transferOwnership | HIGH |
| `ownership-renounce` | renounceOwnership | **见下方语义修正** |
| `proxy-upgrade` | upgradeTo / upgradeToAndCall | HIGH |
| `proxy-admin-change` | changeAdmin | HIGH |
| `native-value-transfer` | value > 0 | LOW/MEDIUM;见组合升级 |
| `policy-violation` | 明确违反 policy | HIGH / CRITICAL |

### 4.1 组合升级机制(引擎核心,显式实现)

不要把组合判断散落在个别规则里手写。**做成一个贯穿所有规则的显式机制:** 先算出每条单维度 finding,再跑一遍组合规则做升级。

v0.1 至少实现这几条组合:

| 组合条件 | 结果 |
| --- | --- |
| `unknown-selector` + `native-value > 0` + `unknown-target` | Verdict=REVIEW_REQUIRED, Severity=MEDIUM |
| `unknown-target` + `erc20-approve-unlimited` | 升级到 HIGH |
| `unknown-target` + `native-value > 0` | 升级到 MEDIUM |

> 这比单独把 `unknown-target` 拔高到 HIGH 要好:单独拔高会让每个新合约都报警(噪音);组合升级只在"新合约 + 危险操作"同时出现时才升级,既抓住钓鱼场景,又不滥发。

### 4.2 `ownership-renounce` 语义修正

`renounceOwnership` 在很多 DeFi 协议里是**正面信号**(项目方放弃 owner 权限 = 不可 rug),把它和 `transferOwnership` 一样标 CRITICAL 会让懂行用户觉得工具不懂上下文。

它真正危险的情形很窄:**你自己是 owner,正对自己的合约 renounce(永久失去控制权)**。但 calldata 层面通常分不清这个上下文。

**处理:** 给中性偏高提示 + 明确文案,而不是吓人的 CRITICAL:

```text
Severity: HIGH
Reason: This permanently relinquishes contract ownership.
        Confirm this is your intent — it cannot be undone.
```

Severity 描述的是"后果不可逆有多重",不是"这对我是好事还是坏事",两者不要混。

### 4.3 为什么砍掉 `delegatecall-risk`

只看 calldata 无法判断目标函数内部是否会 `delegatecall` —— 那是合约字节码的行为,需要拉 bytecode 做静态分析或 simulation,都不属于 v0.1。

原规则要么沦为基于 selector 黑名单的猜测(那就和 `proxy-upgrade` 重复),要么根本无法实现。**直接砍掉。** 已知会触发 delegatecall 的函数(upgradeTo 等)已由 `proxy-upgrade` 覆盖,不需要一条用"疑似"措辞、会让用户高估能力的规则。

### 4.4 接口匹配的诚实声明

v0.1 按 selector 匹配标准接口,**不验证目标合约是否真正实现了该接口**(没有链上调用做类型确认)。`0xa9059cbb` 在 99% 情况下是 ERC20 transfer,但理论上其他合约可能有同名 selector。

这与"conservative by design"承诺有轻微张力,**必须在 README scope 里写明**,免得有人拿 selector 撞车的 edge case 质疑"诚实"招牌。

---

## 5. Policy 文件(TOML)

去掉所有 USD 配置,强化 trust context。

```toml
[project]
name = "example-project"
default_chain = "base"

[defaults]
unknown_selector_verdict = "review_required"
unknown_target_verdict = "warn"
allow_unlimited_approval_to_trusted = true
allow_unlimited_approval_to_unknown = false

[trusted_addresses]
"0x1111111111111111111111111111111111111111" = "Uniswap Permit2"
"0x2222222222222222222222222222222222222222" = "Company Safe"

[blocked_addresses]
"0x3333333333333333333333333333333333333333" = "Known malicious spender"

[limits]
# 用字符串存 U256(超 JSON number 范围);human output 需转成 ETH 显示
max_native_value_wei = "1000000000000000000"

[rules]
block_blocked_address = true
warn_unknown_selector = true
warn_unknown_target = true
warn_erc20_unlimited_approval = true
warn_erc721_approval_for_all = true
block_proxy_upgrade = false       # false = 不自动 BLOCK,但仍显示 HIGH finding
block_ownership_transfer = false
```

> **产品设计要点:** `block_* = false` 不代表不提示,而是"不自动给出 BLOCK verdict",HIGH finding 照样显示。

---

## 6. CLI 命令

```bash
txguard inspect      # 主命令,完整检查
txguard decode       # 只 decode,不做风险判断
txguard policy check # 只检查 policy 违规
txguard explain      # 解释 selector / 规则(开发者教育入口)
txguard address-book # 管理命名地址
```

### `txguard inspect`

```bash
txguard inspect \
  --chain base \
  --to 0xContract \
  --data 0x095ea7b3... \
  --from 0xUser \
  --policy ./txguard.toml \
  --output human          # human | json | markdown

# 也支持文件输入(为 MCP / 脚本预留)
txguard inspect --input tx.json --output json
```

### `txguard explain`

```bash
txguard explain approve
txguard explain 0x095ea7b3
txguard explain unlimited-approval
txguard explain proxy-upgrade
```

输出示例:

```text
approve(address,uint256)

What it does:
  Allows another address to spend your ERC20 tokens.

Why it can be risky:
  If the amount is unlimited, the spender may transfer all current
  and future token balance.

When it is usually okay:
  - spender is a well-known router
  - amount is limited
  - approval is revoked after use

txguard checks:
  - whether spender is trusted
  - whether amount is unlimited
  - whether policy allows unlimited approval
```

> `explain` 本质是静态文案 + selector 查表,**零技术风险、传播性最强**。提前到 Week 1,因为它直接决定 demo GIF 好不好看,而 demo 决定 v0.1 能不能在 HN/Reddit 被点开。

---

## 7. 输出示例

**示例 A — 无限授权给未知 spender:**

```text
Verdict: WARN
Severity: HIGH

Decoded action:
  ERC20.approve(spender, amount)

Findings:
  [HIGH] Unlimited approval to unknown spender 0xabc...

Recommendation:
  Use exact approval amount, or add the spender to trusted_addresses
  if you trust it.

  Note: txguard does not replace simulation, audit, or wallet-level
  security checks.
```

**示例 B — 无限授权给可信 spender(降级,避免狼来了):**

```text
Verdict: WARN
Severity: LOW

Decoded action:
  ERC20.approve(spender, amount)

Findings:
  [LOW] Unlimited approval to trusted spender "Uniswap Permit2"

Recommendation:
  This is common, but exact approval is safer.
```

**示例 C — 未知 selector(不乱猜):**

```text
Verdict: REVIEW_REQUIRED
Severity: UNKNOWN

Reason:
  txguard cannot decode selector 0x12345678 without ABI.

Recommendation:
  Provide --abi or review this transaction with a simulator before signing.
```

> **每次 inspect 输出都带这行脚注:**
> `txguard does not replace simulation, audit, or wallet-level security checks.`
> 安全工具最大的责任风险是用户过度信任,一行 footer 比 README 一段话有效得多。

---

## 8. 内部架构(library-first)

CLI 只是外壳,核心逻辑做成 crate,后续 Web / MCP / SaaS 复用同一核心。

```text
txguard/
  crates/
    txguard-core/        # 不依赖 terminal 输出
      src/
        decoder/
        rules/           # 单维度规则 + 组合升级机制
        policy/
        report/
        types/
    txguard-cli/
      src/
        main.rs
        commands/
    txguard-mcp/         # v0.2,只包一层 server
    txguard-web/         # 后续
  examples/
    calldata/
    policies/
    reports/
  docs/
  README.md
```

核心数据流:

```text
Input Transaction
   -> Normalize
   -> Decode Calldata (内置 ABI / 用户 ABI;失败则标 UNKNOWN)
   -> Classify Action
   -> Apply Single-dimension Rules  (算出 base findings + base severity)
   -> Apply Combination Upgrades    (§4.1,引擎核心)
   -> Apply User Policy             (派生 Verdict,§3)
   -> Generate Report
   -> Output: human / json / markdown
```

核心类型:

```rust
pub struct TxInput {
    pub chain_id: Option<u64>,
    pub from: Option<Address>,
    pub to: Address,
    pub value: U256,
    pub data: Bytes,
}

pub struct DecodedAction {
    pub selector: [u8; 4],
    pub signature: Option<String>,
    pub category: ActionCategory,
    pub params: Vec<DecodedParam>,
}

pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub title: String,
    pub description: String,
    pub recommendation: Option<String>,
}

pub struct RiskReport {
    pub verdict: Verdict,            // ALLOW/WARN/BLOCK/REVIEW_REQUIRED/UNKNOWN
    pub severity: Severity,          // INFO..CRITICAL / UNKNOWN
    pub confidence: Confidence,      // JSON only in v0.1
    pub action: Option<DecodedAction>,
    pub findings: Vec<Finding>,
}
```

---

## 9. 技术栈

| 模块 | 选择 |
| --- | --- |
| CLI parser | `clap`(derive macro) |
| EVM types / ABI / provider | `alloy` |
| EVM execution / simulation | `revm`(**v0.2 再接**) |
| Serialization | `serde`, `serde_json`, `toml` |
| Terminal output | `owo-colors` / `anstyle` / `comfy-table` |
| Error handling | `anyhow`(app)+ `thiserror`(lib) |
| Tests | real calldata fixtures + snapshot tests |

---

## 10. 一个月开发计划

> **心态提醒(重要):** v0.1 真正要硬写的代码很少 —— 十来个标准函数 decode、十六条规则(一半是 INFO/查表)、一个 TOML parser、两种 output。核心一周就能写完。**不要让 severity 模型的优雅感掩盖"实际能 decode 的交易太少"这个根本问题。** 让 demo 好看的是 `explain` + 真实案例库,它们的优先级高于继续打磨输出模型。

### Week 1 — CLI skeleton + explain + 标准 selector

目标:先让 demo 好看。

```text
- Rust workspace(core + cli 两个 crate)
- TxInput / RiskReport / Finding / Verdict / Severity / Confidence 类型
- 内置 ERC20 / ERC721 / Ownable / Proxy selector registry
- txguard explain(静态文案 + 查表)
- txguard decode 基础功能
- human / json output
```

### Week 2 — Context-aware rules + 组合升级 + policy

目标:从 decoder 变成 guard。

```text
- Rule trait
- 单维度规则(§4 列表)
- 组合升级机制(§4.1,显式实现)
- Verdict 派生函数(§3,写死)
- trusted_addresses / blocked_addresses
- unlimited approval 降级/升级逻辑
- unknown selector 语义
- policy check
```

### Week 3 — 本地 ABI + address book + fixtures

目标:提高实用性,但**不碰 4byte**。

```text
- --abi ./contract.json
- address book
- calldata fixtures(真实交易)
- snapshot tests
- examples/policies, examples/calldata
```

### Week 4 — README + demo + release

目标:发布 v0.1。

```text
- README(scope 声明放最前,含接口匹配诚实声明 §4.4)
- 3 个真实 demo 场景
- asciinema / GIF
- GitHub Actions(fmt / clippy / test)
- cargo install 文档
- v0.1.0 tag
- roadmap
```

---

## 11. README skeleton

```markdown
# txguard

txguard is a CLI-first transaction preflight checker for EVM developers and AI agents.

It decodes known calldata patterns, detects risky operations, applies local policy
rules, and explains transaction risks before a transaction is signed or broadcast.

## txguard is conservative by design

- If calldata can be decoded, txguard explains the action and checks it against rules.
- If calldata cannot be decoded, txguard reports it as UNKNOWN — it does not guess
  unknown function signatures in v0.1.
- txguard matches standard interfaces by function selector; it does not verify that
  the target contract actually implements that interface.
- txguard does not replace simulation, audit, or wallet-level security checks.

## Use cases

- Review an ERC20 approval before signing
- Check a multisig proposal before execution
- Add a preflight safety step before an AI agent submits a transaction

## Quick start

    txguard inspect \
      --to 0xToken \
      --data 0x095ea7b3... \
      --policy ./txguard.toml
```

> **定位措辞:** 说 "helps you catch known risky transaction patterns before signing",
> **不要**说 "tells you whether a transaction is safe"。后者背上了安全产品的绝对承诺。

---

## 12. v0.1 最终核心原则

1. 不追求 decode 覆盖率,追求判断可信度。
2. 未知交易明确标记 Unknown,不乱猜。
3. Severity 结合上下文 + 组合升级,不由操作类型单独决定。
4. 砍掉 delegatecall 检测、4byte fallback、USD 计价、ERC1155。
5. Verdict↔Severity 映射函数写死;Confidence 在 v0.1 只进 JSON。
6. 提前做 `explain`,它和案例库决定 demo 质量。
7. CLI 先行,JSON schema 与 core crate 为 MCP 预留。

> 做出来的 v0.1 能力更小,但产品信誉更强。对安全工具来说,这是正确的取舍。
