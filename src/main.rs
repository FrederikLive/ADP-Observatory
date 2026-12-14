mod cli;
mod compatibility;
mod dashboard;
mod discovery;
mod metrics;
mod output;
mod records;
mod references;
mod source_reader;
mod work;

use serde::Serialize;
use std::{fs, process};

#[derive(Serialize)]
struct Report {
    schema_version: &'static str,
    analyzer_version: &'static str,
    target: String,
    scan_complete: bool,
    files_examined: usize,
    files_skipped: usize,
    scan_scope: discovery::ScanScope,
    source_inspection: source_reader::SourceInspection,
    context_footprint: source_reader::ContextFootprint,
    guidance_fingerprints: source_reader::GuidanceFingerprints,
    adp_markers: Vec<String>,
    work_index: work::WorkInspection,
    metrics: metrics::Metrics,
    compatibility: compatibility::Compatibility,
    context: records::ContextInspection,
    limitations: Vec<String>,
}

fn main() {
    if let Err(message) = run() {
        eprintln!("ADP-Observatory: {message}\n\n{}", cli::USAGE);
        process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let request = cli::parse()?;
    if request.mode == cli::Mode::Help {
        print!("{}", cli::USAGE);
        return Ok(());
    }
    if request.mode == cli::Mode::Version {
        println!("ADP-Observatory {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let root = match fs::canonicalize(&request.target) {
        Ok(path) if path.is_dir() => path,
        _ => return Err("Project path must exist and be a directory".into()),
    };
    let discovery = discovery::Discovery::inspect(&root);
    let work_index = work::inspect(&root);
    let compatibility = compatibility::inspect(&root, &work_index);
    let context = records::inspect(&root, &work_index);
    let active_file = work_index.active_contract.as_deref().and_then(|id| {
        work_index
            .contracts
            .iter()
            .find(|contract| contract.id == id)
            .and_then(|contract| contract.contract_file.clone())
    });
    let context_footprint = source_reader::inspect_footprint(&root, active_file.as_deref());
    let guidance_fingerprints =
        source_reader::inspect_guidance_fingerprints(&root, &context_footprint);
    let source_inspection = source_reader::inspect(
        &root,
        active_file.into_iter().chain(
            work_index
                .contracts
                .iter()
                .filter_map(|c| c.contract_file.clone()),
        ),
    );
    let metrics = metrics::analyze(
        &serde_json::to_value(&work_index)
            .map_err(|e| format!("Could not derive project metrics: {e}"))?,
    );
    let report = Report {
        schema_version: "0.6.0",
        analyzer_version: env!("CARGO_PKG_VERSION"),
        target: root.display().to_string(),
        scan_complete: discovery.scope.status != "PARTIAL",
        files_examined: discovery.files_examined,
        files_skipped: discovery.files_skipped,
        scan_scope: discovery.scope,
        source_inspection,
        context_footprint,
        guidance_fingerprints,
        adp_markers: discovery.markers,
        work_index,
        metrics,
        compatibility,
        context,
        limitations: vec![
            "Structural and contextual inspection only; this is not a full ADP conformance assessment.".into(),
            "scan_complete means traversal completed within policy; intentionally excluded files and independent parse errors are reported separately.".into(),
            "No project scripts or commands are executed.".into(),
            "Historical snapshots and complete verification metrics are not implemented.".into(),
            "Static context sizes are metadata observations, not actual prompt usage, token estimates or Helper installation verification.".into(),
            "Guidance fingerprints are bounded local byte hashes only; no approved baseline or provenance comparison is assessed.".into(),
        ],
    };
    let auto_open = matches!(&request.mode, cli::Mode::Dashboard { open: true });
    match request.mode {
        cli::Mode::Json => {
            let json = serde_json::to_string_pretty(&report)
                .map_err(|error| format!("Could not serialize scan report: {error}"))?;
            println!("{json}");
        }
        cli::Mode::Text => print_text(&report),
        cli::Mode::Dashboard { .. } | cli::Mode::HtmlOnly => {
            let data = serde_json::to_value(&report)
                .map_err(|error| format!("Could not serialize dashboard inputs: {error}"))?;
            let html = dashboard::render(&data);
            let destination = output::save(&root, request.output.as_deref(), &html)?;
            println!(
                "Local ADP report: {}",
                output::report_location(&destination)
            );
            println!("Analysis is read-only. ADP conformance has not been assessed.");
            println!("Work index status: {}", report.work_index.status);
            println!("Delivery metric state: {}", report.metrics.delivery.state);
            println!(
                "Work index errors: {}",
                report
                    .work_index
                    .findings
                    .iter()
                    .filter(|f| f.severity == "error")
                    .count()
            );
            if auto_open {
                match output::open_browser(&destination) {
                    Ok(()) => println!("Browser launch: REQUESTED (visibility not confirmed)"),
                    Err(error) => {
                        println!("Browser launch: FAILED");
                        eprintln!("Browser could not be opened automatically: {error}");
                        eprintln!(
                            "Open the report file above manually. The report was saved successfully."
                        );
                    }
                }
            } else {
                println!("Browser launch: NOT_REQUESTED");
            }
        }
        cli::Mode::Help | cli::Mode::Version => unreachable!("Handled before analyzing project"),
    }
    Ok(())
}

fn print_text(report: &Report) {
    println!("ADP-Observatory {}", report.analyzer_version);
    println!("Target: {}", report.target);
    println!("Scan complete: {}", report.scan_complete);
    println!("Scan scope: {}", report.scan_scope.status);
    println!(
        "Files examined: {}; skipped: {}",
        report.files_examined, report.files_skipped
    );
    println!("ADP markers:");
    for marker in &report.adp_markers {
        println!("  - {marker}");
    }
    println!("Work index: {}", report.work_index.status);
    println!(
        "Markdown: {} documents; {} bytes ({})",
        report.source_inspection.documents.len(),
        report.source_inspection.bytes_read,
        report.source_inspection.status
    );
    println!("Guidance fingerprints (local bytes; source comparison NOT_ASSESSED):");
    for row in &report.guidance_fingerprints.documents {
        println!(
            "  - {:?}: {} ({})",
            row.path,
            row.sha256.as_deref().unwrap_or("digest unknown"),
            row.state
        );
    }
    println!("Static context footprint (file metadata; actual prompt usage NOT_ASSESSED):");
    for row in &report.context_footprint.documents {
        let size = row
            .observed_size_bytes
            .map(|n| format!("{n} bytes"))
            .unwrap_or_else(|| "size unknown".into());
        println!("  - {:?}: {} ({})", row.path, size, row.state);
    }
    println!(
        "Helper candidate directory: {} (registration and compatibility NOT_ASSESSED)",
        report.context_footprint.helper_directory_state
    );
    println!(
        "{}: {} ({}/{}, source: {})",
        if report.metrics.delivery.state == "PARTIAL" {
            "Recorded verified share (PROVISIONAL; WORK.json INVALID)"
        } else {
            "Declared completion"
        },
        report
            .metrics
            .delivery
            .percent
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| report.metrics.delivery.state.clone()),
        report.metrics.delivery.completed,
        report.metrics.delivery.applicable,
        report.metrics.delivery.source
    );
    println!(
        "Contract reference presence: {} ({}/{})",
        report
            .metrics
            .references
            .percent
            .map(|p| format!("{p}%"))
            .unwrap_or_else(|| report.metrics.references.state.clone()),
        report.metrics.references.present,
        report.metrics.references.expected
    );
    println!("Semantic scope: {}", report.compatibility.semantic_scope);
    for reference in &report.work_index.contract_files {
        println!(
            "Contract file [{}]: {} -> {}",
            reference.contract_id, reference.path, reference.status
        );
    }
    println!(
        "Compatibility: format={}, semantics={}, conformance={}",
        report.compatibility.format,
        report.compatibility.semantics,
        report.compatibility.conformance
    );
    println!(
        "Protocol version: {}",
        report
            .compatibility
            .protocol
            .value
            .as_deref()
            .unwrap_or(report.compatibility.protocol.status)
    );
    for conflict in &report.context.conflicts {
        println!("Conflict in {}:", conflict.field);
        for claim in &conflict.claims {
            println!("  {}: {}", claim.path, claim.value);
        }
    }
    for finding in &report.work_index.findings {
        println!(
            "  [{}] {}: {}",
            finding.severity, finding.code, finding.message
        );
    }
    println!("No full ADP conformance verdict is produced.");
    for item in &report.limitations {
        println!("- {item}");
    }
}
