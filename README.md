# txguard

txguard is a CLI-first transaction preflight checker for EVM developers and AI agents.

It helps catch known risky transaction patterns before signing or broadcasting. It does not tell you whether a transaction is safe.

## Conservative by Design

- If calldata matches a supported selector, txguard decodes it and checks it against local rules.
- If calldata cannot be decoded, txguard reports `REVIEW_REQUIRED` / `UNKNOWN`; it does not guess unknown function signatures in v0.1.
- txguard matches standard interfaces by function selector only.
- txguard does not verify that the target contract actually implements the interface matching that selector.
- txguard does not replace simulation, audits, or wallet-level security checks.

## v0.1 Scope

Supported built-in selectors:

- ERC20: `approve`, `transfer`, `transferFrom`, `permit`
- ERC721: `setApprovalForAll`, shared `transferFrom`
- Ownable: `transferOwnership`, `renounceOwnership`
- Proxy admin: `upgradeTo`, `upgradeToAndCall`, `changeAdmin`

Supported local context:

- TOML policy files
- trusted and blocked addresses
- native value limits
- local ABI JSON via `--abi`
- address book files

Not in v0.1:

- online 4byte lookup
- ERC1155 decoding
- USD pricing
- full simulation
- delegatecall detection
- MCP server
- wallet or browser extension integration

## Quick Start

Build the CLI:

```bash
cargo build --all
```

Inspect a transaction:

```bash
target/debug/txguard inspect \
  --to 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  --data 0x095ea7b30000000000000000000000002222222222222222222222222222222222222222ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff \
  --policy examples/policies/default.toml
```

Decode calldata only:

```bash
target/debug/txguard decode \
  --data 0x095ea7b30000000000000000000000001111111111111111111111111111111111111111000000000000000000000000000000000000000000000000000000000000002a
```

Explain a selector or risk concept:

```bash
target/debug/txguard explain approve
target/debug/txguard explain 0x095ea7b3
target/debug/txguard explain unlimited-approval
```

Check a policy file:

```bash
target/debug/txguard policy check examples/policies/default.toml
```

Use a local ABI:

```bash
target/debug/txguard decode \
  --abi examples/abi/erc20-read.json \
  --data 0x70a082310000000000000000000000001111111111111111111111111111111111111111
```

## Demo Scenarios

Unlimited approval to unknown spender:

```bash
target/debug/txguard inspect \
  --to 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  --data "$(cat examples/calldata/unlimited-approval-unknown.txt)"
```

Expected result: `Verdict: WARN`, `Severity: HIGH`.

Unlimited approval to trusted spender:

```bash
target/debug/txguard inspect \
  --to 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  --data "$(cat examples/calldata/unlimited-approval-trusted.txt)" \
  --policy examples/policies/default.toml
```

Expected result: `Verdict: ALLOW`, `Severity: LOW`.

Unknown selector with native value:

```bash
target/debug/txguard inspect \
  --to 0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb \
  --data "$(cat examples/calldata/unknown-selector-native-value.txt)" \
  --value 1
```

Expected result: `Verdict: REVIEW_REQUIRED`, `Severity: MEDIUM`.

## Address Book

```bash
target/debug/txguard address-book add \
  0x1111111111111111111111111111111111111111 \
  "Uniswap Permit2" \
  --file txguard-address-book.toml

target/debug/txguard address-book list --file txguard-address-book.toml

target/debug/txguard inspect \
  --to 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  --data "$(cat examples/calldata/unlimited-approval-trusted.txt)" \
  --address-book txguard-address-book.toml
```

## JSON Output

```bash
target/debug/txguard inspect \
  --to 0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa \
  --data "$(cat examples/calldata/unlimited-approval-trusted.txt)" \
  --policy examples/policies/default.toml \
  --output json
```

In v0.1, `confidence` is included in JSON output and omitted from human output.

## Install

From a local checkout:

```bash
cargo install --path crates/txguard-cli
```

Then run:

```bash
txguard explain approve
```
