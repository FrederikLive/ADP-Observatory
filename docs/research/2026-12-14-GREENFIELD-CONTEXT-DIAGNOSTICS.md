# Greenfield pilot — Observatory context diagnostics (G12)

Reference: ADP PR #13 and second greenfield case study, tested Core be2f81e649b838a869f2f45530500a84d8abecf0. Agent reported 133,233 bytes Core, 95.3% lines consulted, 1,622-byte selected ICP, 0 unselected retrieved, exact bytes after formatting, no runtime token data. Do not equate reported retrieval with model context or static size with waste.

## Implementation and next slices
1. Existing footprint + local candidate inventory: measure file lengths safely even when too large to parse.
2. Local SHA-256 fingerprints of known Core and Helper candidates: bounded read budget separate from metadata, no export of source text, no approved-source comparison claim. Implemented candidate; exact CI pending.
3. Trusted source comparison: accept an explicitly approved local reference or vetted exact upstream snapshot as separate user-authorized operation; compare matching path/source revision and bytes; missing/ambiguous baseline UNKNOWN; byte mismatch is difference, not malicious tampering. No routine network or credential transfer; never automatically restore. Test line-ending/formatter drift and intended customization, inaccessible baseline, competing pins.
4. Adoption evidence: parse bounded recognized AGENTS router fields and existing version evidence; independently label local copy, recorded submodule pin, mount/reference claims and unknown/conflict. Never infer remote accessibility, authenticity, actual adopted version or offline capability from a link. No new required metadata.
5. Documentation growth: compare explicitly saved compatible snapshots, actual dates/path/size/hash, record added/removed/changed; no synthetic history. Flag potential duplication only with exact source evidence and bounded opt-in analysis; no diary/violation verdict from size. No source body export by default.
6. Runtime context: optional harness telemetry/agent-reported read paths or tokenizer with exact identity; separate reported/retrieved/injected/actual tokens. No inference from available file sizes. Full/compact matched pilot and cold successor needed.
7. Helper lifecycle: metadata v1 parsing and AGENTS registration audit independent from file presence; local provenance, pinned baseline, compatibility, updates and actual activation remain separate. No write-capable manager, background polling, new ADP records or automatic installation.

Review unknown/conflict/unsafe/partial states, cross-platform containment, read budgets, escaping, output outside target, older report rendering and user/browser tests. Maintain existing release gates. This is a staged plan, not completed diagnostics or agent conformance.
