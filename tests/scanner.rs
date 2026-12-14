use serde_json::Value;
use std::{fs, path::PathBuf, process::Command};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

fn scan(name: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg(fixture(name))
        .arg("--json")
        .output()
        .expect("run Observatory CLI");
    assert!(
        output.status.success(),
        "scanner failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("valid JSON report")
}

#[test]
fn current_version_reads_structured_work_without_claiming_conformance() {
    let report = scan("current");
    assert_eq!(report["schema_version"], "0.6.0");
    assert_eq!(
        report["context_footprint"]["actual_prompt_usage"],
        "NOT_ASSESSED"
    );
    assert_eq!(report["context_footprint"]["conformance"], "NOT_ASSESSED");
    assert_eq!(report["work_index"]["status"], "STRUCTURALLY_VALID");
    assert_eq!(report["compatibility"]["protocol"]["value"], "2.7.1");
    assert_eq!(report["compatibility"]["format"], "READABLE");
    assert_eq!(report["compatibility"]["semantics"], "SUPPORTED");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
    assert!(report["context"]["conflicts"]
        .as_array()
        .expect("conflicts")
        .is_empty());
}

#[test]
fn cli_and_html_share_recorded_metric_provenance_without_claiming_verification() {
    let report = scan("current");
    assert_eq!(report["metrics"]["rule_version"], "declared-metrics-v2");
    assert_eq!(report["metrics"]["delivery"]["state"], "KNOWN");
    assert_eq!(report["metrics"]["delivery"]["completed"], 1);
    assert_eq!(report["metrics"]["delivery"]["applicable"], 1);
    assert_eq!(report["metrics"]["delivery"]["percent"], 100);
    assert_eq!(report["metrics"]["references"]["state"], "NOT_APPLICABLE");
    assert!(report["metrics"]["references"]["percent"].is_null());
    assert_eq!(report["metrics"]["dependencies"]["declared_edges"], 0);
    assert_eq!(report["metrics"]["independently_verified"], "NOT_ASSESSED");
    assert_eq!(report["metrics"]["historical_trend"], "NOT_ASSESSED");

    let run = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("report")
        .arg(fixture("current"))
        .arg("--output")
        .arg(std::env::temp_dir().join(format!("observatory-metrics-{}.html", std::process::id())))
        .output()
        .expect("offline report");
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let output =
        std::env::temp_dir().join(format!("observatory-metrics-{}.html", std::process::id()));
    let page = fs::read_to_string(&output).expect("offline report bytes");
    assert!(page.contains("Declared completion"));
    assert!(page.contains("100%"));
    assert!(page.contains("Dependency visibility"));
    assert!(page.contains("Static context footprint"));
    assert!(page.contains("Actual prompt / token usage"));
    assert!(page.contains("ADP Helpers"));
    assert!(page.contains("Audit installed Helpers"));
    assert!(page.contains("Uninstall ICP"));
    assert!(page.contains("Copy request: Show installed Helpers"));
    assert!(page.contains("Official catalogue / updates"));
    assert!(page.contains("Local guidance fingerprints"));
    assert!(page.contains("Approved source comparison"));
    assert!(!page.contains("<!--__GUIDANCE_FINGERPRINTS__-->"));
    assert!(page.contains("Automatic copy unavailable"));
    assert!(!page.contains("<!--__HELPER_CANDIDATES__-->"));
    assert!(page.contains("No compatible saved snapshots"));
    assert!(page.contains("NOT_ASSESSED"));
    assert!(page.contains("connect-src 'none'"));
    fs::remove_file(output).unwrap();
}

#[test]
fn dependency_only_invalid_workspace_has_provisional_charts_without_mutations() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let tick = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = std::env::temp_dir().join(format!(
        "observatory-partial-metrics-{}-{tick}",
        std::process::id()
    ));
    fs::create_dir_all(root.join(".project")).unwrap();
    let path = root.join(".project/WORK.json");
    let original = serde_json::to_vec(&serde_json::json!({
        "schema_version": 1,
        "project": "Synthetic dependency-drift fixture",
        "active_contract": "WORK-B",
        "contracts": [
            {"id":"WORK-A","title":"A","status":"verified","workstream":"core","depends_on":[]},
            {"id":"WORK-B","title":"B","status":"in_progress","workstream":"ui",
             "depends_on":["WORK-A","WORK-A","WORK-MISSING"]}
        ]
    }))
    .unwrap();
    fs::write(&path, &original).unwrap();

    let scan = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("scan")
        .arg(&root)
        .arg("--json")
        .output()
        .expect("scan fixture");
    assert!(
        scan.status.success(),
        "{}",
        String::from_utf8_lossy(&scan.stderr)
    );
    let report: Value = serde_json::from_slice(&scan.stdout).unwrap();
    assert_eq!(report["work_index"]["status"], "INVALID");
    assert_eq!(report["metrics"]["delivery"]["state"], "PARTIAL");
    assert_eq!(report["metrics"]["delivery"]["percent"], 50);
    assert_eq!(report["metrics"]["references"]["percent"], Value::Null);
    assert_eq!(report["metrics"]["dependencies"]["state"], "PARTIAL");
    let findings = report["work_index"]["findings"].as_array().unwrap();
    assert!(findings
        .iter()
        .any(|f| f["code"] == "work.duplicate_dependency"));
    assert!(findings
        .iter()
        .any(|f| f["code"] == "work.missing_dependency"));
    assert_eq!(fs::read(&path).unwrap(), original);

    let html_path = std::env::temp_dir().join(format!(
        "observatory-partial-view-{}-{tick}.html",
        std::process::id()
    ));
    let rendered = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("report")
        .arg(&root)
        .arg("--output")
        .arg(&html_path)
        .output()
        .expect("offline report");
    assert!(
        rendered.status.success(),
        "{}",
        String::from_utf8_lossy(&rendered.stderr)
    );
    let html = fs::read_to_string(&html_path).unwrap();
    assert!(html.contains("Recorded verified share · provisional"));
    assert!(html.contains("work.duplicate_dependency"));
    assert!(html.contains("work.missing_dependency"));
    assert!(html.contains("50%"));
    assert!(html.contains("PROVISIONAL"));
    assert!(html.contains("Source text in report"));
    assert_eq!(fs::read(&path).unwrap(), original);
    fs::remove_file(html_path).unwrap();
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn unknown_work_index_does_not_create_false_metric_percentages() {
    for name in ["partial", "malformed", "future"] {
        let report = scan(name);
        assert_eq!(report["metrics"]["delivery"]["state"], "UNKNOWN");
        assert!(report["metrics"]["delivery"]["percent"].is_null());
        assert!(report["metrics"]["references"]["percent"].is_null());
        assert_eq!(report["metrics"]["dependencies"]["state"], "UNKNOWN");
    }
}

#[test]
fn adp_280_assignment_fixture_is_supported_without_verified_completion() {
    let report = scan("adp-280");
    assert_eq!(report["compatibility"]["protocol"]["value"], "2.8.0");
    assert_eq!(report["compatibility"]["format"], "READABLE");
    assert_eq!(report["compatibility"]["semantics"], "SUPPORTED");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
    assert_eq!(report["work_index"]["status"], "STRUCTURALLY_VALID");
    assert_eq!(
        report["work_index"]["contracts"][0]["status"],
        "in_progress"
    );
    let findings = report["work_index"]["findings"].as_array().unwrap();
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn absent_optional_work_index_does_not_fail_independent_context() {
    let report = scan("partial");
    assert_eq!(report["work_index"]["status"], "UNKNOWN");
    assert_eq!(report["compatibility"]["format"], "NOT_PRESENT");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
    assert_eq!(report["context"]["records"][0]["state"], "MISSING");
    assert_eq!(report["context"]["records"][1]["state"], "READABLE");
    assert_eq!(
        report["context"]["active_contract_claims"][0]["value"],
        "WORK-PARTIAL"
    );
}

#[test]
fn malformed_json_does_not_hide_valid_continuity_data() {
    let report = scan("malformed");
    assert_eq!(report["work_index"]["status"], "INVALID");
    assert_eq!(report["compatibility"]["format"], "INVALID");
    assert_eq!(report["context"]["records"][1]["state"], "READABLE");
    assert_eq!(
        report["context"]["active_contract_claims"][0]["value"],
        "WORK-SURVIVES"
    );
}

#[test]
fn older_version_is_not_assumed_semantically_compatible() {
    let report = scan("older");
    assert_eq!(report["compatibility"]["protocol"]["value"], "2.6.0");
    assert_eq!(report["compatibility"]["format"], "READABLE");
    assert_eq!(report["compatibility"]["semantics"], "UNSUPPORTED");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
}

#[test]
fn future_schema_remains_readable_without_unverified_semantics() {
    let report = scan("future");
    assert_eq!(report["compatibility"]["protocol"]["value"], "3.0.0");
    assert_eq!(report["compatibility"]["format"], "READABLE");
    assert_eq!(report["compatibility"]["semantics"], "UNSUPPORTED");
    assert_eq!(report["work_index"]["status"], "UNSUPPORTED_SCHEMA");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
}

#[test]
fn conflicts_keep_all_source_claims_and_unknown_semantics() {
    let report = scan("conflict");
    assert_eq!(report["compatibility"]["protocol"]["status"], "CONFLICT");
    assert_eq!(report["compatibility"]["semantics"], "CONFLICT");
    let claims = report["context"]["conflicts"][0]["claims"]
        .as_array()
        .expect("claims array");
    assert_eq!(claims.len(), 3);
    assert_eq!(claims[0]["path"], ".project/WORK.json");
    assert_eq!(claims[1]["path"], "docs/STATUS.md");
    assert_eq!(claims[2]["path"], "docs/CONTINUITY.md");
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
}

#[test]
fn scanner_output_is_deterministic_for_same_project_and_version() {
    assert_eq!(scan("current"), scan("current"));
}

#[test]
fn scanner_never_writes_target_records() {
    let target = fixture("current").join(".project/WORK.json");
    let before = fs::read(&target).expect("read before");
    let _ = scan("current");
    let after = fs::read(&target).expect("read after");
    assert_eq!(before, after);
}

#[test]
fn referenced_contract_files_are_checked_without_interpreting_them_as_conformance() {
    let report = scan("references");
    assert_eq!(report["work_index"]["status"], "STRUCTURALLY_VALID");
    assert_eq!(report["work_index"]["reference_inspection_limited"], false);
    let refs = report["work_index"]["contract_files"]
        .as_array()
        .expect("references");
    let statuses: Vec<_> = refs.iter().map(|r| r["status"].as_str().unwrap()).collect();
    assert_eq!(
        statuses,
        [
            "PRESENT",
            "MISSING",
            "OUTSIDE_ROOT",
            "INVALID_PATH",
            "NOT_FILE",
            "NOT_DIRECTORY"
        ]
    );
    assert_eq!(
        refs[0]["source"],
        ".project/WORK.json#/contracts/0/contract_file"
    );
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
    assert_eq!(report["scan_scope"]["status"], "COMPLETE");
    assert_eq!(report["scan_complete"], true);
}

#[test]
fn scan_scope_reports_exclusions_separately_from_failures() {
    let report = scan("current");
    assert_eq!(report["scan_scope"]["status"], "COMPLETE");
    assert_eq!(report["scan_scope"]["depth_limit_hits"], 0);
    assert_eq!(report["scan_scope"]["metadata_errors"], 0);
    assert_eq!(report["scan_complete"], true);
}

#[test]
fn emitted_top_level_report_has_all_schema_required_fields() {
    let schema: Value =
        serde_json::from_str(include_str!("../schema/scan-report.schema.json")).expect("schema");
    let report = scan("current");
    for key in schema["required"].as_array().expect("required fields") {
        let key = key.as_str().expect("field");
        assert!(report.get(key).is_some(), "missing required field: {key}");
    }
}

#[test]
fn observatory_can_inspect_its_own_adp_work_records() {
    let output = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg(env!("CARGO_MANIFEST_DIR"))
        .arg("--json")
        .output()
        .expect("run repository self-scan");
    assert!(output.status.success());
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let watched = [".project/WORK.json", "docs/STATUS.md", "docs/CONTINUITY.md"];
    let before: Vec<_> = watched
        .iter()
        .map(|path| fs::read(root.join(path)).unwrap())
        .collect();
    let report: Value = serde_json::from_slice(&output.stdout).expect("JSON output");
    for (index, path) in watched.iter().enumerate() {
        assert_eq!(fs::read(root.join(path)).unwrap(), before[index]);
    }
    assert_eq!(report["work_index"]["status"], "STRUCTURALLY_VALID");
    let refs = report["work_index"]["contract_files"]
        .as_array()
        .expect("contract file references");
    assert!(!refs.is_empty());
    assert!(refs.iter().all(|r| r["status"] == "PRESENT"));
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
    assert_eq!(report["context"]["conflicts"].as_array().unwrap().len(), 0);
}

#[test]
fn standalone_html_report_is_generated_outside_project() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("observatory-report-test-{nonce}"));
    fs::create_dir_all(&root).expect("report directory");
    let output_path = root.join("dashboard.html");
    let output = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("report")
        .arg(fixture("current"))
        .arg("--output")
        .arg(&output_path)
        .output()
        .expect("run report command");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let html = fs::read_to_string(&output_path).expect("offline HTML");
    assert!(html.contains("A clearer view of your project"));
    assert!(html.contains("WORK-A"));
    assert!(html.contains("NOT_ASSESSED"));
    assert!(html.contains("connect-src 'none'"));
    assert!(html.contains("id=\"contract-search\""));
    assert!(!html.contains("<!--__"));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn no_open_dashboard_mode_writes_report_without_browser() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("observatory-offline-test-{nonce}"));
    fs::create_dir_all(&root).expect("report directory");
    let output_path = root.join("offline.html");
    let target = fixture("partial");
    assert!(!target.join(".project/WORK.json").exists());
    let output = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("dashboard")
        .arg(&target)
        .arg("--no-open")
        .arg("--output")
        .arg(&output_path)
        .output()
        .expect("offline dashboard");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output_path.is_file());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Browser launch: NOT_REQUESTED"));
    assert!(stdout.contains("Local ADP report: "));
    assert!(fs::read_to_string(&output_path)
        .unwrap()
        .contains("No structured work contracts are available"));
    assert!(!target.join(".project/WORK.json").exists());
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn in_project_html_export_is_refused_without_writing() {
    let root = fixture("current");
    let forbidden = root.join("should-not-exist.html");
    let output = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
        .arg("report")
        .arg(&root)
        .arg("--output")
        .arg(&forbidden)
        .output()
        .expect("run report");
    assert!(!output.status.success());
    assert!(!forbidden.exists());
}

#[test]
fn source_snapshot_report_contains_only_bounded_metadata() {
    let report = scan("references");
    let source = &report["source_inspection"];
    assert_eq!(source["source_text_embedded"], false);
    assert_eq!(source["document_limit"], 128);
    assert_eq!(source["per_document_byte_limit"], 131072);
    let documents = source["documents"].as_array().expect("source documents");
    let present = documents
        .iter()
        .find(|doc| doc["path"] == "docs/work/WORK-A.md")
        .expect("referenced Markdown");
    assert_eq!(present["state"], "READABLE");
    assert_eq!(present["sha256"].as_str().unwrap().len(), 64);
    assert!(present.get("content").is_none());
    assert!(present.get("headings").is_none());
    assert_eq!(report["compatibility"]["conformance"], "NOT_ASSESSED");
}

#[test]
fn large_work_ledger_is_bounded_and_preserves_target_bytes() {
    use std::time::{SystemTime, UNIX_EPOCH};
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root =
        std::env::temp_dir().join(format!("observatory-large-{}-{stamp}", std::process::id()));
    fs::create_dir_all(root.join(".project")).unwrap();
    fs::create_dir_all(root.join("docs/work")).unwrap();
    fs::write(
        root.join("docs/STATUS.md"),
        "# Status\nNo certification claimed.\n",
    )
    .unwrap();
    fs::write(
        root.join("docs/CONTINUITY.md"),
        "# Continuity\nNo automatic execution.\n",
    )
    .unwrap();

    let mut contracts = Vec::new();
    let mut before = Vec::new();
    for number in 0..300 {
        let id = format!("WORK-{number:03}");
        let path = format!("docs/work/{id}.md");
        let bytes = format!("# {id}\n\nSECRET_BODY_ONLY_{number:03}\n").into_bytes();
        fs::write(root.join(&path), &bytes).unwrap();
        before.push(bytes);
        contracts.push(serde_json::json!({
            "id": id, "title": "Bounded fixture", "status": "ready",
            "depends_on": [], "contract_file": path
        }));
    }
    let work_path = root.join(".project/WORK.json");
    let original = serde_json::to_vec(&serde_json::json!({
        "schema_version": 1, "project": "Synthetic performance fixture",
        "active_contract": "WORK-299", "contracts": contracts
    }))
    .unwrap();
    fs::write(&work_path, &original).unwrap();
    let run = || {
        let result = Command::new(env!("CARGO_BIN_EXE_adp-observatory"))
            .arg("scan")
            .arg(&root)
            .arg("--json")
            .output()
            .expect("invoke CLI");
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(result.stdout.len() < 1024 * 1024);
        assert!(!String::from_utf8_lossy(&result.stdout).contains("SECRET_BODY_ONLY"));
        serde_json::from_slice::<Value>(&result.stdout).unwrap()
    };
    let first = run();
    assert_eq!(
        first,
        run(),
        "same project should produce deterministic scan"
    );
    assert_eq!(
        first["source_inspection"]["documents"]
            .as_array()
            .unwrap()
            .len(),
        128
    );
    assert_eq!(first["source_inspection"]["omitted_documents"], 174);
    assert_eq!(first["source_inspection"]["status"], "PARTIAL");
    assert_eq!(
        first["source_inspection"]["documents"][2]["path"], "docs/work/WORK-299.md",
        "active contract must remain in bounded source collection"
    );
    assert_eq!(first["source_inspection"]["source_text_embedded"], false);
    assert_eq!(first["compatibility"]["conformance"], "NOT_ASSESSED");
    assert_eq!(fs::read(&work_path).unwrap(), original);
    for (number, expected) in before.iter().enumerate() {
        assert_eq!(
            fs::read(root.join(format!("docs/work/WORK-{number:03}.md"))).unwrap(),
            *expected
        );
    }
    assert_eq!(fs::read_dir(root.join("docs/work")).unwrap().count(), 300);
    fs::remove_dir_all(root).unwrap();
}

#[test]
fn help_and_version_require_no_project_directory() {
    let executable = env!("CARGO_BIN_EXE_adp-observatory");
    let help = Command::new(executable)
        .arg("--help")
        .output()
        .expect("help");
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("adp-observatory scan"));
    let version = Command::new(executable)
        .arg("--version")
        .output()
        .expect("version");
    assert!(version.status.success());
    assert!(String::from_utf8_lossy(&version.stdout).contains("ADP-Observatory"));
}
