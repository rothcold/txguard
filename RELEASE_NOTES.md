# Release Notes

## v0.1.0

Initial CLI-first release.

### Added

- `txguard inspect` for transaction preflight reports.
- `txguard decode` for calldata decoding.
- `txguard explain` for selectors and risk concepts.
- `txguard policy check` for policy validation.
- `txguard address-book` commands for local address labels.
- Built-in selectors for ERC20, ERC721, Ownable, and proxy admin actions.
- TOML policy support for trusted addresses, blocked addresses, native value limits, defaults, and rule toggles.
- Local ABI JSON decoding via `--abi`.
- Context-aware severity and verdict derivation.
- Combination upgrades for unknown target + risky operation cases.
- Human and JSON output.
- Example policies, calldata fixtures, ABI fixtures, and report examples.

### Boundaries

- Unknown selectors are not guessed.
- Standard interfaces are matched by function selector only.
- Target contracts are not verified on-chain.
- Simulation, ERC1155, online 4byte lookup, and MCP are not included in v0.1.
