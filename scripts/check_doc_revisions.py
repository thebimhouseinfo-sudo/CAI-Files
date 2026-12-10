#!/usr/bin/env python3
"""Check documentation traceability.

1. Plan and Technical Proposal refer to the current baseline Git blobs.
2. Reference fixture rows in docs/reference/README.md match their files' Git blobs.
3. Relative Markdown links resolve to existing files.
"""
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
BASELINES = {
    "Criteria": "docs/CRITERIA.md",
    "Minimum requirements": "docs/MINIMUM-REQUIREMENTS.md",
}
REFERENCES = {
    "docs/PLAN.md": "revision",
    "docs/TECHNICAL-PROPOSAL.md": "observed",
}
FIXTURE_INDEX = "docs/reference/README.md"
LINK = re.compile(r"\[[^\]]*\]\(([^)\s]+)\)")
EXTERNAL = ("http:", "https:", "mailto:", "#")
SKIP_DIRS = {".git", "target", "node_modules"}


def blob_hash(path):
    """Git blob hash with the repository's filters, matching the committed blob."""
    rel = Path(path).relative_to(ROOT).as_posix() if Path(path).is_absolute() else path
    return subprocess.check_output(
        ["git", "hash-object", f"--path={rel}", rel], cwd=ROOT, text=True,
    ).strip()


def check_baselines(errors):
    hashes = {label: blob_hash(path) for label, path in BASELINES.items()}
    for path, field in REFERENCES.items():
        content = (ROOT / path).read_text(encoding="utf-8")
        for label, expected in hashes.items():
            pattern = rf"^{re.escape(label)} {field}: ([0-9a-f]{{40,64}})(?:[ .]|$)"
            matches = re.findall(pattern, content, flags=re.MULTILINE)
            if matches != [expected]:
                errors.append(
                    f"{path}: {label} {field}: expected {expected}; "
                    f"found {matches or 'missing'}"
                )


def check_fixtures(errors):
    """Each table row with one local link and one hash must match that file."""
    index = ROOT / FIXTURE_INDEX
    rows = 0
    for line in index.read_text(encoding="utf-8").splitlines():
        if not line.lstrip().startswith("|"):
            continue
        hashes = re.findall(r"\b[0-9a-f]{40,64}\b", line)
        links = [t for t in LINK.findall(line) if not t.startswith(EXTERNAL)]
        if len(hashes) != 1 or len(links) != 1:
            continue
        rows += 1
        target = (index.parent / links[0].split("#")[0]).resolve()
        if not target.is_file():
            errors.append(f"{FIXTURE_INDEX}: fixture {links[0]} missing")
            continue
        actual = blob_hash(target)
        if hashes[0] != actual:
            errors.append(
                f"{FIXTURE_INDEX}: {links[0]}: expected {actual}; found {hashes[0]}"
            )
    if rows == 0:
        errors.append(f"{FIXTURE_INDEX}: no fixture hash rows found")


def check_links(errors):
    for doc in sorted(ROOT.rglob("*.md")):
        if SKIP_DIRS.intersection(doc.relative_to(ROOT).parts):
            continue
        rel = doc.relative_to(ROOT).as_posix()
        for target in LINK.findall(doc.read_text(encoding="utf-8")):
            if target.startswith(EXTERNAL):
                continue
            if not (doc.parent / target.split("#")[0]).exists():
                errors.append(f"{rel}: broken relative link {target}")


def main():
    try:
        errors = []
        check_baselines(errors)
        check_fixtures(errors)
        check_links(errors)
        if errors:
            print("\n".join(errors), file=sys.stderr)
            print("Review affected documents before updating revision references.",
                  file=sys.stderr)
            return 1
        print("PASS: baseline and fixture Git blobs match; relative links resolve.")
        return 0
    except (OSError, subprocess.CalledProcessError, UnicodeError) as exc:
        print(f"ERROR: documentation check could not run: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
