use std::fmt;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Address([u8; 20]);

impl Address {
    pub fn from_word(word: &[u8; 32]) -> Self {
        let mut address = [0u8; 20];
        address.copy_from_slice(&word[12..32]);
        Self(address)
    }

    pub fn parse(input: &str) -> Result<Self, DecodeError> {
        let bytes = parse_hex(input)?;
        if bytes.len() != 20 {
            return Err(DecodeError::InvalidHex(format!(
                "address must be 20 bytes, got {}",
                bytes.len()
            )));
        }

        let mut address = [0u8; 20];
        address.copy_from_slice(&bytes);
        Ok(Self(address))
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x")?;
        for byte in self.0 {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct U256([u8; 32]);

impl U256 {
    pub fn zero() -> Self {
        Self([0u8; 32])
    }

    pub fn max_value() -> Self {
        Self([0xff; 32])
    }

    pub fn from_u64(value: u64) -> Self {
        let mut bytes = [0u8; 32];
        bytes[24..32].copy_from_slice(&value.to_be_bytes());
        Self(bytes)
    }

    pub fn from_word(word: &[u8; 32]) -> Self {
        Self(*word)
    }

    pub fn from_decimal_str(input: &str) -> Result<Self, DecodeError> {
        let mut value = [0u8; 32];
        let input = input.trim();
        if input.is_empty() {
            return Err(DecodeError::InvalidHex("empty decimal value".to_string()));
        }

        for ch in input.bytes() {
            if !ch.is_ascii_digit() {
                return Err(DecodeError::InvalidHex(format!(
                    "invalid decimal digit {}",
                    char::from(ch)
                )));
            }
            mul_small(&mut value, 10)?;
            add_small(&mut value, ch - b'0')?;
        }

        Ok(Self(value))
    }

    pub fn is_zero(&self) -> bool {
        self.0.iter().all(|byte| *byte == 0)
    }

    pub fn is_max(&self) -> bool {
        self.0.iter().all(|byte| *byte == 0xff)
    }

    fn div_mod_10(bytes: &mut [u8; 32]) -> u8 {
        let mut remainder = 0u16;
        for byte in bytes.iter_mut() {
            let value = (remainder << 8) + u16::from(*byte);
            *byte = (value / 10) as u8;
            remainder = value % 10;
        }
        remainder as u8
    }

    pub fn to_decimal_string(&self) -> String {
        if self.is_zero() {
            return "0".to_string();
        }

        let mut bytes = self.0;
        let mut digits = Vec::new();
        while bytes.iter().any(|byte| *byte != 0) {
            digits.push(char::from(b'0' + Self::div_mod_10(&mut bytes)));
        }
        digits.iter().rev().collect()
    }
}

impl PartialOrd for U256 {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for U256 {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.cmp(&other.0)
    }
}

fn mul_small(value: &mut [u8; 32], factor: u8) -> Result<(), DecodeError> {
    let mut carry = 0u16;
    for byte in value.iter_mut().rev() {
        let next = u16::from(*byte) * u16::from(factor) + carry;
        *byte = (next & 0xff) as u8;
        carry = next >> 8;
    }
    if carry != 0 {
        return Err(DecodeError::InvalidHex(
            "decimal value exceeds U256".to_string(),
        ));
    }
    Ok(())
}

fn add_small(value: &mut [u8; 32], addend: u8) -> Result<(), DecodeError> {
    let mut carry = u16::from(addend);
    for byte in value.iter_mut().rev() {
        let next = u16::from(*byte) + carry;
        *byte = (next & 0xff) as u8;
        carry = next >> 8;
        if carry == 0 {
            return Ok(());
        }
    }
    Err(DecodeError::InvalidHex(
        "decimal value exceeds U256".to_string(),
    ))
}

impl fmt::Display for U256 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_decimal_string())
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Bytes(pub Vec<u8>);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TxInput {
    pub chain_id: Option<u64>,
    pub from: Option<Address>,
    pub to: Option<Address>,
    pub value: U256,
    pub data: Bytes,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionCategory {
    Erc20Approve,
    TokenTransfer,
    TokenTransferFrom,
    Permit,
    Erc721ApprovalForAll,
    OwnershipTransfer,
    OwnershipRenounce,
    ProxyUpgrade,
    ProxyAdminChange,
    Unknown,
}

impl ActionCategory {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Erc20Approve => "erc20_approve",
            Self::TokenTransfer => "token_transfer",
            Self::TokenTransferFrom => "token_transfer_from",
            Self::Permit => "permit",
            Self::Erc721ApprovalForAll => "erc721_approval_for_all",
            Self::OwnershipTransfer => "ownership_transfer",
            Self::OwnershipRenounce => "ownership_renounce",
            Self::ProxyUpgrade => "proxy_upgrade",
            Self::ProxyAdminChange => "proxy_admin_change",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecodedValue {
    Address(Address),
    Uint(U256),
    Bool(bool),
    Bytes(Bytes),
    Bytes32([u8; 32]),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedParam {
    pub name: String,
    pub kind: String,
    pub value: DecodedValue,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecodedAction {
    pub selector: [u8; 4],
    pub signature: Option<String>,
    pub category: ActionCategory,
    pub params: Vec<DecodedParam>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
    Unknown,
}

impl Severity {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Critical => "CRITICAL",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Allow,
    Warn,
    Block,
    ReviewRequired,
    Unknown,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Allow => "ALLOW",
            Self::Warn => "WARN",
            Self::Block => "BLOCK",
            Self::ReviewRequired => "REVIEW_REQUIRED",
            Self::Unknown => "UNKNOWN",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confidence {
    High,
    Low,
}

impl Confidence {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::High => "HIGH",
            Self::Low => "LOW",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Finding {
    pub rule_id: String,
    pub severity: Severity,
    pub title: String,
    pub description: String,
    pub recommendation: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RiskReport {
    pub verdict: Verdict,
    pub severity: Severity,
    pub confidence: Confidence,
    pub action: Option<DecodedAction>,
    pub findings: Vec<Finding>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParamType {
    Address,
    Uint256,
    Uint8,
    Bool,
    Bytes,
    Bytes32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ParamSpec {
    pub name: &'static str,
    pub kind: ParamType,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SelectorEntry {
    pub selector: [u8; 4],
    pub signature: &'static str,
    pub category: ActionCategory,
    pub params: &'static [ParamSpec],
    pub explain_key: &'static str,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbiParam {
    pub name: String,
    pub kind: ParamType,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AbiFunction {
    pub selector: [u8; 4],
    pub signature: String,
    pub params: Vec<AbiParam>,
}

pub const SELECTORS: &[SelectorEntry] = &[
    SelectorEntry {
        selector: [0x09, 0x5e, 0xa7, 0xb3],
        signature: "approve(address,uint256)",
        category: ActionCategory::Erc20Approve,
        params: &[
            ParamSpec {
                name: "spender",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "amount",
                kind: ParamType::Uint256,
            },
        ],
        explain_key: "approve",
    },
    SelectorEntry {
        selector: [0xa9, 0x05, 0x9c, 0xbb],
        signature: "transfer(address,uint256)",
        category: ActionCategory::TokenTransfer,
        params: &[
            ParamSpec {
                name: "to",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "amount",
                kind: ParamType::Uint256,
            },
        ],
        explain_key: "transfer",
    },
    SelectorEntry {
        selector: [0x23, 0xb8, 0x72, 0xdd],
        signature: "transferFrom(address,address,uint256)",
        category: ActionCategory::TokenTransferFrom,
        params: &[
            ParamSpec {
                name: "from",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "to",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "token_id_or_amount",
                kind: ParamType::Uint256,
            },
        ],
        explain_key: "transfer-from",
    },
    SelectorEntry {
        selector: [0xd5, 0x05, 0xac, 0xcf],
        signature: "permit(address,address,uint256,uint256,uint8,bytes32,bytes32)",
        category: ActionCategory::Permit,
        params: &[
            ParamSpec {
                name: "owner",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "spender",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "value",
                kind: ParamType::Uint256,
            },
            ParamSpec {
                name: "deadline",
                kind: ParamType::Uint256,
            },
            ParamSpec {
                name: "v",
                kind: ParamType::Uint8,
            },
            ParamSpec {
                name: "r",
                kind: ParamType::Bytes32,
            },
            ParamSpec {
                name: "s",
                kind: ParamType::Bytes32,
            },
        ],
        explain_key: "permit",
    },
    SelectorEntry {
        selector: [0xa2, 0x2c, 0xb4, 0x65],
        signature: "setApprovalForAll(address,bool)",
        category: ActionCategory::Erc721ApprovalForAll,
        params: &[
            ParamSpec {
                name: "operator",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "approved",
                kind: ParamType::Bool,
            },
        ],
        explain_key: "approval-for-all",
    },
    SelectorEntry {
        selector: [0xf2, 0xfd, 0xe3, 0x8b],
        signature: "transferOwnership(address)",
        category: ActionCategory::OwnershipTransfer,
        params: &[ParamSpec {
            name: "new_owner",
            kind: ParamType::Address,
        }],
        explain_key: "ownership-transfer",
    },
    SelectorEntry {
        selector: [0x71, 0x50, 0x18, 0xa6],
        signature: "renounceOwnership()",
        category: ActionCategory::OwnershipRenounce,
        params: &[],
        explain_key: "ownership-renounce",
    },
    SelectorEntry {
        selector: [0x36, 0x59, 0xcf, 0xe6],
        signature: "upgradeTo(address)",
        category: ActionCategory::ProxyUpgrade,
        params: &[ParamSpec {
            name: "implementation",
            kind: ParamType::Address,
        }],
        explain_key: "proxy-upgrade",
    },
    SelectorEntry {
        selector: [0x4f, 0x1e, 0xf2, 0x86],
        signature: "upgradeToAndCall(address,bytes)",
        category: ActionCategory::ProxyUpgrade,
        params: &[
            ParamSpec {
                name: "implementation",
                kind: ParamType::Address,
            },
            ParamSpec {
                name: "data",
                kind: ParamType::Bytes,
            },
        ],
        explain_key: "proxy-upgrade",
    },
    SelectorEntry {
        selector: [0x8f, 0x28, 0x3d, 0x80],
        signature: "changeAdmin(address)",
        category: ActionCategory::ProxyAdminChange,
        params: &[ParamSpec {
            name: "new_admin",
            kind: ParamType::Address,
        }],
        explain_key: "proxy-admin-change",
    },
];

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum DecodeError {
    InvalidHex(String),
    CalldataTooShort,
    UnknownSelector([u8; 4]),
    InvalidAbi(String),
    UnsupportedAbiType(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidHex(message) => write!(f, "invalid hex: {message}"),
            Self::CalldataTooShort => {
                f.write_str("calldata must contain at least 4 selector bytes")
            }
            Self::UnknownSelector(selector) => {
                write!(f, "unknown selector {}", selector_hex(selector))
            }
            Self::InvalidAbi(message) => write!(f, "invalid ABI calldata: {message}"),
            Self::UnsupportedAbiType(kind) => write!(f, "unsupported ABI type: {kind}"),
        }
    }
}

impl std::error::Error for DecodeError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AddressLabel {
    pub address: Address,
    pub label: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Policy {
    pub project: ProjectPolicy,
    pub defaults: DefaultPolicy,
    pub trusted_addresses: Vec<AddressLabel>,
    pub blocked_addresses: Vec<AddressLabel>,
    pub limits: LimitPolicy,
    pub rules: RulePolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ProjectPolicy {
    pub name: Option<String>,
    pub default_chain: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DefaultPolicy {
    pub unknown_selector_verdict: Verdict,
    pub unknown_target_verdict: Verdict,
    pub allow_unlimited_approval_to_trusted: bool,
    pub allow_unlimited_approval_to_unknown: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LimitPolicy {
    pub max_native_value_wei: Option<U256>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RulePolicy {
    pub block_blocked_address: bool,
    pub warn_unknown_selector: bool,
    pub warn_unknown_target: bool,
    pub warn_erc20_unlimited_approval: bool,
    pub warn_erc721_approval_for_all: bool,
    pub block_proxy_upgrade: bool,
    pub block_ownership_transfer: bool,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            project: ProjectPolicy {
                name: None,
                default_chain: None,
            },
            defaults: DefaultPolicy {
                unknown_selector_verdict: Verdict::ReviewRequired,
                unknown_target_verdict: Verdict::Warn,
                allow_unlimited_approval_to_trusted: true,
                allow_unlimited_approval_to_unknown: false,
            },
            trusted_addresses: Vec::new(),
            blocked_addresses: Vec::new(),
            limits: LimitPolicy {
                max_native_value_wei: None,
            },
            rules: RulePolicy {
                block_blocked_address: true,
                warn_unknown_selector: true,
                warn_unknown_target: true,
                warn_erc20_unlimited_approval: true,
                warn_erc721_approval_for_all: true,
                block_proxy_upgrade: false,
                block_ownership_transfer: false,
            },
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PolicyError {
    InvalidLine { line: usize, message: String },
    InvalidValue { key: String, value: String },
    Decode(DecodeError),
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLine { line, message } => {
                write!(f, "invalid policy line {line}: {message}")
            }
            Self::InvalidValue { key, value } => {
                write!(f, "invalid policy value for {key}: {value}")
            }
            Self::Decode(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for PolicyError {}

impl From<DecodeError> for PolicyError {
    fn from(value: DecodeError) -> Self {
        Self::Decode(value)
    }
}

pub fn parse_policy_toml(input: &str) -> Result<Policy, PolicyError> {
    let mut policy = Policy::default();
    let mut section = String::new();

    for (index, raw_line) in input.lines().enumerate() {
        let line_number = index + 1;
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        if line.starts_with('[') || line.ends_with(']') {
            if !(line.starts_with('[') && line.ends_with(']')) {
                return Err(PolicyError::InvalidLine {
                    line: line_number,
                    message: "malformed section header".to_string(),
                });
            }
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }

        let (raw_key, raw_value) =
            line.split_once('=')
                .ok_or_else(|| PolicyError::InvalidLine {
                    line: line_number,
                    message: "expected key = value".to_string(),
                })?;
        let key = unquote(raw_key.trim());
        let value = raw_value.trim();

        match section.as_str() {
            "project" => match key.as_str() {
                "name" => policy.project.name = Some(parse_string_value(&key, value)?),
                "default_chain" => {
                    policy.project.default_chain = Some(parse_string_value(&key, value)?);
                }
                _ => {}
            },
            "defaults" => match key.as_str() {
                "unknown_selector_verdict" => {
                    policy.defaults.unknown_selector_verdict =
                        parse_verdict(&parse_string_value(&key, value)?)?;
                }
                "unknown_target_verdict" => {
                    policy.defaults.unknown_target_verdict =
                        parse_verdict(&parse_string_value(&key, value)?)?;
                }
                "allow_unlimited_approval_to_trusted" => {
                    policy.defaults.allow_unlimited_approval_to_trusted =
                        parse_bool_value(&key, value)?;
                }
                "allow_unlimited_approval_to_unknown" => {
                    policy.defaults.allow_unlimited_approval_to_unknown =
                        parse_bool_value(&key, value)?;
                }
                _ => {}
            },
            "trusted_addresses" => policy.trusted_addresses.push(AddressLabel {
                address: Address::parse(&key)?,
                label: parse_string_value(&key, value)?,
            }),
            "blocked_addresses" => policy.blocked_addresses.push(AddressLabel {
                address: Address::parse(&key)?,
                label: parse_string_value(&key, value)?,
            }),
            "limits" => {
                if key == "max_native_value_wei" {
                    policy.limits.max_native_value_wei =
                        Some(U256::from_decimal_str(&parse_string_value(&key, value)?)?);
                }
            }
            "rules" => match key.as_str() {
                "block_blocked_address" => {
                    policy.rules.block_blocked_address = parse_bool_value(&key, value)?;
                }
                "warn_unknown_selector" => {
                    policy.rules.warn_unknown_selector = parse_bool_value(&key, value)?;
                }
                "warn_unknown_target" => {
                    policy.rules.warn_unknown_target = parse_bool_value(&key, value)?;
                }
                "warn_erc20_unlimited_approval" => {
                    policy.rules.warn_erc20_unlimited_approval = parse_bool_value(&key, value)?;
                }
                "warn_erc721_approval_for_all" => {
                    policy.rules.warn_erc721_approval_for_all = parse_bool_value(&key, value)?;
                }
                "block_proxy_upgrade" => {
                    policy.rules.block_proxy_upgrade = parse_bool_value(&key, value)?;
                }
                "block_ownership_transfer" => {
                    policy.rules.block_ownership_transfer = parse_bool_value(&key, value)?;
                }
                _ => {}
            },
            "" => {
                return Err(PolicyError::InvalidLine {
                    line: line_number,
                    message: "key-value pair before any section".to_string(),
                });
            }
            _ => {}
        }
    }

    Ok(policy)
}

pub fn merge_address_book(policy: &mut Policy, address_book: Policy) {
    for address in address_book.trusted_addresses {
        upsert_address_label(&mut policy.trusted_addresses, address);
    }
    for address in address_book.blocked_addresses {
        upsert_address_label(&mut policy.blocked_addresses, address);
    }
}

fn upsert_address_label(addresses: &mut Vec<AddressLabel>, address: AddressLabel) {
    if let Some(existing) = addresses
        .iter_mut()
        .find(|existing| existing.address == address.address)
    {
        existing.label = address.label;
    } else {
        addresses.push(address);
    }
}

pub fn parse_abi_json(input: &str) -> Result<Vec<AbiFunction>, DecodeError> {
    let mut functions = Vec::new();
    for object in json_objects(input) {
        if json_string_field(&object, "type").as_deref() != Some("function") {
            continue;
        }
        let name = json_string_field(&object, "name")
            .ok_or_else(|| DecodeError::InvalidAbi("function missing name".to_string()))?;
        let params = json_input_params(&object)?;
        let signature = format!(
            "{}({})",
            name,
            params
                .iter()
                .map(|param| param_type_name(param.kind))
                .collect::<Vec<_>>()
                .join(",")
        );
        let hash = keccak256(signature.as_bytes());
        functions.push(AbiFunction {
            selector: [hash[0], hash[1], hash[2], hash[3]],
            signature,
            params,
        });
    }
    Ok(functions)
}

fn json_objects(input: &str) -> Vec<String> {
    let mut objects = Vec::new();
    let mut start = None;
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (index, ch) in input.char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            '{' => {
                if depth == 0 {
                    start = Some(index);
                }
                depth += 1;
            }
            '}' => {
                depth = depth.saturating_sub(1);
                if depth == 0
                    && let Some(start_index) = start.take()
                {
                    objects.push(input[start_index..=index].to_string());
                }
            }
            _ => {}
        }
    }

    objects
}

fn json_string_field(object: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = object.find(&needle)? + needle.len();
    let after_colon = object[start..].find(':')? + start + 1;
    parse_json_string_at(object, after_colon)
}

fn parse_json_string_at(input: &str, start: usize) -> Option<String> {
    let mut chars = input[start..].char_indices();
    let mut offset = None;
    for (index, ch) in chars.by_ref() {
        if !ch.is_whitespace() {
            if ch == '"' {
                offset = Some(start + index + 1);
            }
            break;
        }
    }
    let offset = offset?;
    let mut output = String::new();
    let mut escaped = false;
    for ch in input[offset..].chars() {
        if escaped {
            output.push(match ch {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
        } else if ch == '\\' {
            escaped = true;
        } else if ch == '"' {
            return Some(output);
        } else {
            output.push(ch);
        }
    }
    None
}

fn json_input_params(object: &str) -> Result<Vec<AbiParam>, DecodeError> {
    let needle = "\"inputs\"";
    let start = object
        .find(needle)
        .ok_or_else(|| DecodeError::InvalidAbi("function missing inputs".to_string()))?
        + needle.len();
    let bracket_start = object[start..]
        .find('[')
        .ok_or_else(|| DecodeError::InvalidAbi("function inputs must be an array".to_string()))?
        + start;
    let bracket_end = matching_bracket(object, bracket_start, '[', ']')
        .ok_or_else(|| DecodeError::InvalidAbi("unterminated inputs array".to_string()))?;
    let input_array = &object[bracket_start + 1..bracket_end];
    let mut params = Vec::new();

    for param_object in json_objects(input_array) {
        let name = json_string_field(&param_object, "name").unwrap_or_default();
        let kind = json_string_field(&param_object, "type")
            .ok_or_else(|| DecodeError::InvalidAbi("input missing type".to_string()))?;
        params.push(AbiParam {
            name,
            kind: parse_param_type(&kind)?,
        });
    }

    Ok(params)
}

fn matching_bracket(input: &str, start: usize, open: char, close: char) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;

    for (relative, ch) in input[start..].char_indices() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }

        match ch {
            '"' => in_string = true,
            ch if ch == open => depth += 1,
            ch if ch == close => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Some(start + relative);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_param_type(kind: &str) -> Result<ParamType, DecodeError> {
    match kind {
        "address" => Ok(ParamType::Address),
        "uint256" | "uint" => Ok(ParamType::Uint256),
        "uint8" => Ok(ParamType::Uint8),
        "bool" => Ok(ParamType::Bool),
        "bytes" => Ok(ParamType::Bytes),
        "bytes32" => Ok(ParamType::Bytes32),
        other => Err(DecodeError::UnsupportedAbiType(other.to_string())),
    }
}

fn parse_string_value(key: &str, value: &str) -> Result<String, PolicyError> {
    let value = value.trim();
    if !(value.starts_with('"') && value.ends_with('"')) {
        return Err(PolicyError::InvalidValue {
            key: key.to_string(),
            value: value.to_string(),
        });
    }
    Ok(unquote(value))
}

fn parse_bool_value(key: &str, value: &str) -> Result<bool, PolicyError> {
    match value.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(PolicyError::InvalidValue {
            key: key.to_string(),
            value: other.to_string(),
        }),
    }
}

fn parse_verdict(value: &str) -> Result<Verdict, PolicyError> {
    match value.to_ascii_lowercase().as_str() {
        "allow" => Ok(Verdict::Allow),
        "warn" => Ok(Verdict::Warn),
        "block" => Ok(Verdict::Block),
        "review_required" => Ok(Verdict::ReviewRequired),
        "unknown" => Ok(Verdict::Unknown),
        other => Err(PolicyError::InvalidValue {
            key: "verdict".to_string(),
            value: other.to_string(),
        }),
    }
}

fn unquote(value: &str) -> String {
    value.trim().trim_matches('"').to_string()
}

pub fn keccak256(input: &[u8]) -> [u8; 32] {
    const RATE: usize = 136;
    let mut state = [0u64; 25];
    let mut chunks = input.chunks_exact(RATE);

    for chunk in &mut chunks {
        absorb_block(&mut state, chunk);
        keccak_f1600(&mut state);
    }

    let remainder = chunks.remainder();
    let mut block = [0u8; RATE];
    block[..remainder.len()].copy_from_slice(remainder);
    block[remainder.len()] ^= 0x01;
    block[RATE - 1] ^= 0x80;
    absorb_block(&mut state, &block);
    keccak_f1600(&mut state);

    let mut output = [0u8; 32];
    for index in 0..4 {
        output[index * 8..index * 8 + 8].copy_from_slice(&state[index].to_le_bytes());
    }
    output
}

fn absorb_block(state: &mut [u64; 25], block: &[u8]) {
    for (lane, bytes) in block.chunks_exact(8).enumerate() {
        let mut word = [0u8; 8];
        word.copy_from_slice(bytes);
        state[lane] ^= u64::from_le_bytes(word);
    }
}

fn keccak_f1600(state: &mut [u64; 25]) {
    const ROUNDS: [u64; 24] = [
        0x0000000000000001,
        0x0000000000008082,
        0x800000000000808a,
        0x8000000080008000,
        0x000000000000808b,
        0x0000000080000001,
        0x8000000080008081,
        0x8000000000008009,
        0x000000000000008a,
        0x0000000000000088,
        0x0000000080008009,
        0x000000008000000a,
        0x000000008000808b,
        0x800000000000008b,
        0x8000000000008089,
        0x8000000000008003,
        0x8000000000008002,
        0x8000000000000080,
        0x000000000000800a,
        0x800000008000000a,
        0x8000000080008081,
        0x8000000000008080,
        0x0000000080000001,
        0x8000000080008008,
    ];
    const ROTATION: [u32; 25] = [
        0, 1, 62, 28, 27, 36, 44, 6, 55, 20, 3, 10, 43, 25, 39, 41, 45, 15, 21, 8, 18, 2, 61, 56,
        14,
    ];
    const PI: [usize; 25] = [
        0, 10, 20, 5, 15, 16, 1, 11, 21, 6, 7, 17, 2, 12, 22, 23, 8, 18, 3, 13, 14, 24, 9, 19, 4,
    ];

    for round in ROUNDS {
        let mut c = [0u64; 5];
        for x in 0..5 {
            c[x] = state[x] ^ state[x + 5] ^ state[x + 10] ^ state[x + 15] ^ state[x + 20];
        }
        for x in 0..5 {
            let d = c[(x + 4) % 5] ^ c[(x + 1) % 5].rotate_left(1);
            for y in 0..5 {
                state[x + 5 * y] ^= d;
            }
        }

        let mut b = [0u64; 25];
        for index in 0..25 {
            b[PI[index]] = state[index].rotate_left(ROTATION[index]);
        }

        for y in 0..5 {
            for x in 0..5 {
                state[x + 5 * y] =
                    b[x + 5 * y] ^ ((!b[((x + 1) % 5) + 5 * y]) & b[((x + 2) % 5) + 5 * y]);
            }
        }

        state[0] ^= round;
    }
}

pub const SAFETY_FOOTER: &str =
    "txguard does not replace simulation, audit, or wallet-level security checks.";

pub fn inspect(input: &TxInput, policy: &Policy) -> RiskReport {
    inspect_with_abi(input, policy, &[])
}

pub fn inspect_with_abi(input: &TxInput, policy: &Policy, abi: &[AbiFunction]) -> RiskReport {
    let decode_result = decode_bytes_with_abi(&input.data.0, abi);
    let action = decode_result.clone().ok();
    let mut findings = Vec::new();
    let decode_failed = decode_result.is_err() && !input.data.0.is_empty();

    if let Err(error) = &decode_result
        && policy.rules.warn_unknown_selector
    {
        findings.push(Finding {
            rule_id: "unknown-selector".to_string(),
            severity: Severity::Unknown,
            title: "Unknown selector".to_string(),
            description: match error {
                DecodeError::UnknownSelector(selector) => {
                    format!(
                        "txguard cannot decode selector {} without ABI.",
                        selector_hex(selector)
                    )
                }
                _ => format!("txguard cannot decode calldata: {error}."),
            },
            recommendation: Some(
                "Provide --abi or review this transaction with a simulator before signing."
                    .to_string(),
            ),
        });
    }

    if policy.rules.block_blocked_address {
        add_blocked_address_findings(input, action.as_ref(), policy, &mut findings);
    }

    if policy.rules.warn_unknown_target
        && input
            .to
            .as_ref()
            .is_some_and(|address| policy.address_context(address) == AddressContext::Unknown)
    {
        findings.push(Finding {
            rule_id: "unknown-target".to_string(),
            severity: Severity::Low,
            title: "Unknown target address".to_string(),
            description: "The transaction target is not in trusted_addresses or blocked_addresses."
                .to_string(),
            recommendation: Some(
                "Add the target to the address book if it is expected and trusted.".to_string(),
            ),
        });
    }

    if !input.value.is_zero() {
        let severity = if policy
            .limits
            .max_native_value_wei
            .as_ref()
            .is_some_and(|limit| input.value > *limit)
        {
            Severity::High
        } else {
            Severity::Low
        };
        findings.push(Finding {
            rule_id: "native-value-transfer".to_string(),
            severity,
            title: "Native value transfer".to_string(),
            description: format!("Transaction sends {} wei of native value.", input.value),
            recommendation: Some("Confirm the native value amount is intended.".to_string()),
        });

        if severity == Severity::High {
            findings.push(Finding {
                rule_id: "policy-violation".to_string(),
                severity: Severity::High,
                title: "Native value exceeds policy limit".to_string(),
                description: "Transaction value is greater than limits.max_native_value_wei."
                    .to_string(),
                recommendation: Some("Lower the value or update the policy limit.".to_string()),
            });
        }
    }

    if let Some(action) = &action {
        add_action_findings(action, policy, &mut findings);
    }

    apply_combination_upgrades(input, &mut findings, decode_failed);
    let severity = report_severity(&findings, decode_failed);
    let verdict = derive_verdict(&findings, severity, decode_failed);

    RiskReport {
        verdict,
        severity,
        confidence: if decode_failed {
            Confidence::Low
        } else {
            Confidence::High
        },
        action,
        findings,
    }
}

fn decode_bytes(bytes: &[u8]) -> Result<DecodedAction, DecodeError> {
    decode_bytes_with_abi(bytes, &[])
}

fn decode_bytes_with_abi(bytes: &[u8], abi: &[AbiFunction]) -> Result<DecodedAction, DecodeError> {
    if bytes.is_empty() {
        return Ok(DecodedAction {
            selector: [0, 0, 0, 0],
            signature: None,
            category: ActionCategory::Unknown,
            params: Vec::new(),
        });
    }
    if bytes.len() < 4 {
        return Err(DecodeError::CalldataTooShort);
    }

    let selector = [bytes[0], bytes[1], bytes[2], bytes[3]];
    if let Some(entry) = find_selector(selector) {
        let params = decode_params(&bytes[4..], entry.params)?;
        return Ok(DecodedAction {
            selector,
            signature: Some(entry.signature.to_string()),
            category: entry.category,
            params,
        });
    }

    if let Some(function) = abi.iter().find(|function| function.selector == selector) {
        let params = decode_abi_params(&bytes[4..], &function.params)?;
        return Ok(DecodedAction {
            selector,
            signature: Some(function.signature.clone()),
            category: ActionCategory::Unknown,
            params,
        });
    }

    Err(DecodeError::UnknownSelector(selector))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AddressContext {
    Trusted,
    Blocked,
    Unknown,
}

impl Policy {
    fn address_context(&self, address: &Address) -> AddressContext {
        if self
            .blocked_addresses
            .iter()
            .any(|entry| entry.address == *address)
        {
            AddressContext::Blocked
        } else if self
            .trusted_addresses
            .iter()
            .any(|entry| entry.address == *address)
        {
            AddressContext::Trusted
        } else {
            AddressContext::Unknown
        }
    }

    fn label(&self, address: &Address) -> Option<&str> {
        self.trusted_addresses
            .iter()
            .chain(self.blocked_addresses.iter())
            .find(|entry| entry.address == *address)
            .map(|entry| entry.label.as_str())
    }
}

fn add_blocked_address_findings(
    input: &TxInput,
    action: Option<&DecodedAction>,
    policy: &Policy,
    findings: &mut Vec<Finding>,
) {
    let mut blocked = Vec::new();
    if let Some(to) = &input.to
        && policy.address_context(to) == AddressContext::Blocked
    {
        blocked.push(format_address(policy, to));
    }

    if let Some(action) = action {
        for param in &action.params {
            if let DecodedValue::Address(address) = &param.value
                && policy.address_context(address) == AddressContext::Blocked
            {
                blocked.push(format!(
                    "{} {}",
                    param.name,
                    format_address(policy, address)
                ));
            }
        }
    }

    for address in blocked {
        findings.push(Finding {
            rule_id: "blocked-address".to_string(),
            severity: Severity::Critical,
            title: "Blocked address involved".to_string(),
            description: format!("{address} is listed in blocked_addresses."),
            recommendation: Some(
                "Do not sign this transaction unless the policy is wrong.".to_string(),
            ),
        });
    }
}

fn add_action_findings(action: &DecodedAction, policy: &Policy, findings: &mut Vec<Finding>) {
    match action.category {
        ActionCategory::Erc20Approve => add_erc20_approve_findings(action, policy, findings),
        ActionCategory::TokenTransfer => findings.push(Finding {
            rule_id: "erc20-transfer".to_string(),
            severity: Severity::Info,
            title: "ERC20 transfer".to_string(),
            description: "Transfers tokens to another address.".to_string(),
            recommendation: None,
        }),
        ActionCategory::TokenTransferFrom => findings.push(Finding {
            rule_id: "erc20-transfer-from".to_string(),
            severity: Severity::Medium,
            title: "ERC20/ERC721 transferFrom".to_string(),
            description: "Transfers tokens or NFTs using allowance or approval.".to_string(),
            recommendation: Some("Confirm the transfer source, recipient, and amount/token id.".to_string()),
        }),
        ActionCategory::Erc721ApprovalForAll => {
            add_erc721_approval_for_all_findings(action, policy, findings);
        }
        ActionCategory::OwnershipTransfer => {
            findings.push(Finding {
                rule_id: "ownership-transfer".to_string(),
                severity: Severity::High,
                title: "Ownership transfer".to_string(),
                description: "Transfers contract owner privileges to another address.".to_string(),
                recommendation: Some("Confirm the new owner is intended and controlled.".to_string()),
            });
            if policy.rules.block_ownership_transfer {
                findings.push(policy_violation(
                    Severity::Critical,
                    "Ownership transfer is blocked by policy",
                ));
            }
        }
        ActionCategory::OwnershipRenounce => findings.push(Finding {
            rule_id: "ownership-renounce".to_string(),
            severity: Severity::High,
            title: "Ownership renounce".to_string(),
            description:
                "This permanently relinquishes contract ownership. Confirm this is your intent; it cannot be undone."
                    .to_string(),
            recommendation: Some("Only proceed if permanent loss of owner control is intended.".to_string()),
        }),
        ActionCategory::ProxyUpgrade => {
            findings.push(Finding {
                rule_id: "proxy-upgrade".to_string(),
                severity: Severity::High,
                title: "Proxy upgrade".to_string(),
                description: "Changes the implementation used by an upgradeable proxy.".to_string(),
                recommendation: Some("Review the new implementation before signing.".to_string()),
            });
            if policy.rules.block_proxy_upgrade {
                findings.push(policy_violation(
                    Severity::Critical,
                    "Proxy upgrade is blocked by policy",
                ));
            }
        }
        ActionCategory::ProxyAdminChange => findings.push(Finding {
            rule_id: "proxy-admin-change".to_string(),
            severity: Severity::High,
            title: "Proxy admin change".to_string(),
            description: "Changes the admin of an upgradeable proxy.".to_string(),
            recommendation: Some("Confirm the new admin is intended and controlled.".to_string()),
        }),
        ActionCategory::Permit | ActionCategory::Unknown => {}
    }
}

fn add_erc20_approve_findings(
    action: &DecodedAction,
    policy: &Policy,
    findings: &mut Vec<Finding>,
) {
    let spender = address_param(action, "spender");
    let amount = uint_param(action, "amount");
    let context = spender
        .map(|address| policy.address_context(address))
        .unwrap_or(AddressContext::Unknown);

    let Some(amount) = amount else {
        return;
    };

    if amount.is_zero() {
        findings.push(Finding {
            rule_id: "erc20-approve-zero".to_string(),
            severity: Severity::Info,
            title: "ERC20 approval revoke".to_string(),
            description: "approve amount is zero, which usually revokes allowance.".to_string(),
            recommendation: None,
        });
        return;
    }

    if amount.is_max() {
        if !policy.rules.warn_erc20_unlimited_approval {
            return;
        }
        let severity = match context {
            AddressContext::Trusted if policy.defaults.allow_unlimited_approval_to_trusted => {
                Severity::Low
            }
            AddressContext::Trusted => Severity::Medium,
            AddressContext::Blocked => Severity::Critical,
            AddressContext::Unknown if policy.defaults.allow_unlimited_approval_to_unknown => {
                Severity::Medium
            }
            AddressContext::Unknown => Severity::High,
        };
        findings.push(Finding {
            rule_id: "erc20-approve-unlimited".to_string(),
            severity,
            title: "Unlimited ERC20 approval".to_string(),
            description: match spender {
                Some(address) => format!(
                    "Approves unlimited token allowance to {}.",
                    format_address(policy, address)
                ),
                None => "Approves unlimited token allowance.".to_string(),
            },
            recommendation: Some(
                "Use exact approval amount, or trust the spender in policy if expected."
                    .to_string(),
            ),
        });
    } else {
        let severity = match context {
            AddressContext::Trusted => Severity::Info,
            AddressContext::Blocked => Severity::Critical,
            AddressContext::Unknown => Severity::Low,
        };
        findings.push(Finding {
            rule_id: "erc20-approve-finite".to_string(),
            severity,
            title: "Finite ERC20 approval".to_string(),
            description: "Approves a finite token allowance.".to_string(),
            recommendation: None,
        });
    }
}

fn add_erc721_approval_for_all_findings(
    action: &DecodedAction,
    policy: &Policy,
    findings: &mut Vec<Finding>,
) {
    let approved = bool_param(action, "approved").unwrap_or(false);
    if !approved {
        findings.push(Finding {
            rule_id: "erc721-revoke-approval-for-all".to_string(),
            severity: Severity::Info,
            title: "ERC721 operator revoke".to_string(),
            description: "Revokes operator access for all NFTs in a collection.".to_string(),
            recommendation: None,
        });
        return;
    }

    if !policy.rules.warn_erc721_approval_for_all {
        return;
    }

    let context = address_param(action, "operator")
        .map(|address| policy.address_context(address))
        .unwrap_or(AddressContext::Unknown);
    findings.push(Finding {
        rule_id: "erc721-approval-for-all".to_string(),
        severity: match context {
            AddressContext::Trusted => Severity::Low,
            AddressContext::Blocked => Severity::Critical,
            AddressContext::Unknown => Severity::High,
        },
        title: "ERC721 approval for all".to_string(),
        description: "Grants an operator access to all NFTs in a collection.".to_string(),
        recommendation: Some("Only approve operators you trust.".to_string()),
    });
}

fn apply_combination_upgrades(input: &TxInput, findings: &mut [Finding], decode_failed: bool) {
    let has_unknown_target = findings
        .iter()
        .any(|finding| finding.rule_id == "unknown-target");
    let has_unlimited_approval = findings
        .iter()
        .any(|finding| finding.rule_id == "erc20-approve-unlimited");
    let has_native_value = !input.value.is_zero();

    if has_unknown_target && has_unlimited_approval {
        upgrade_finding(findings, "erc20-approve-unlimited", Severity::High);
    }
    if has_unknown_target && has_native_value {
        upgrade_finding(findings, "native-value-transfer", Severity::Medium);
    }
    if decode_failed && has_unknown_target && has_native_value {
        upgrade_finding(findings, "unknown-selector", Severity::Medium);
    }
}

fn upgrade_finding(findings: &mut [Finding], rule_id: &str, severity: Severity) {
    for finding in findings {
        if finding.rule_id == rule_id && severity_rank(severity) > severity_rank(finding.severity) {
            finding.severity = severity;
        }
    }
}

fn report_severity(findings: &[Finding], decode_failed: bool) -> Severity {
    let mut severity = Severity::Info;

    for finding in findings {
        if severity_rank(finding.severity) > severity_rank(severity) {
            severity = finding.severity;
        }
    }
    if decode_failed && severity_rank(severity) < severity_rank(Severity::Medium) {
        return Severity::Unknown;
    }
    severity
}

fn derive_verdict(findings: &[Finding], severity: Severity, decode_failed: bool) -> Verdict {
    // Priority order matches the v0.1 blueprint exactly.
    // 1. Blocked address or explicit policy block.
    if findings.iter().any(|finding| {
        finding.rule_id == "blocked-address"
            || (finding.rule_id == "policy-violation" && finding.severity == Severity::Critical)
    }) {
        return Verdict::Block;
    }
    // 2. Decode failure.
    if decode_failed {
        return Verdict::ReviewRequired;
    }
    // 3. Critical severity. 4. High/Medium. 5. Info/Low.
    match severity {
        Severity::Critical => Verdict::Block,
        Severity::High | Severity::Medium => Verdict::Warn,
        Severity::Info | Severity::Low => Verdict::Allow,
        Severity::Unknown => Verdict::Unknown,
    }
}

fn severity_rank(severity: Severity) -> u8 {
    match severity {
        Severity::Info => 0,
        Severity::Low => 1,
        Severity::Medium => 2,
        Severity::High => 3,
        Severity::Critical => 4,
        Severity::Unknown => 0,
    }
}

fn policy_violation(severity: Severity, title: &str) -> Finding {
    Finding {
        rule_id: "policy-violation".to_string(),
        severity,
        title: title.to_string(),
        description: "The transaction violates an explicit policy rule.".to_string(),
        recommendation: Some("Change the transaction or policy before signing.".to_string()),
    }
}

fn address_param<'a>(action: &'a DecodedAction, name: &str) -> Option<&'a Address> {
    action.params.iter().find_map(|param| {
        if param.name == name
            && let DecodedValue::Address(address) = &param.value
        {
            return Some(address);
        }
        None
    })
}

fn uint_param<'a>(action: &'a DecodedAction, name: &str) -> Option<&'a U256> {
    action.params.iter().find_map(|param| {
        if param.name == name
            && let DecodedValue::Uint(value) = &param.value
        {
            return Some(value);
        }
        None
    })
}

fn bool_param(action: &DecodedAction, name: &str) -> Option<bool> {
    action.params.iter().find_map(|param| {
        if param.name == name
            && let DecodedValue::Bool(value) = param.value
        {
            return Some(value);
        }
        None
    })
}

fn format_address(policy: &Policy, address: &Address) -> String {
    match policy.label(address) {
        Some(label) => format!("{address} ({label})"),
        None => address.to_string(),
    }
}

pub fn selector_registry() -> &'static [SelectorEntry] {
    SELECTORS
}

pub fn find_selector(selector: [u8; 4]) -> Option<&'static SelectorEntry> {
    SELECTORS.iter().find(|entry| entry.selector == selector)
}

pub fn decode_calldata(hex: &str) -> Result<DecodedAction, DecodeError> {
    let bytes = parse_hex(hex)?;
    decode_bytes(&bytes)
}

pub fn decode_calldata_with_abi(
    hex: &str,
    abi: &[AbiFunction],
) -> Result<DecodedAction, DecodeError> {
    let bytes = parse_hex(hex)?;
    decode_bytes_with_abi(&bytes, abi)
}

fn decode_params(data: &[u8], specs: &[ParamSpec]) -> Result<Vec<DecodedParam>, DecodeError> {
    let static_size = specs.len() * 32;
    if data.len() < static_size {
        return Err(DecodeError::InvalidAbi(format!(
            "expected at least {static_size} parameter bytes, got {}",
            data.len()
        )));
    }

    specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let word = word_at(data, index)?;
            let value = match spec.kind {
                ParamType::Address => DecodedValue::Address(Address::from_word(&word)),
                ParamType::Uint256 | ParamType::Uint8 => DecodedValue::Uint(U256::from_word(&word)),
                ParamType::Bool => DecodedValue::Bool(word[31] == 1),
                ParamType::Bytes32 => DecodedValue::Bytes32(word),
                ParamType::Bytes => DecodedValue::Bytes(Bytes(dynamic_bytes(data, &word)?)),
            };

            Ok(DecodedParam {
                name: spec.name.to_string(),
                kind: param_type_name(spec.kind).to_string(),
                value,
            })
        })
        .collect()
}

fn decode_abi_params(data: &[u8], specs: &[AbiParam]) -> Result<Vec<DecodedParam>, DecodeError> {
    let static_size = specs.len() * 32;
    if data.len() < static_size {
        return Err(DecodeError::InvalidAbi(format!(
            "expected at least {static_size} parameter bytes, got {}",
            data.len()
        )));
    }

    specs
        .iter()
        .enumerate()
        .map(|(index, spec)| {
            let word = word_at(data, index)?;
            let value = match spec.kind {
                ParamType::Address => DecodedValue::Address(Address::from_word(&word)),
                ParamType::Uint256 | ParamType::Uint8 => DecodedValue::Uint(U256::from_word(&word)),
                ParamType::Bool => DecodedValue::Bool(word[31] == 1),
                ParamType::Bytes32 => DecodedValue::Bytes32(word),
                ParamType::Bytes => DecodedValue::Bytes(Bytes(dynamic_bytes(data, &word)?)),
            };

            Ok(DecodedParam {
                name: spec.name.clone(),
                kind: param_type_name(spec.kind).to_string(),
                value,
            })
        })
        .collect()
}

fn word_at(data: &[u8], index: usize) -> Result<[u8; 32], DecodeError> {
    let start = index * 32;
    let end = start + 32;
    let bytes = data
        .get(start..end)
        .ok_or_else(|| DecodeError::InvalidAbi(format!("missing word at index {index}")))?;
    let mut word = [0u8; 32];
    word.copy_from_slice(bytes);
    Ok(word)
}

fn dynamic_bytes(data: &[u8], offset_word: &[u8; 32]) -> Result<Vec<u8>, DecodeError> {
    let offset = word_to_usize(offset_word)?;
    let len_word = data.get(offset..offset + 32).ok_or_else(|| {
        DecodeError::InvalidAbi("dynamic bytes length is out of range".to_string())
    })?;
    let mut len_bytes = [0u8; 32];
    len_bytes.copy_from_slice(len_word);
    let len = word_to_usize(&len_bytes)?;
    let start = offset + 32;
    let end = start + len;
    Ok(data
        .get(start..end)
        .ok_or_else(|| {
            DecodeError::InvalidAbi("dynamic bytes payload is out of range".to_string())
        })?
        .to_vec())
}

fn word_to_usize(word: &[u8; 32]) -> Result<usize, DecodeError> {
    if word[..24].iter().any(|byte| *byte != 0) {
        return Err(DecodeError::InvalidAbi(
            "offset or length exceeds usize".to_string(),
        ));
    }

    let mut bytes = [0u8; 8];
    bytes.copy_from_slice(&word[24..32]);
    Ok(u64::from_be_bytes(bytes) as usize)
}

fn param_type_name(kind: ParamType) -> &'static str {
    match kind {
        ParamType::Address => "address",
        ParamType::Uint256 => "uint256",
        ParamType::Uint8 => "uint8",
        ParamType::Bool => "bool",
        ParamType::Bytes => "bytes",
        ParamType::Bytes32 => "bytes32",
    }
}

pub fn parse_hex(input: &str) -> Result<Vec<u8>, DecodeError> {
    let value = input.strip_prefix("0x").unwrap_or(input);
    if !value.len().is_multiple_of(2) {
        return Err(DecodeError::InvalidHex("odd number of digits".to_string()));
    }

    (0..value.len())
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&value[index..index + 2], 16)
                .map_err(|_| DecodeError::InvalidHex(format!("non-hex byte at offset {index}")))
        })
        .collect()
}

pub fn selector_hex(selector: &[u8; 4]) -> String {
    format!(
        "0x{:02x}{:02x}{:02x}{:02x}",
        selector[0], selector[1], selector[2], selector[3]
    )
}

pub fn bytes_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(2 + bytes.len() * 2);
    output.push_str("0x");
    for byte in bytes {
        output.push_str(&format!("{byte:02x}"));
    }
    output
}

pub fn explain(topic: &str) -> Option<&'static str> {
    let normalized = topic.trim().to_ascii_lowercase();
    let key = if normalized.starts_with("0x") {
        let bytes = parse_hex(&normalized).ok()?;
        if bytes.len() != 4 {
            return None;
        }
        let selector = [bytes[0], bytes[1], bytes[2], bytes[3]];
        find_selector(selector)?.explain_key
    } else {
        normalized.as_str()
    };

    match key {
        "approve" => Some(APPROVE_EXPLAIN),
        "unlimited-approval" => Some(UNLIMITED_APPROVAL_EXPLAIN),
        "proxy-upgrade" => Some(PROXY_UPGRADE_EXPLAIN),
        "transfer" => Some(TRANSFER_EXPLAIN),
        "transfer-from" => Some(TRANSFER_FROM_EXPLAIN),
        "permit" => Some(PERMIT_EXPLAIN),
        "approval-for-all" => Some(APPROVAL_FOR_ALL_EXPLAIN),
        "ownership-transfer" => Some(OWNERSHIP_TRANSFER_EXPLAIN),
        "ownership-renounce" => Some(OWNERSHIP_RENOUNCE_EXPLAIN),
        "proxy-admin-change" => Some(PROXY_ADMIN_CHANGE_EXPLAIN),
        _ => None,
    }
}

const APPROVE_EXPLAIN: &str = r#"approve(address,uint256)

What it does:
  Allows another address to spend your ERC20 tokens.

Why it can be risky:
  If the amount is unlimited, the spender may transfer all current and future token balance.

When it is usually okay:
  - spender is a well-known router
  - amount is limited
  - approval is revoked after use

txguard checks:
  - whether spender is trusted
  - whether amount is unlimited
  - whether policy allows unlimited approval"#;

const UNLIMITED_APPROVAL_EXPLAIN: &str = r#"unlimited-approval

What it does:
  Grants a spender the maximum ERC20 allowance.

Why it can be risky:
  The spender can transfer any current or future balance until the approval is revoked.

txguard checks:
  - whether the spender is trusted
  - whether policy allows unlimited approval
  - whether the approval combines with other risky context"#;

const PROXY_UPGRADE_EXPLAIN: &str = r#"proxy-upgrade

What it does:
  Changes the implementation used by an upgradeable proxy.

Why it can be risky:
  A new implementation can change contract behavior and asset control paths.

txguard checks:
  - whether the call matches a known proxy admin selector
  - whether policy allows proxy upgrades without blocking"#;

const TRANSFER_EXPLAIN: &str = r#"transfer(address,uint256)

What it does:
  Transfers tokens to another address.

txguard checks:
  - recipient address context
  - transfer amount"#;

const TRANSFER_FROM_EXPLAIN: &str = r#"transferFrom(address,address,uint256)

What it does:
  Transfers tokens or NFTs from one address to another using allowance or approval.

Note:
  ERC20 and ERC721 use the same selector for this signature, so calldata alone cannot distinguish them."#;

const PERMIT_EXPLAIN: &str = r#"permit(address,address,uint256,uint256,uint8,bytes32,bytes32)

What it does:
  Sets ERC20 allowance by signature instead of a direct approval transaction.

txguard checks:
  - owner
  - spender
  - value
  - deadline"#;

const APPROVAL_FOR_ALL_EXPLAIN: &str = r#"setApprovalForAll(address,bool)

What it does:
  Grants or revokes operator access to all NFTs in a collection.

Why it can be risky:
  Approved operators can move any token from that collection."#;

const OWNERSHIP_TRANSFER_EXPLAIN: &str = r#"transferOwnership(address)

What it does:
  Transfers contract owner privileges to another address.

Why it can be risky:
  The new owner may control privileged functions."#;

const OWNERSHIP_RENOUNCE_EXPLAIN: &str = r#"renounceOwnership()

What it does:
  Permanently relinquishes contract ownership.

Why it can be risky:
  This cannot be undone. Confirm this is your intent."#;

const PROXY_ADMIN_CHANGE_EXPLAIN: &str = r#"changeAdmin(address)

What it does:
  Changes the admin of an upgradeable proxy.

Why it can be risky:
  The new admin may control future upgrades."#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_erc20_approve() {
        let data = concat!(
            "0x095ea7b3",
            "0000000000000000000000001111111111111111111111111111111111111111",
            "000000000000000000000000000000000000000000000000000000000000002a"
        );

        let action = decode_calldata(data).unwrap();

        assert_eq!(
            action.signature.as_deref(),
            Some("approve(address,uint256)")
        );
        assert_eq!(action.params.len(), 2);
    }

    #[test]
    fn explains_selector() {
        assert!(
            explain("0x095ea7b3")
                .unwrap()
                .contains("approve(address,uint256)")
        );
    }

    #[test]
    fn keccak_matches_ethereum_function_selector() {
        let hash = keccak256(b"approve(address,uint256)");
        assert_eq!(
            [hash[0], hash[1], hash[2], hash[3]],
            [0x09, 0x5e, 0xa7, 0xb3]
        );
    }

    #[test]
    fn parses_local_abi_and_decodes_custom_function() {
        let abi = parse_abi_json(
            r#"[
  {
    "type": "function",
    "name": "sweep",
    "inputs": [
      {"name": "recipient", "type": "address"},
      {"name": "amount", "type": "uint256"}
    ]
  }
]"#,
        )
        .unwrap();
        let selector = selector_hex(&abi[0].selector);
        let calldata = format!(
            "{selector}0000000000000000000000001111111111111111111111111111111111111111000000000000000000000000000000000000000000000000000000000000002a"
        );

        let action = decode_calldata_with_abi(&calldata, &abi).unwrap();

        assert_eq!(action.signature.as_deref(), Some("sweep(address,uint256)"));
        assert_eq!(action.category, ActionCategory::Unknown);
        assert_eq!(action.params[0].name, "recipient");
        assert_eq!(action.params[1].name, "amount");
    }

    #[test]
    fn merges_address_book_labels_into_policy_reports() {
        let mut policy = Policy::default();
        let book = parse_policy_toml(
            r#"
[trusted_addresses]
"0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" = "Demo Token"
"0x1111111111111111111111111111111111111111" = "Permit2"
"#,
        )
        .unwrap();
        merge_address_book(&mut policy, book);
        let input = tx_input(approve_calldata(
            "1111111111111111111111111111111111111111",
            &"ff".repeat(32),
        ));

        let report = inspect(&input, &policy);

        assert_eq!(report.severity, Severity::Low);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.description.contains("Permit2"))
        );
    }

    #[test]
    fn parses_policy_addresses_and_limits() {
        let policy = parse_policy_toml(
            r#"
[project]
name = "example"
default_chain = "base"

[trusted_addresses]
"0x1111111111111111111111111111111111111111" = "Permit2"

[blocked_addresses]
"0x2222222222222222222222222222222222222222" = "Bad"

[limits]
max_native_value_wei = "100"

[rules]
block_proxy_upgrade = true
"#,
        )
        .unwrap();

        assert_eq!(policy.project.name.as_deref(), Some("example"));
        assert_eq!(policy.trusted_addresses.len(), 1);
        assert_eq!(policy.blocked_addresses.len(), 1);
        assert_eq!(
            policy.limits.max_native_value_wei,
            Some(U256::from_u64(100))
        );
        assert!(policy.rules.block_proxy_upgrade);
    }

    #[test]
    fn inspect_unlimited_approval_to_unknown_spender_warns_high() {
        let input = tx_input(approve_calldata(
            "1111111111111111111111111111111111111111",
            &"ff".repeat(32),
        ));

        let report = inspect(&input, &Policy::default());

        assert_eq!(report.verdict, Verdict::Warn);
        assert_eq!(report.severity, Severity::High);
        assert!(report.findings.iter().any(|finding| {
            finding.rule_id == "erc20-approve-unlimited" && finding.severity == Severity::High
        }));
    }

    #[test]
    fn inspect_unlimited_approval_to_trusted_spender_is_low_when_target_trusted() {
        let mut policy = Policy::default();
        policy.trusted_addresses.push(AddressLabel {
            address: Address::parse("0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap(),
            label: "Token".to_string(),
        });
        policy.trusted_addresses.push(AddressLabel {
            address: Address::parse("0x1111111111111111111111111111111111111111").unwrap(),
            label: "Permit2".to_string(),
        });
        let input = tx_input(approve_calldata(
            "1111111111111111111111111111111111111111",
            &"ff".repeat(32),
        ));

        let report = inspect(&input, &policy);

        assert_eq!(report.verdict, Verdict::Allow);
        assert_eq!(report.severity, Severity::Low);
    }

    #[test]
    fn inspect_unknown_selector_with_native_value_and_unknown_target_requires_review_medium() {
        let mut input = tx_input("0x12345678".to_string());
        input.value = U256::from_u64(1);

        let report = inspect(&input, &Policy::default());

        assert_eq!(report.verdict, Verdict::ReviewRequired);
        assert_eq!(report.severity, Severity::Medium);
    }

    #[test]
    fn inspect_blocked_address_blocks() {
        let mut policy = Policy::default();
        policy.blocked_addresses.push(AddressLabel {
            address: Address::parse("0x1111111111111111111111111111111111111111").unwrap(),
            label: "Bad Spender".to_string(),
        });
        let input = tx_input(approve_calldata(
            "1111111111111111111111111111111111111111",
            "000000000000000000000000000000000000000000000000000000000000002a",
        ));

        let report = inspect(&input, &policy);

        assert_eq!(report.verdict, Verdict::Block);
        assert_eq!(report.severity, Severity::Critical);
    }

    #[test]
    fn inspect_renounce_ownership_is_high_not_critical() {
        let input = tx_input("0x715018a6".to_string());

        let report = inspect(&input, &Policy::default());

        assert_eq!(report.verdict, Verdict::Warn);
        assert_eq!(report.severity, Severity::High);
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule_id == "ownership-renounce")
        );
    }

    #[test]
    fn inspect_json_shape_fields_are_stable_in_core_model() {
        let input = tx_input("0x12345678".to_string());
        let report = inspect(&input, &Policy::default());

        assert_eq!(report.verdict, Verdict::ReviewRequired);
        assert_eq!(report.severity, Severity::Unknown);
        assert_eq!(report.confidence, Confidence::Low);
        assert!(report.action.is_none());
        assert_eq!(report.findings[0].rule_id, "unknown-selector");
    }

    fn tx_input(data: String) -> TxInput {
        TxInput {
            chain_id: Some(8453),
            from: None,
            to: Some(Address::parse("0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()),
            value: U256::zero(),
            data: Bytes(parse_hex(&data).unwrap()),
        }
    }

    fn approve_calldata(spender_without_prefix: &str, amount_word: &str) -> String {
        format!("0x095ea7b3000000000000000000000000{spender_without_prefix}{amount_word}")
    }
}
