
import subprocess
from pathlib import Path

APP_DIR = Path("src/bin")

apps = sorted(
    path.stem
    for path in APP_DIR.glob("*.rs")
)

for app in apps:
    print(f"[build.py] Building application: {app}")

    subprocess.run(
        ["cargo", "build", "--bin", app, "--release"],
        check=True,
    )
