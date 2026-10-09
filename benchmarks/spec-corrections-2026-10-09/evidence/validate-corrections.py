"""Check correction snapshots, pins, and optionally their installed parent copies."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[3]
BASE = Path(__file__).resolve().parents[1]
CHECKOUTS = {
    "BlockstreamResearch/SimplicityHL": "SimplicityHL-validation",
    "BlockstreamResearch/simplicity-contracts": "simplicity-contracts-spec-audit",
    "BlockstreamResearch/simplicity-lending": "simplicity-lending-spec-audit",
    "Resolvr-io/deadcat": "deadcat-spec-audit",
    "0ceanSlim/anchor": "anchor-spec-audit",
    "BlockstreamResearch/shrincs-simplicity-verifier": "shrincs-validation",
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check-parent", action="store_true")
    args = parser.parse_args()
    manifest = json.loads((BASE / "evidence/input-manifest.json").read_text())
    for name, expected in manifest.items():
        data = (BASE / name).read_bytes()
        assert digest(data) == expected["sha256"] and len(data) == expected["bytes"], name
    request = (BASE / "corrected/anonymized-contract-recreation-set.md").read_text()
    ids = [f"C{i:02}" for i in range(1, 25)]
    assert re.findall(r"^## (C\d\d)$", request, re.M) == ids
    assert "## Shared conventions" in request
    assert not re.search(r"https?://|Blockstream|shrincs|sphincs|deadcat|pool_a_swap", request, re.I)
    index = (BASE / "corrected/anonymized-contract-implementations.md").read_text()
    assert re.findall(r"^\| (C\d\d) \|", index, re.M) == ids
    links = re.findall(r"https://github\.com/([^/]+/[^/]+)/(?:blob|tree)/([^/]+)/([^\)\s]+)", index)
    pins = {}
    for repo, pin, path in links:
        assert re.fullmatch(r"[0-9a-f]{40}", pin), (repo, pin)
        checkout = ROOT / ".cache/upstream" / CHECKOUTS[repo]
        head = subprocess.check_output(["git", "-C", str(checkout), "rev-parse", "HEAD"], text=True).strip()
        assert head == pin, repo
        subprocess.check_output(["git", "-C", str(checkout), "cat-file", "-t", f"{pin}:{path}"])
        pins[repo] = pin
    sources = json.loads((BASE / "evidence/source-manifest.json").read_text())
    for entry in sources:
        repo = entry["repository"].removeprefix("https://github.com/")
        assert entry["revision"] == pins[repo]
        checkout = ROOT / ".cache/upstream" / CHECKOUTS[repo]
        data = (checkout / entry["path"]).read_bytes()
        pinned = subprocess.check_output(["git", "-C", str(checkout), "show", f'{entry["revision"]}:{entry["path"]}'])
        assert data == pinned and digest(data) == entry["sha256"], entry["path"]
    native = json.loads((BASE / "evidence/native-semantics-manifest.json").read_text())
    for entry in native:
        data = (ROOT / entry["path"]).read_bytes()
        assert digest(data) == entry["sha256"] and len(data) == entry["bytes"], entry["path"]
    if args.check_parent:
        for name in ["anonymized-contract-recreation-set.md", "anonymized-contract-implementations.md"]:
            assert (ROOT.parent / name).read_bytes() == (BASE / "corrected" / name).read_bytes(), name
    print(json.dumps({"cases": len(ids), "pinned_repositories": len(pins),
                      "pinned_source_files": len(sources), "native_source_files": len(native),
                      "parent_copies_checked": args.check_parent,
                      "status": "passed"}))


if __name__ == "__main__":
    main()
