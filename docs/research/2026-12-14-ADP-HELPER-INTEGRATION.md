# ADP Helpers — Observatory integration research

**Date:** 2026-12-14  
**Status:** Research / proposed future enhancement, not implemented or normative.  
**Baseline:** Observatory development 0.5.1, [main e3702c4](https://github.com/FrederikLive/ADP-Observatory/tree/e3702c4430f410e237365fa41234cac47ea9d9a0); ADP 2.8.0 [226e801](https://github.com/FrederikLive/ADP/tree/226e8010b892efcaa1d3be8922210fb1af0952c7).  
**Companion:** [ADP Helper architecture research, review branch](https://github.com/FrederikLive/ADP/blob/research/adp-helpers-2026-12-14/RESEARCH/2026-12-14-ADP-HELPER-ARCHITECTURE.md).

## 1. Purpose and protected boundaries

Assess whether existing Observatory work can benefit the proposed ADP Helper ecosystem. The owner prefers portable Markdown Helpers to runtime plugins, explicitly selected during bootstrap, installed into the target project's .helpers/ and discovered through AGENTS.md. ADP remains fully operational without Helpers or Observatory.

Observatory remains a standalone, optional, local-first, read-only consumer of existing project records. Its [compatibility-first decision](../ADP-INTEGRATION.md) is controlling for this research: **the analyzer must adapt to the protocol, never require the protocol to serve the analyzer.** No new normative ADP fields or agent bookkeeping solely for dashboard features. Missing optional records stay missing; distinguish structural findings, actual evidence, unknowns and full behavioral conformance (not assessed).

Proposed architecture:
```text
ADP Core -> applicable engineering rules
ADP Helpers -> optional guidance
Target repository -> .helpers/, AGENTS.md, contracts, evidence, continuity
Coding agents / harnesses -> authorized execution and project writes
Observatory -> read-only scan, derived diagnostics, offline dashboard
Human -> intent and authorization
```
Neither project should depend on the other for ordinary operation. Observatory is not a Helper installer, orchestrator, model router or alternative canonical authority.

## 2. Current implementation evidence

The repository has a Rust scanner, bounded filesystem discovery, version-aware compatibility, optional WORK.json processing, offline HTML dashboard V2, JSON output, accessible Contract Explorer with source-backed metadata, and optional Agent Skill/launcher. Latest main commit 2026-10-30, [e3702c4](https://github.com/FrederikLive/ADP-Observatory/commit/e3702c4430f410e237365fa41234cac47ea9d9a0), improved provisional recorded-status charts and invalid-ledger diagnostics. Development version is 0.5.1, not a published protected release. Existing source-reader output is metadata-only; it does not embed arbitrary Markdown content. Full historical snapshots, evidence graph and behavioral conformance are not implemented. Trusted official distribution and unattended first-time installation remain documented as unfinished.

Read-only design: no project script execution, Git writes, automatic dependency installation or uploads; reports/caches stored outside analyzed repository. One scan is not proof of verification or live agent activity.

### Existing agent integration as a reference design

[skills/adp-observatory/SKILL.md](../../skills/adp-observatory/SKILL.md) already contains lightweight metadata, explicit activation, workflow, conditional references, truthful capability reporting and safety boundaries. Its Python launcher searches for a previously approved local executable, refuses project-local executables, performs no download and handles desktop/headless results. Installation guidance is consulted only when needed. This is an early example of progressive disclosure, specialized instructions, separation of guidance and executable capabilities, and narrow authorization.

Prior Windows pilot: an agent unnecessarily generated, committed and pushed WORK.json while asked to visualize a project; the report did not visibly open. Existing fixes distinguish browser launch REQUESTED from actual desktop visibility, and prohibit project writes, dependency updates, test execution and repeated blind launch attempts. Preserve this lesson in every Integration Helper. See [STATUS](../STATUS.md) and [launcher design](../LAUNCHER.md).

## 3. Observatory as an Integration Helper

Proposed categories: Knowledge (technical expertise), Workflow (ICP, DWL, external analysis), Integration (Observatory, external Skills/tools). These are labels under one Markdown standard, not separate protocols.

ADP's existing full/compact/template on-demand Observatory pointers could be consolidated into upstream helpers/observatory.md, subject to backward compatibility. Keep the current Skill, installation references, executable discovery, launcher and actual software owned in Observatory. The Helper is only a small router, not a duplicate Skill or an installation of the companion application.

Illustrative Helper:
```yaml
---
id: observatory
name: ADP Observatory
version: 1.0.0
category: integration
description: Read-only project visualization and analysis
requires_adp: ">=2.9.0 <3.0.0"
activation: on-demand
source: https://github.com/FrederikLive/ADP
companion: https://github.com/FrederikLive/ADP-Observatory
---
```
Version range illustrative. Body: purpose, explicit "Show Observatory"/visualization triggers, locate approved installation, consult official Skill, generate one read-only report, open only when environment supports it, report actual result and limitations. No unverified execution, new software install, target writes, or implied spending. Installing guidance does not install Observatory. Keep legacy discovery for old ADP users; globally installed tools remain reusable. No mandatory first-time setup during ADP bootstrap.

## 4. Proposed Helper inventory and dashboard

After the Helper format stabilizes, add a read-only Helpers view to Dashboard V2. Users should be able to inspect installed guidance without manually asking an LLM to read everything.

MVP display:
- Installed Helpers, ID/name/version/category/short description, activation hint, local relative path and source (if recorded).
- Registration in AGENTS.md; distinguish file discovery from intended activation.
- Missing referenced file, unregistered discovered file (not necessarily an error), duplicate ID, malformed/unknown metadata, unsupported version range, incompatible declared Core version, unsafe path, incomplete scan.
- Source digest, bytes/lines, optional baseline mismatch if a trusted comparison record exists.
- Per-finding provenance and limitation. Missing .helpers/ in a Core-only project is normal.

Separate states:
| Dimension | Example result |
|---|---|
| Presence | PRESENT / NOT_PRESENT / UNKNOWN |
| Routing | REGISTERED / UNREGISTERED / MISSING_REFERENCE / UNKNOWN |
| Metadata format | READABLE / INVALID / UNSUPPORTED |
| Compatibility | COMPATIBLE / INCOMPATIBLE / UNKNOWN / NOT_ASSESSED |
| Integrity | MATCHES_BASELINE / MODIFIED / UNKNOWN |
| Runtime availability | NOT_ASSESSED by static scan |
| Actual use / compliance | NOT_ASSESSED without behavioral evidence |

State names above are illustrative, not existing schema. Never infer that Helper was loaded, followed, or actively running merely from an installed file, reference or version. A version header is not provenance. Local modification may be intentional customization; not automatically an error. Hashes prove equality only against a separately trusted baseline. No simplistic project-health or Helper score.

### UI concept

New Helpers tab with Installed / Diagnostics / Catalogue views, search/filter, counts with clear scope, expandable source-backed details and static copyable agent requests. A catalogue is optional; show a trusted local/pinned snapshot with provenance and age, not a moving network dependency. Do not call candidates published if they are proposals.

Illustrative rows (fictional data, not a measured Schematic.dk project):
- Idea Capture, workflow 1.0.0, .helpers/idea-capture.md, registered/consistent.
- Director–Worker Loop, workflow 1.0.0, .helpers/director-worker-loop.md, registered/consistent.
- Web Development, knowledge 1.2.0, local change relative to known baseline, review recommended.
- Observatory, integration 1.0.0, registered/consistent.

A "Copy review request" action can request an agent to inspect a changed Helper without writing. No executable commands in report, no external scripts, no new server required. Existing static offline ADP Actions prompt pattern is suitable.

## 5. Technical reuse — actual repository inspection

| Module | Existing behavior | Proposed extension |
|---|---|---|
| [discovery.rs](../../src/discovery.rs) | bounded discovery; root markers; exclusions; symlink handling | scoped discovery of project-local .helpers/ |
| [source_reader.rs](../../src/source_reader.rs) | capability-relative no-follow bounded Markdown reader; metadata-only SHA-256, bytes, lines, headings | reuse safe reading for Helper metadata; do not expose raw body by default |
| [compatibility.rs](../../src/compatibility.rs) | ADP version claims from full/compact/root/submodule, conflict states; WORK schema-v1 semantics for 2.7.1/2.8.0 | separate Helper metadata format and declared Core compatibility adapter |
| [references.rs](../../src/references.rs) | safe reference validation | validate local router references within selected root |
| [main.rs](../../src/main.rs) | structured report aggregation | add optional helper inspection result after schema design |
| [dashboard.rs](../../src/dashboard.rs), [web](../../web) | offline report presentation | render scoped inventory, diagnostics, provenance and limitations |
| [scan-report schema](../../schema/scan-report.schema.json) | versioned report schema 0.5.1 | additive/versioned Helper inspection report, tested backward compatibility |

Current discovery does not recognize .helpers/ as a dedicated ADP record type. Source-reader inspection currently enumerates STATUS/CONTINUITY and explicit contract references; Helpers are not yet inspected. A candidate src/helpers.rs could orchestrate discovery, safe reads, limited front matter parsing, registration reconciliation, compatibility and diagnostics. Refactor/reuse shared safe reader rather than adding unrestricted reads or consuming arbitrary repository instructions. Preserve active-contract and context priority under scan limits; an optional inventory must not starve existing analysis.

Existing limits: discovery depth 8, entries 20,000, max file 2 MiB; source reader max 128 docs, 128 KiB per doc, 8 MiB total, max path 4096 bytes, 64 path components, 20,000 lines, 4096-byte line, 256 headings. These are current code facts, not final Helper-specific limits. Maintain bounded memory/time, reject traversal/symlinks/junctions/special files, safely parse data-only front matter, isolate invalid items, escape HTML/JS payloads, and report omitted/partial scope. Do not follow Helper URLs or execute instructions automatically. Unknown fields/version ranges remain unknown.

## 6. Agent Context Analysis

A major benefit is objectively investigating whether modularization reduces unnecessary context. Categorize:
- Startup instructions (AGENTS.md / nearest router).
- Full vs compact Core.
- Installed Helper guidance (distinct from active guidance).
- Current operational context (STATUS/CONTINUITY/active Contract).
- Canonical product, architecture, quality and domain docs.

Static scanner can measure bytes, lines, words, optionally estimate tokens with explicit method and uncertainty. Exact token counts require the appropriate tokenizer; actual prompt inclusion, caching, compression and token consumption require real harness telemetry or controlled tests. Do not assume that every document is loaded or that all agents tokenize alike. No required agent activation logs or new records for charts.

Illustrative context calculation: Core 8,000 estimated tokens + router 750 + continuity/active Contract 1,800 + relevant Web Helper 1,500 = 12,050. Including Idea Capture 900 and DWL 2,200 yields 15,150. These are fictional sizing examples, not measured savings. Compare scenarios and clarify full/compact distinction. Potential reports: large always-read instructions, Helper size, derived startup footprint scenarios, duplicate material candidates. Semantic redundancy requires human/agent review; do not claim a deterministic duplicate detector proves identical obligations.

## 7. Optional visual selection, not mutation

Potential future UI: browse available Helpers, choose a subset, generate a copyable natural-language request to the coding agent. Agent independently checks approved source, authorization, compatibility and existing files; updates .helpers/ and AGENTS.md; Observatory rescans read-only. Example: "Install Idea Capture and Director–Worker Loop from the official ADP repository, verify compatibility, preserve existing instructions and register both in AGENTS.md. Do not install unrelated software or modify existing project records."

Do not add direct installation, auto-update, automatic AGENTS edits, background network polling, live HTTP server, dashboard-driven code generation, or mandatory Helper manifests solely for Observatory. If write-capable management is ever desired, treat as separately authorized product/security design, not an extension of the normal scanner. Catalogue and installation must remain available to agents without Observatory.

## 8. Future specialized record adapters

After inventory, consider optional version-aware adapters to interpret records Helpers already generate for genuine engineering purposes:
| Helper | Potential view |
|---|---|
| ICP | candidate idea backlog, research, disposition and accepted scope |
| DWL | Directives, linked Handoffs/assignments, exact reviewed revisions, independent verdicts |
| External Analysis | findings, dispositions, evidence and unresolved work |
| Security Engineering | recorded findings/risks/verification gaps |
| Performance | benchmark results and regression evidence |
| Release Management | recorded release gates and readiness |
| Agent Assignment | recorded assignment history, not live model/provider state |

DWL illustration: D012 authentication/security directive; C041 implementation by Qwen, C042 review pending by Gemma, C043 tests ready by Codex. These are fictional example rows. Preserve separation between worker completion, integration tests and Director acceptance; old review SHA does not certify new code. No inferred live status, historical charts without snapshots, mandatory events, registry or extra logs. Each adapter needs explicit supported record versions, applicability, provenance, partial/unknown semantics and independent fixtures. Absent adapter does not make project nonconformant.

## 9. Proposed roadmap and acceptance

1. ADP completes Core audit and agrees on Helper Standard/catalogue. Observatory provides compatibility feedback only.
2. ADP publishes reference Helpers (ICP, DWL, Observatory) and routing/bootstrap rules with versioned source.
3. Observatory implements minimal read-only Helper discovery and diagnostics for the stable standard.
4. Extend versioned JSON schema and offline dashboard; add static prompts.
5. Investigate context analysis; separate static measurements from actual runtime data.
6. Add optional specialized record adapters when real consuming projects demonstrate useful evidence.
7. Explore runtime coordination only in appropriate separate harness/runtime projects.

Candidate fixture/test matrix:
- Core-only with no .helpers/; older/current/future/unknown ADP; copied/compact/submodule layout.
- Empty, valid, partial, missing reference, unregistered, duplicate ID, malformed metadata, unknown fields, unsupported range, incompatible Core, intentional local customization, no baseline, known mismatch.
- Escaping paths, symlink/junction, special file, oversized/invalid UTF-8, bounded counts, adversarial Markdown/HTML, hostile metadata.
- No target changes/Git effects, no script execution/network calls, no raw source text leaks; reports outside target. Existing contract reading remains intact.
- Unknown versus zero, installation versus registration versus compatibility versus provenance versus compliance; unsupported cases never become false conformance failures.
- Stable JSON schema and snapshot tests, offline accessible dashboard/filter, exact provenance, cross-platform builds, representative real projects.
- Validate observed CI and real user desktop behavior separately. No feature marked verified from mere documentation.

## 10. Existing maintenance findings and release caveats

- VERSION and code declare 0.5.1; STATUS.md still reports older 0.4.0/2.7.1 baselines in places. Reconcile with actual HEAD and evidence.
- ROADMAP/STATUS describe Contract Explorer as deferred, but merge 677ada7 adds accessible source-backed metadata explorer; assess the implemented slice rather than claim full evidence navigation completed.
- WORK schema-v1 semantic compatibility explicitly supports 2.7.1 and 2.8.0 only; future Helper-aware ADP version needs reviewed adapter and fixtures.
- Official protected release and unattended installation remain unfinished in docs; keep executable trust/approval boundary and separate actual desktop retest.
- Historical snapshots/metrics and full conformance not implemented; no history/usage claims without evidence.
- No code, report schema or current roadmap status is changed by this research. Keep these as candidate follow-up findings, not authorized implementation.

## 11. Guiding principles

Independent operation; discoverable lightweight metadata; zero dashboard-driven mandatory overhead; read-only Observatory; evidence over assumptions. ADP makes agents effective, Helpers make them specialized, Observatory makes their documented work understandable. Adopt only features that demonstrably benefit users or agents without forcing ADP to serve the dashboard.

## Sources and limitations

- [README](../../README.md), [ADP integration decision](../ADP-INTEGRATION.md), [architecture](../ARCHITECTURE.md), [roadmap](../ROADMAP.md), [status](../STATUS.md), [changelog](../../CHANGELOG.md), [VERSION](../../VERSION).
- [Agent Skill](../../skills/adp-observatory/SKILL.md) and [launcher](../../skills/adp-observatory/scripts/launch.py).
- [HEAD 0.5.1](https://github.com/FrederikLive/ADP-Observatory/commit/e3702c4430f410e237365fa41234cac47ea9d9a0), [Contract Explorer merge](https://github.com/FrederikLive/ADP-Observatory/commit/677ada7443aeaa5a1135f5d3f434e01bc789c337), [source reader merge](https://github.com/FrederikLive/ADP-Observatory/commit/a0437f9075dad994c7931286753e098f1713aae9).
- [ADP interoperability evidence gate](https://github.com/FrederikLive/ADP/issues/8), [DWL proposal](https://github.com/FrederikLive/ADP/blob/proposal/director-worker-loop-plugin/plugins/director-worker-loop.md), [ICP](https://github.com/FrederikLive/ADP/issues/10).
- Actual GitHub source and documentation reviewed 2026-12-14; no local binary execution, source changes, live dashboard measurements or independent benchmark. Dashboard data and metadata formats are illustrative.
