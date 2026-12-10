#!/usr/bin/env python3
"""Check that the plan and proposal refer to the current baseline Git blobs."""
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


def main():
    try:
        hashes = {
            label: subprocess.check_output(
                ["git", "hash-object", f"--path={path}", path],
                cwd=ROOT, text=True,
            ).strip()
            for label, path in BASELINES.items()
        }
        errors = []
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
        if errors:
            print("\n".join(errors), file=sys.stderr)
            print("Review affected documents before updating revision references.",
                  file=sys.stderr)
            return 1
        print("PASS: Plan and Technical Proposal match both baseline Git blobs.")
        return 0
    except (OSError, subprocess.CalledProcessError, UnicodeError) as exc:
        print(f"ERROR: baseline check could not run: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
