# Changelog

## [0.1.0.0] - 2026-05-25

### Added

- Ship the initial txguard CLI with `inspect`, `decode`, `explain`, `policy check`, and `address-book` commands.
- Decode known ERC20, ERC721, Ownable, and proxy admin calldata patterns.
- Report unknown selectors as review-required instead of guessing.
- Apply TOML policy context for trusted addresses, blocked addresses, native value limits, and rule toggles.
- Support local ABI JSON decoding through `--abi`.
- Include example policies, calldata fixtures, ABI fixtures, report examples, release notes, roadmap, and README usage docs.
- Add GitHub Actions CI for formatting, clippy, and tests.
- Add GitHub Actions release packaging for tagged Linux CLI builds.
