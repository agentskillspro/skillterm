"""skillterm: make your coding agent fluent in any CLI.

The ``skillterm`` command is a native binary installed into your environment's
scripts directory by this wheel. This module only helps you find and run it
from Python (``python -m skillterm`` or :func:`run`).
"""

from __future__ import annotations

import os
import subprocess
import sys
import sysconfig
from pathlib import Path
from typing import List, Optional

__version__ = "0.1.0"
__all__ = ["find_binary", "run", "main", "__version__"]

_EXE = "skillterm" + (".exe" if sys.platform == "win32" else "")


def find_binary() -> Path:
    """Return the path of the ``skillterm`` binary installed with this package."""
    dirs = [Path(sys.executable).parent]
    user_scheme = "nt_user" if os.name == "nt" else "posix_user"
    for scheme in (None, user_scheme):
        try:
            scripts = sysconfig.get_path("scripts", scheme) if scheme else sysconfig.get_path("scripts")
        except KeyError:
            continue
        if scripts:
            dirs.append(Path(scripts))
    # `pip install --target DIR` puts scripts in DIR/bin next to the package.
    dirs.append(Path(__file__).resolve().parent.parent / "bin")

    for d in dirs:
        path = d / _EXE
        if path.is_file():
            return path
    raise FileNotFoundError(
        "skillterm binary not found (looked in: "
        + ", ".join(str(d) for d in dirs)
        + "). Reinstall with `pip install --force-reinstall skillterm` "
        "or install from source with `cargo install skillterm`."
    )


def run(*args: str, check: bool = False) -> subprocess.CompletedProcess:
    """Run ``skillterm`` with ``args`` and return the completed process."""
    return subprocess.run([str(find_binary()), *args], check=check)


def main(argv: Optional[List[str]] = None) -> int:
    """Run ``skillterm`` with ``argv`` (default: ``sys.argv[1:]``); return its exit code."""
    args = sys.argv[1:] if argv is None else argv
    try:
        binary = find_binary()
    except FileNotFoundError as e:
        print(str(e), file=sys.stderr)
        return 1
    if os.name != "nt":
        os.execv(str(binary), [str(binary), *args])
    try:
        return subprocess.run([str(binary), *args]).returncode
    except KeyboardInterrupt:
        return 130
