"""Read-only scanner calibration on exact ADP 2.9 bytes, not an agent bootstrap."""
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def snapshot(root):
    return {
        p.relative_to(root).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in root.rglob("*")
        if p.is_file()
    }


def scan(binary, target):
    return json.loads(subprocess.check_output([str(binary), "scan", str(target), "--json"], text=True))


def main():
    source, binary = (Path(arg).resolve(strict=True) for arg in sys.argv[1:])
    original = snapshot(source)
    with tempfile.TemporaryDirectory(prefix="adp29-fixtures-") as directory:
        root = Path(directory)
        for entry in ("ADP.md", "ADP.min.md"):
            target = root / entry.replace(".md", "")
            target.mkdir()
            shutil.copyfile(source / entry, target / entry)
            helper = ".helpers/idea-capture.md"
            (target / ".helpers").mkdir()
            shutil.copyfile(source / "helpers/idea-capture.md", target / helper)
            (target / "AGENTS.md").write_text(
                "# Synthetic consumer fixture\n\n"
                "## Adopted ADP\n\n"
                f"Local copy: {entry}; frozen source 1a65ea570e0470907a1475a90c8eea775d3d94d0\n\n"
                "## Installed ADP Helpers (only if selected)\n\n"
                f"- idea-capture | {helper} | 1.0.1 | On explicit capture request | 1a65ea570e0470907a1475a90c8eea775d3d94d0\n",
                encoding="utf-8",
            )
            before = snapshot(target)
            report = scan(binary, target)
            comp = report["compatibility"]
            assert comp["protocol"]["status"] == "KNOWN", comp
            assert comp["protocol"]["value"] == "2.9.0", comp
            assert comp["format"] == "NOT_PRESENT", comp
            assert comp["semantics"] == comp["conformance"] == "NOT_ASSESSED", comp
            footprint = report["context_footprint"]
            candidates = [d for d in footprint["documents"] if d["role"] == "HELPER_CANDIDATE"]
            assert [d["path"] for d in candidates] == [helper], candidates
            assert footprint["helper_directory_state"] == "COMPLETE", footprint
            assert footprint["actual_prompt_usage"] == "NOT_ASSESSED"
            rows = {d["path"]: d for d in footprint["documents"]}
            assert rows[entry]["observed_size_bytes"] == (target / entry).stat().st_size
            assert rows[entry]["exceeds_source_read_limit"] == ((target / entry).stat().st_size > 128 * 1024)
            alternative = "ADP.min.md" if entry == "ADP.md" else "ADP.md"
            assert rows[alternative]["state"] == "MISSING", rows[alternative]
            fingerprints = report["guidance_fingerprints"]
            assert fingerprints["source_comparison"] == "NOT_ASSESSED"
            hashes = {d["path"]: d for d in fingerprints["documents"]}
            for name in (entry, helper):
                assert hashes[name]["state"] == "HASHED", hashes[name]
                assert hashes[name]["sha256"] == before[name], hashes[name]
                assert hashes[name]["bytes"] == (target / name).stat().st_size
            assert hashes[alternative]["state"] == "MISSING"
            output = root / (entry + ".html")
            subprocess.run([str(binary), "report", str(target), "--output", str(output)], check=True)
            html = output.read_text(encoding="utf-8")
            assert "Local guidance fingerprints" in html
            assert "NOT_ASSESSED" in html
            assert before[entry] in html and before[helper] in html
            assert snapshot(target) == before, "scanner mutated fixture files"
        # The source repository catalogue is not a consumer installation.
        distribution = scan(binary, source)
        assert not any(d["role"] == "HELPER_CANDIDATE" for d in distribution["context_footprint"]["documents"])
    assert snapshot(source) == original, "upstream fixture bytes changed"
    print("VERIFIED: frozen ADP 2.9 distribution and two synthetic consumer layouts; no agent execution or conformance claim")


if __name__ == "__main__":
    main()
