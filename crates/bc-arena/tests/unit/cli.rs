use super::*;

fn parse(values: &[&str]) -> Result<Args, CliError> {
    Args::parse(values.iter().map(|v| v.to_string()))
}

#[test]
fn test_parses_all_options() {
    let args = parse(&[
        "--scenario",
        "smoke",
        "--runs",
        "3",
        "--seed",
        "7",
        "--output",
        "junit",
    ])
    .expect("arguments parse");
    assert_eq!(
        args,
        Args {
            scenario: String::from("smoke"),
            runs: 3,
            seed: 7,
            output: OutputFormat::Junit,
        }
    );
}

#[test]
fn test_uses_defaults() {
    assert_eq!(parse(&[]).expect("empty parses"), Args::default());
}

#[test]
fn test_rejects_missing_value() {
    let error = parse(&["--runs"]).expect_err("missing value");
    assert!(matches!(error, CliError::MissingValue(_)));
}

#[test]
fn test_rejects_invalid_number() {
    let error = parse(&["--runs", "many"]).expect_err("invalid number");
    assert!(matches!(error, CliError::InvalidNumber { .. }));
}

#[test]
fn test_rejects_unknown_argument() {
    let error = parse(&["--nope"]).expect_err("unknown argument");
    assert!(matches!(error, CliError::Unknown(_)));
}
