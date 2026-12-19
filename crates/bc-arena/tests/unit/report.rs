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
