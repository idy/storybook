"""Gizlet downloads raw Git objects, even when checkout uses Git LFS."""
from pathlib import Path
import subprocess
import tomllib
import sys

spec = tomllib.loads(Path("gizlet.toml").read_text(encoding="utf-8"))
ref = "HEAD" if "--head" in sys.argv else ""
for filename in [spec["icon"], spec["cover"], *spec["screenshots"]]:
    blob = subprocess.check_output(["git", "show", ref + ":" + filename])
    if not blob.startswith((b'\x89PNG\r\n\x1a\n', b'\xff\xd8\xff')) or len(blob) > 10 * 1024 * 1024:
        raise ValueError(f"{filename} must be an ordinary image blob at the release ref")
    if blob != Path(filename).read_bytes():
        raise ValueError(f"{filename} on disk differs from Git")
print("Store icon, cover and screen captures resolve without Git LFS")
