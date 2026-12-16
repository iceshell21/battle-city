//! Run reports in text formats.

/// Result of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// Zero-based run index.
    pub run: u32,
    /// Seed used by the run.
    pub seed: u32,
    /// Number of fixed steps executed.
    pub ticks: u32,
    /// FNV-1a fingerprint of the sampled simulation state.
    pub fingerprint: u64,
    /// Invariant violations found during the run.
    pub violations: Vec<String>,
}

impl RunReport {
    /// Whether the run passed every invariant.
    pub fn passed(&self) -> bool {
        self.violations.is_empty()
    }

    /// Formats the run as one JSON object.
    pub fn to_json(&self) -> String {
        let violations: Vec<String> = self
            .violations
            .iter()
            .map(|v| format!("\"{}\"", escape_json(v)))
            .collect();
        format!(
            "{{\"run\":{},\"seed\":{},\"ticks\":{},\"fingerprint\":\"0x{:016x}\",\"passed\":{},\"violations\":[{}]}}",
            self.run,
            self.seed,
            self.ticks,
            self.fingerprint,
            self.passed(),
            violations.join(",")
        )
    }
}

/// Formats all runs as one JUnit XML suite.
pub fn junit_suite(name: &str, reports: &[RunReport]) -> String {
    let failures = reports.iter().filter(|r| !r.passed()).count();
    let mut out = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuite name=\"{}\" tests=\"{}\" failures=\"{}\">\n",
        escape_xml(name),
        reports.len(),
        failures
    );
    for report in reports {
        let case = format!("run-{}-seed-{}", report.run, report.seed);
        if report.passed() {
            out.push_str(&format!("  <testcase name=\"{case}\" time=\"0\"/>\n"));
        } else {
            out.push_str(&format!(
                "  <testcase name=\"{case}\" time=\"0\">\n    <failure message=\"{}\"/>\n  </testcase>\n",
                escape_xml(&report.violations.join("; "))
            ));
        }
    }
    out.push_str("</testsuite>\n");
    out
}

fn escape_json(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn escape_xml(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(passed: bool) -> RunReport {
        RunReport {
            run: 0,
            seed: 5,
            ticks: 600,
            fingerprint: 0x1234,
            violations: if passed {
                Vec::new()
            } else {
                vec![String::from("tick 3: bad")]
            },
        }
    }

    #[test]
    fn test_formats_passed_json() {
        let json = report(true).to_json();
        assert!(json.contains("\"passed\":true"));
        assert!(json.contains("\"fingerprint\":\"0x0000000000001234\""));
        assert!(json.contains("\"violations\":[]"));
    }

    #[test]
    fn test_formats_failed_json() {
        let json = report(false).to_json();
        assert!(json.contains("\"passed\":false"));
        assert!(json.contains("\"tick 3: bad\""));
    }

    #[test]
    fn test_formats_junit_suite() {
        let xml = junit_suite("smoke", &[report(true), report(false)]);
        assert!(xml.contains("tests=\"2\""));
        assert!(xml.contains("failures=\"1\""));
        assert!(xml.contains("<failure message=\"tick 3: bad\"/>"));
    }
}
