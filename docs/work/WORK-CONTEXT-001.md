# WORK-CONTEXT-001 — static context footprint

## Outcome and scope
First bounded, metadata-only diagnostic slice following the owner-approved ADP 2.9 bootstrap pilot. Reference: ADP implementation PR https://github.com/FrederikLive/ADP/pull/13 and research https://github.com/FrederikLive/ADP-Observatory/pull/13. Baseline e3702c4430f410e237365fa41234cac47ea9d9a0. Development candidate 0.6.0.

## Acceptance
- Observe fixed local context paths, active contract and at most 64 candidate Helper filenames, safe capability-relative no-follow metadata, no file body reads for this diagnostic.
- Oversized files report observed length without expanding the source reader limits. Missing/unsafe/unreadable states have null size; incomplete candidate enumeration explicit.
- JSON, text and escaped offline HTML agree; no totals combining alternative Core versions; optional new field permits older reports to render. Actual prompt usage, conformance, registration, Helper compatibility and provenance NOT_ASSESSED.
- No project modifications, scripts, network, telemetry or required new metadata. Existing source-reader priority unchanged.
- Verify format, Clippy, tests, build and cross-platform fixture CI before acceptance.

## Atomic plan
1. Add metadata-only observation and bounded Helper candidate discovery using existing capability-safe Reader.
2. Add versioned report field, schema, CLI and offline presentation.
3. Add oversized, missing, invalid-path, symlink, entry-limit and output fixtures; reconcile documentation and version.
4. Review exact diff and CI; preserve existing M1/distribution gates.

## Current state
Implemented on feat/static-context-footprint; exact previous implementation head `ddb2a35565b0945208e963426f162f2b44c098fe` passed [PR CI 49403820353](https://github.com/FrederikLive/ADP-Observatory/actions/runs/49403820353): Linux format/lint/tests/build/launcher/upstream smoke and Windows/macOS tests. Push run 49403808713 had a cancelled macOS job (other jobs passed); PR run supplies the completed platform evidence. Actual desktop and independent real-project checks remain pending. No real-project scan or independent runtime/token benchmark performed. No official release authorization.

## Follow-up
Version-aware Helper metadata/AGENTS route reconciliation, explicit provenance comparison, semantic snapshot drift indicators, real-project calibration and runtime context telemetry remain separate work. Do not equate file presence with installation, size with diary or stale gate with failure. No automatic cleanup.

## Helper Actions follow-up
ADP's expanded natural-language catalogue is the source of request semantics: https://github.com/FrederikLive/ADP/pull/13. Add a dedicated Helpers panel derived from the existing footprint candidate rows, with directory state and omissions; unknown registration, metadata, compatibility and update availability stay NOT_ASSESSED. The 15 lifecycle examples plus context footprint request are static selectable text and optional clipboard copy only. No dashboard execution, project writes, catalogue fetch or external resources. Clipboard failure falls back to manual selection. CI covers rendered prompts and states; real browser clipboard/keyboard and actual agent lifecycle pilots remain pending. A full metadata and AGENTS registration audit adapter is still separately scoped.

## Greenfield provenance follow-up (G12)
Use [the second pilot and Core plan](https://github.com/FrederikLive/ADP/pull/13). Local fingerprints add evidence for future trusted byte comparison; preserve independent scan states and no target mutation. Validate exact hash, line-ending change, oversized file, symlink refusal, HTML/JSON/text output; no approved baseline supplied or authenticated. Prior dashboard CI caught a literal local-file URI marker in a static JS comment, fixed without changing security regression assertion. Full provenance, adoption and snapshot drift analysis remain follow-up; see [research plan](../research/2026-12-14-GREENFIELD-CONTEXT-DIAGNOSTICS.md).

## 2026-12-15 calibration
CI now also checks out the frozen ADP 2.9 candidate at 1a65ea570e0470907a1475a90c8eea775d3d94d0 and constructs two isolated consumer layouts with exact full or compact bytes and one ICP 1.0.1 Helper. Assert version evidence, absent optional ledger, independent candidate states, exact hashes against Python, parser size flag, escaped offline HTML and unchanged fixture contents; upstream catalogue alone is not installation. This is scanner calibration, not agent bootstrap or new WORK semantic support. New CI pending. No changes to target-project requirements.
