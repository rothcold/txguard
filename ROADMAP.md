# Roadmap

## v0.1

- Conservative CLI preflight checks.
- Built-in decoding for common ERC20, ERC721, Ownable, and proxy admin selectors.
- Policy-driven trusted and blocked address context.
- Explicit unknown selector handling.
- Combination severity upgrades.
- Local ABI JSON support.
- Address book support.
- Human and JSON output.

## v0.2 Candidates

- MCP server wrapper around `txguard-core`.
- Online 4byte fallback with selector collision handling.
- ERC1155 decoding.
- Optional provider-backed target contract metadata.
- Simulation integration.
- Better ABI JSON coverage for arrays and tuples.
- Machine-readable JSON schema file for `RiskReport`.

## Later

- Web UI.
- Wallet or browser extension integration.
- USD-denominated limits with explicit price source trust boundaries.
- Bytecode-aware static checks.
