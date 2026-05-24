use std::env;
use std::fs;
use std::process;

use txguard_core::{
    Address, AddressLabel, Bytes, DecodedAction, DecodedValue, Finding, Policy, RiskReport,
    SAFETY_FOOTER, TxInput, U256, bytes_hex, decode_calldata, decode_calldata_with_abi, explain,
    inspect_with_abi, merge_address_book, parse_abi_json, parse_hex, parse_policy_toml,
    selector_hex, selector_registry,
};

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let Some(command) = args.next() else {
        print_usage();
        return Ok(());
    };

    match command.as_str() {
        "explain" => {
            let topic = args.next().ok_or("missing topic or selector")?;
            let text =
                explain(&topic).ok_or_else(|| format!("no explanation found for {topic}"))?;
            println!("{text}");
        }
        "decode" => {
            let options = DecodeOptions::parse(args.collect())?;
            let abi = load_abi(options.abi_path.as_deref())?;
            let action = if abi.is_empty() {
                decode_calldata(&options.data).map_err(|error| error.to_string())?
            } else {
                decode_calldata_with_abi(&options.data, &abi).map_err(|error| error.to_string())?
            };
            match options.output.as_str() {
                "human" => print_action_human(&action),
                "json" => println!("{}", decode_json(&action)),
                other => return Err(format!("unsupported output format: {other}")),
            }
        }
        "inspect" => {
            let options = InspectOptions::parse(args.collect())?;
            let policy = load_policy(
                options.policy_path.as_deref(),
                options.address_book_path.as_deref(),
            )?;
            let abi = load_abi(options.abi_path.as_deref())?;
            let report = inspect_with_abi(&options.input, &policy, &abi);
            match options.output.as_str() {
                "human" => print_report_human(&report),
                "json" => println!("{}", report_json(&report)),
                other => return Err(format!("unsupported output format: {other}")),
            }
        }
        "policy" => match args.next().as_deref() {
            Some("check") => {
                let path = args.next().ok_or("missing policy path")?;
                let contents =
                    fs::read_to_string(&path).map_err(|error| format!("{path}: {error}"))?;
                parse_policy_toml(&contents).map_err(|error| error.to_string())?;
                println!("Policy OK: {path}");
            }
            _ => return Err("usage: txguard policy check <path>".to_string()),
        },
        "address-book" => run_address_book(args.collect())?,
        "selectors" => {
            for entry in selector_registry() {
                println!("{} {}", selector_hex(&entry.selector), entry.signature);
            }
        }
        "-h" | "--help" | "help" => print_usage(),
        other => return Err(format!("unknown command: {other}")),
    }

    Ok(())
}

struct DecodeOptions {
    data: String,
    abi_path: Option<String>,
    output: String,
}

struct InspectOptions {
    input: TxInput,
    policy_path: Option<String>,
    address_book_path: Option<String>,
    abi_path: Option<String>,
    output: String,
}

impl InspectOptions {
    fn parse(args: Vec<String>) -> Result<Self, String> {
        let mut chain_id = None;
        let mut from = None;
        let mut to = None;
        let mut value = U256::zero();
        let mut data = Bytes(Vec::new());
        let mut policy_path = None;
        let mut address_book_path = None;
        let mut abi_path = None;
        let mut output = "human".to_string();
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--chain" => {
                    index += 1;
                    chain_id = Some(parse_chain(
                        args.get(index).ok_or("--chain requires a value")?,
                    )?);
                }
                "--from" => {
                    index += 1;
                    from = Some(
                        Address::parse(args.get(index).ok_or("--from requires a value")?)
                            .map_err(|error| error.to_string())?,
                    );
                }
                "--to" => {
                    index += 1;
                    to = Some(
                        Address::parse(args.get(index).ok_or("--to requires a value")?)
                            .map_err(|error| error.to_string())?,
                    );
                }
                "--value" => {
                    index += 1;
                    value =
                        U256::from_decimal_str(args.get(index).ok_or("--value requires a value")?)
                            .map_err(|error| error.to_string())?;
                }
                "--data" => {
                    index += 1;
                    data = Bytes(
                        parse_hex(args.get(index).ok_or("--data requires a value")?)
                            .map_err(|error| error.to_string())?,
                    );
                }
                "--policy" => {
                    index += 1;
                    policy_path = Some(args.get(index).ok_or("--policy requires a value")?.clone());
                }
                "--address-book" => {
                    index += 1;
                    address_book_path = Some(
                        args.get(index)
                            .ok_or("--address-book requires a value")?
                            .clone(),
                    );
                }
                "--abi" => {
                    index += 1;
                    abi_path = Some(args.get(index).ok_or("--abi requires a value")?.clone());
                }
                "--output" | "-o" => {
                    index += 1;
                    output = args.get(index).ok_or("--output requires a value")?.clone();
                }
                other => return Err(format!("unknown inspect option: {other}")),
            }
            index += 1;
        }

        Ok(Self {
            input: TxInput {
                chain_id,
                from,
                to: Some(to.ok_or("missing --to address")?),
                value,
                data,
            },
            policy_path,
            address_book_path,
            abi_path,
            output,
        })
    }
}

impl DecodeOptions {
    fn parse(args: Vec<String>) -> Result<Self, String> {
        let mut data = None;
        let mut abi_path = None;
        let mut output = "human".to_string();
        let mut index = 0;

        while index < args.len() {
            match args[index].as_str() {
                "--data" => {
                    index += 1;
                    data = Some(args.get(index).ok_or("--data requires a value")?.clone());
                }
                "--abi" => {
                    index += 1;
                    abi_path = Some(args.get(index).ok_or("--abi requires a value")?.clone());
                }
                "--output" | "-o" => {
                    index += 1;
                    output = args.get(index).ok_or("--output requires a value")?.clone();
                }
                value if value.starts_with('-') => {
                    return Err(format!("unknown decode option: {value}"));
                }
                value => {
                    data = Some(value.to_string());
                }
            }
            index += 1;
        }

        Ok(Self {
            data: data.ok_or("missing calldata; pass --data 0x...")?,
            abi_path,
            output,
        })
    }
}

fn print_usage() {
    println!(
        r#"txguard

Usage:
  txguard explain <topic-or-selector>
  txguard decode --data <0xcalldata> [--abi contract.json] [--output human|json]
  txguard inspect --to <address> --data <0xcalldata> [--abi contract.json] [--address-book txguard-address-book.toml] [--value wei] [--policy txguard.toml] [--output human|json]
  txguard policy check <txguard.toml>
  txguard address-book add <address> <label> [--file path] [--blocked]
  txguard address-book remove <address> [--file path]
  txguard address-book list [--file path]
  txguard address-book resolve <address> [--file path]
  txguard selectors

Examples:
  txguard explain approve
  txguard explain 0x095ea7b3
  txguard decode --data 0x095ea7b3...
  txguard decode --data 0x095ea7b3... --output json
  txguard inspect --to 0x1111111111111111111111111111111111111111 --data 0x095ea7b3..."#
    );
}

fn print_action_human(action: &DecodedAction) {
    print!("{}", action_human(action));
}

fn action_human(action: &DecodedAction) -> String {
    let mut output = String::new();
    output.push_str("Decoded action:\n");
    output.push_str(&format!(
        "  {}\n",
        action.signature.as_deref().unwrap_or("unknown function")
    ));
    output.push_str(&format!("  Selector: {}\n", selector_hex(&action.selector)));
    output.push_str(&format!("  Category: {}\n", action.category.as_str()));

    if !action.params.is_empty() {
        output.push('\n');
        output.push_str("Parameters:\n");
        for param in &action.params {
            output.push_str(&format!(
                "  {} ({}) = {}",
                param.name,
                param.kind,
                value_human(&param.value)
            ));
            output.push('\n');
        }
    }
    output
}

fn print_report_human(report: &RiskReport) {
    print!("{}", report_human(report));
}

fn report_human(report: &RiskReport) -> String {
    let mut output = String::new();
    output.push_str(&format!("Verdict: {}\n", report.verdict.as_str()));
    output.push_str(&format!("Severity: {}\n", report.severity.as_str()));

    if let Some(action) = &report.action
        && action.signature.is_some()
    {
        output.push('\n');
        output.push_str(&action_human(action));
    }

    if !report.findings.is_empty() {
        output.push('\n');
        output.push_str("Findings:\n");
        for finding in &report.findings {
            output.push_str(&format!(
                "  [{}] {}\n",
                finding.severity.as_str(),
                finding.title
            ));
            output.push_str(&format!("    Rule: {}\n", finding.rule_id));
            output.push_str(&format!("    {}\n", finding.description));
            if let Some(recommendation) = &finding.recommendation {
                output.push_str(&format!("    Recommendation: {recommendation}\n"));
            }
        }
    }

    output.push('\n');
    output.push_str(&format!("Note: {SAFETY_FOOTER}\n"));
    output
}

fn value_human(value: &DecodedValue) -> String {
    match value {
        DecodedValue::Address(address) => address.to_string(),
        DecodedValue::Uint(value) => value.to_string(),
        DecodedValue::Bool(value) => value.to_string(),
        DecodedValue::Bytes(bytes) => bytes_hex(&bytes.0),
        DecodedValue::Bytes32(bytes) => bytes_hex(bytes),
    }
}

fn action_json(action: &DecodedAction) -> String {
    let params = action
        .params
        .iter()
        .map(|param| {
            format!(
                r#"{{"name":"{}","kind":"{}","value":{}}}"#,
                json_escape(&param.name),
                json_escape(&param.kind),
                value_json(&param.value)
            )
        })
        .collect::<Vec<_>>()
        .join(",");

    format!(
        r#"{{"selector":"{}","signature":{},"category":"{}","params":[{}]}}"#,
        selector_hex(&action.selector),
        option_string_json(action.signature.as_deref()),
        action.category.as_str(),
        params
    )
}

fn decode_json(action: &DecodedAction) -> String {
    // A successful decode is always high confidence (exact selector / keccak match).
    format!(
        r#"{{"confidence":"HIGH","action":{}}}"#,
        action_json(action)
    )
}

fn report_json(report: &RiskReport) -> String {
    let action = report
        .action
        .as_ref()
        .filter(|action| action.signature.is_some())
        .map(action_json)
        .unwrap_or_else(|| "null".to_string());
    let findings = report
        .findings
        .iter()
        .map(finding_json)
        .collect::<Vec<_>>()
        .join(",");

    format!(
        r#"{{"verdict":"{}","severity":"{}","confidence":"{}","action":{},"findings":[{}],"footer":{}}}"#,
        report.verdict.as_str(),
        report.severity.as_str(),
        report.confidence.as_str(),
        action,
        findings,
        quoted(SAFETY_FOOTER)
    )
}

fn finding_json(finding: &Finding) -> String {
    format!(
        r#"{{"rule_id":{},"severity":"{}","title":{},"description":{},"recommendation":{}}}"#,
        quoted(&finding.rule_id),
        finding.severity.as_str(),
        quoted(&finding.title),
        quoted(&finding.description),
        option_string_json(finding.recommendation.as_deref())
    )
}

fn value_json(value: &DecodedValue) -> String {
    match value {
        DecodedValue::Address(address) => quoted(&address.to_string()),
        DecodedValue::Uint(value) => quoted(&value.to_string()),
        DecodedValue::Bool(value) => value.to_string(),
        DecodedValue::Bytes(bytes) => quoted(&bytes_hex(&bytes.0)),
        DecodedValue::Bytes32(bytes) => quoted(&bytes_hex(bytes)),
    }
}

fn option_string_json(value: Option<&str>) -> String {
    value.map(quoted).unwrap_or_else(|| "null".to_string())
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", json_escape(value))
}

fn json_escape(value: &str) -> String {
    value
        .chars()
        .flat_map(|ch| match ch {
            '"' => "\\\"".chars().collect::<Vec<_>>(),
            '\\' => "\\\\".chars().collect(),
            '\n' => "\\n".chars().collect(),
            '\r' => "\\r".chars().collect(),
            '\t' => "\\t".chars().collect(),
            other => vec![other],
        })
        .collect()
}

fn load_policy(
    policy_path: Option<&str>,
    address_book_path: Option<&str>,
) -> Result<Policy, String> {
    let mut policy = if let Some(path) = policy_path {
        let contents = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        parse_policy_toml(&contents).map_err(|error| error.to_string())?
    } else {
        Policy::default()
    };

    if let Some(path) = address_book_path {
        let contents = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
        let address_book = parse_policy_toml(&contents).map_err(|error| error.to_string())?;
        merge_address_book(&mut policy, address_book);
    }

    Ok(policy)
}

fn load_abi(path: Option<&str>) -> Result<Vec<txguard_core::AbiFunction>, String> {
    let Some(path) = path else {
        return Ok(Vec::new());
    };
    let contents = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    parse_abi_json(&contents).map_err(|error| error.to_string())
}

fn run_address_book(args: Vec<String>) -> Result<(), String> {
    let Some(command) = args.first() else {
        return Err("usage: txguard address-book <add|remove|list|resolve>".to_string());
    };

    match command.as_str() {
        "add" => address_book_add(&args[1..]),
        "remove" => address_book_remove(&args[1..]),
        "list" => address_book_list(&args[1..]),
        "resolve" => address_book_resolve(&args[1..]),
        other => Err(format!("unknown address-book command: {other}")),
    }
}

fn address_book_add(args: &[String]) -> Result<(), String> {
    let (file, blocked, positional) = parse_address_book_args(args)?;
    if positional.len() < 2 {
        return Err(
            "usage: txguard address-book add <address> <label> [--file path] [--blocked]"
                .to_string(),
        );
    }
    let address = Address::parse(&positional[0]).map_err(|error| error.to_string())?;
    let label = positional[1..].join(" ");
    let mut book = load_address_book(&file)?;
    let entry = AddressLabel { address, label };
    if blocked {
        upsert_cli_address(&mut book.blocked_addresses, entry);
    } else {
        upsert_cli_address(&mut book.trusted_addresses, entry);
    }
    save_address_book(&file, &book)?;
    println!("Address book updated: {file}");
    Ok(())
}

fn address_book_remove(args: &[String]) -> Result<(), String> {
    let (file, _, positional) = parse_address_book_args(args)?;
    if positional.len() != 1 {
        return Err("usage: txguard address-book remove <address> [--file path]".to_string());
    }
    let address = Address::parse(&positional[0]).map_err(|error| error.to_string())?;
    let mut book = load_address_book(&file)?;
    book.trusted_addresses
        .retain(|entry| entry.address != address);
    book.blocked_addresses
        .retain(|entry| entry.address != address);
    save_address_book(&file, &book)?;
    println!("Address removed: {address}");
    Ok(())
}

fn address_book_list(args: &[String]) -> Result<(), String> {
    let (file, _, positional) = parse_address_book_args(args)?;
    if !positional.is_empty() {
        return Err("usage: txguard address-book list [--file path]".to_string());
    }
    let book = load_address_book(&file)?;
    for entry in &book.trusted_addresses {
        println!("trusted {} {}", entry.address, entry.label);
    }
    for entry in &book.blocked_addresses {
        println!("blocked {} {}", entry.address, entry.label);
    }
    Ok(())
}

fn address_book_resolve(args: &[String]) -> Result<(), String> {
    let (file, _, positional) = parse_address_book_args(args)?;
    if positional.len() != 1 {
        return Err("usage: txguard address-book resolve <address> [--file path]".to_string());
    }
    let address = Address::parse(&positional[0]).map_err(|error| error.to_string())?;
    let book = load_address_book(&file)?;
    if let Some(entry) = book
        .trusted_addresses
        .iter()
        .find(|entry| entry.address == address)
    {
        println!("trusted {} {}", entry.address, entry.label);
        return Ok(());
    }
    if let Some(entry) = book
        .blocked_addresses
        .iter()
        .find(|entry| entry.address == address)
    {
        println!("blocked {} {}", entry.address, entry.label);
        return Ok(());
    }
    println!("unknown {address}");
    Ok(())
}

fn parse_address_book_args(args: &[String]) -> Result<(String, bool, Vec<String>), String> {
    let mut file = "txguard-address-book.toml".to_string();
    let mut blocked = false;
    let mut positional = Vec::new();
    let mut index = 0;

    while index < args.len() {
        match args[index].as_str() {
            "--file" => {
                index += 1;
                file = args.get(index).ok_or("--file requires a value")?.clone();
            }
            "--blocked" => blocked = true,
            value => positional.push(value.to_string()),
        }
        index += 1;
    }

    Ok((file, blocked, positional))
}

fn load_address_book(path: &str) -> Result<Policy, String> {
    match fs::read_to_string(path) {
        Ok(contents) => parse_policy_toml(&contents).map_err(|error| error.to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Policy::default()),
        Err(error) => Err(format!("{path}: {error}")),
    }
}

fn save_address_book(path: &str, book: &Policy) -> Result<(), String> {
    let mut output = String::new();
    output.push_str("[trusted_addresses]\n");
    for entry in &book.trusted_addresses {
        output.push_str(&format!(
            "\"{}\" = \"{}\"\n",
            entry.address,
            toml_escape(&entry.label)
        ));
    }
    output.push_str("\n[blocked_addresses]\n");
    for entry in &book.blocked_addresses {
        output.push_str(&format!(
            "\"{}\" = \"{}\"\n",
            entry.address,
            toml_escape(&entry.label)
        ));
    }
    fs::write(path, output).map_err(|error| format!("{path}: {error}"))
}

fn upsert_cli_address(addresses: &mut Vec<AddressLabel>, address: AddressLabel) {
    if let Some(existing) = addresses
        .iter_mut()
        .find(|existing| existing.address == address.address)
    {
        existing.label = address.label;
    } else {
        addresses.push(address);
    }
}

fn toml_escape(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"")
}

fn parse_chain(value: &str) -> Result<u64, String> {
    match value {
        "mainnet" | "ethereum" => Ok(1),
        "base" => Ok(8453),
        "optimism" => Ok(10),
        "arbitrum" => Ok(42161),
        "polygon" => Ok(137),
        other => other
            .parse::<u64>()
            .map_err(|_| format!("unknown chain: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_report_snapshot_omits_confidence_and_keeps_footer() {
        let input = TxInput {
            chain_id: Some(8453),
            from: None,
            to: Some(Address::parse("0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()),
            value: U256::zero(),
            data: Bytes(parse_hex("0x715018a6").unwrap()),
        };
        let report = inspect_with_abi(&input, &Policy::default(), &[]);

        let output = report_human(&report);

        assert!(output.contains("Verdict: WARN\nSeverity: HIGH\n"));
        assert!(output.contains("renounceOwnership()"));
        assert!(output.contains(SAFETY_FOOTER));
        assert!(!output.contains("Confidence"));
    }

    #[test]
    fn report_json_includes_confidence() {
        let input = TxInput {
            chain_id: Some(8453),
            from: None,
            to: Some(Address::parse("0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap()),
            value: U256::zero(),
            data: Bytes(parse_hex("0x12345678").unwrap()),
        };
        let report = inspect_with_abi(&input, &Policy::default(), &[]);

        let output = report_json(&report);

        assert!(output.contains(r#""confidence":"LOW""#));
        assert!(output.contains(r#""verdict":"REVIEW_REQUIRED""#));
    }

    #[test]
    fn decode_json_carries_confidence_outside_action_object() {
        let action = decode_calldata(
            "0x095ea7b30000000000000000000000001111111111111111111111111111111111111111000000000000000000000000000000000000000000000000000000000000002a",
        )
        .unwrap();

        let json = decode_json(&action);

        assert!(json.starts_with(r#"{"confidence":"HIGH","action":{"#));
        // confidence lives on the result, not duplicated inside the action object.
        assert!(action_json(&action).starts_with(r#"{"selector":"#));
    }

    fn report_for(to: &str, data: &str, value: U256, policy: &Policy) -> RiskReport {
        let input = TxInput {
            chain_id: None,
            from: None,
            to: Some(Address::parse(to).unwrap()),
            value,
            data: Bytes(parse_hex(data).unwrap()),
        };
        inspect_with_abi(&input, policy, &[])
    }

    fn default_example_policy() -> Policy {
        parse_policy_toml(include_str!("../../../examples/policies/default.toml")).unwrap()
    }

    #[test]
    fn human_output_matches_unlimited_approval_unknown_fixture() {
        let report = report_for(
            "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "0x095ea7b30000000000000000000000002222222222222222222222222222222222222222ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            U256::zero(),
            &default_example_policy(),
        );

        assert_eq!(
            report_human(&report).trim_end(),
            include_str!("../../../examples/reports/unlimited-approval-unknown.txt").trim_end()
        );
    }

    #[test]
    fn human_output_matches_unlimited_approval_trusted_fixture() {
        let report = report_for(
            "0xaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "0x095ea7b30000000000000000000000001111111111111111111111111111111111111111ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff",
            U256::zero(),
            &default_example_policy(),
        );

        assert_eq!(
            report_human(&report).trim_end(),
            include_str!("../../../examples/reports/unlimited-approval-trusted.txt").trim_end()
        );
    }

    #[test]
    fn human_output_matches_unknown_selector_native_value_fixture() {
        let report = report_for(
            "0xbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
            "0x12345678",
            U256::from_u64(1),
            &Policy::default(),
        );

        assert_eq!(
            report_human(&report).trim_end(),
            include_str!("../../../examples/reports/unknown-selector-native-value.txt").trim_end()
        );
    }
}
