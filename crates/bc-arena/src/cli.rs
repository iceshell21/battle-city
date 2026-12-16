//! Command-line interface of the arena runner.

/// Output format of a run report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// Machine-readable JSON lines.
    Json,
    /// JUnit XML suite.
    Junit,
}

/// Parsed command-line options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// Scenario name or path.
    pub scenario: String,
    /// Number of runs.
    pub runs: u32,
    /// Base seed.
    pub seed: u32,
    /// Report format.
    pub output: OutputFormat,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            scenario: String::from("smoke"),
            runs: 1,
            seed: 0,
            output: OutputFormat::Json,
        }
    }
}

/// Errors produced while parsing the command line.
#[derive(Debug, thiserror::Error)]
pub enum CliError {
    /// An option is missing its value.
    #[error("missing value for {0}")]
    MissingValue(String),
    /// An option is unknown.
    #[error("unknown argument: {0}")]
    Unknown(String),
    /// A numeric value is invalid.
    #[error("invalid number for {option}: {value}")]
    InvalidNumber {
        /// Option name.
        option: String,
        /// Offending value.
        value: String,
    },
    /// An enum-like value is invalid.
    #[error("invalid value for {option}: {value}")]
    InvalidValue {
        /// Option name.
        option: String,
        /// Offending value.
        value: String,
    },
}

impl Args {
    /// Parses arguments after the program name.
    pub fn parse<I>(iter: I) -> Result<Self, CliError>
    where
        I: IntoIterator<Item = String>,
    {
        let mut args = Self::default();
        let mut iter = iter.into_iter();
        while let Some(flag) = iter.next() {
            match flag.as_str() {
                "--scenario" => {
                    args.scenario = iter.next().ok_or(CliError::MissingValue(flag))?;
                }
                "--runs" => {
                    let Some(value) = iter.next() else {
                        return Err(CliError::MissingValue(flag));
                    };
                    args.runs = value.parse().map_err(|_| CliError::InvalidNumber {
                        option: flag,
                        value,
                    })?;
                }
                "--seed" => {
                    let Some(value) = iter.next() else {
                        return Err(CliError::MissingValue(flag));
                    };
                    args.seed = value.parse().map_err(|_| CliError::InvalidNumber {
                        option: flag,
                        value,
                    })?;
                }
                "--output" => {
                    let Some(value) = iter.next() else {
                        return Err(CliError::MissingValue(flag));
                    };
                    args.output = match value.as_str() {
                        "json" => OutputFormat::Json,
                        "junit" => OutputFormat::Junit,
                        _ => {
                            return Err(CliError::InvalidValue {
                                option: flag,
                                value,
                            })
                        }
                    };
                }
                other => return Err(CliError::Unknown(other.to_string())),
            }
        }
        Ok(args)
    }
}

#[cfg(test)]
mod tests {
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
}
