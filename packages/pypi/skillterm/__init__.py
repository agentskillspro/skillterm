"""
Skillterm - AI-powered CLI skill generator using Claude Code agents.

This module provides a Python wrapper for the skillterm binary.
"""

import os
import sys
import subprocess
import platform
from pathlib import Path
from typing import Optional, List, NoReturn

__version__ = "0.1.0"
__all__ = ["main", "run", "get_binary_path", "__version__"]


def get_binary_path() -> Path:
    """
    Get the path to the skillterm binary.

    The binary location depends on how the package was installed:
    - pip install: binary is in the same directory as this module
    - maturin develop: binary is in the target directory
    - system install: binary is in PATH

    Returns:
        Path to the skillterm binary

    Raises:
        FileNotFoundError: If the binary cannot be found
    """
    binary_name = "skillterm.exe" if sys.platform == "win32" else "skillterm"

    # Check in the same directory as this module (pip install location)
    module_dir = Path(__file__).parent
    binary_path = module_dir / binary_name
    if binary_path.exists() and os.access(binary_path, os.X_OK):
        return binary_path

    # Check in Scripts/bin directory (pip install location on some systems)
    if sys.platform == "win32":
        scripts_dir = Path(sys.prefix) / "Scripts"
    else:
        scripts_dir = Path(sys.prefix) / "bin"

    binary_path = scripts_dir / binary_name
    if binary_path.exists() and os.access(binary_path, os.X_OK):
        return binary_path

    # Check user's local bin directory
    if sys.platform != "win32":
        local_bin = Path.home() / ".local" / "bin" / binary_name
        if local_bin.exists() and os.access(local_bin, os.X_OK):
            return local_bin

    # Check if it's in PATH
    path_dirs = os.environ.get("PATH", "").split(os.pathsep)
    for path_dir in path_dirs:
        binary_path = Path(path_dir) / binary_name
        if binary_path.exists() and os.access(binary_path, os.X_OK):
            return binary_path

    raise FileNotFoundError(
        f"Could not find skillterm binary.\n\n"
        f"Searched in:\n"
        f"  - {module_dir}\n"
        f"  - {scripts_dir}\n"
        f"  - System PATH\n\n"
        f"Try reinstalling:\n"
        f"  pip install --force-reinstall skillterm\n\n"
        f"Or install via cargo:\n"
        f"  cargo install skillterm"
    )


def run(*args: str, check: bool = True) -> subprocess.CompletedProcess:
    """
    Run skillterm with the given arguments.

    Args:
        *args: Arguments to pass to skillterm
        check: If True, raise CalledProcessError on non-zero exit

    Returns:
        CompletedProcess instance with return code and output

    Raises:
        FileNotFoundError: If skillterm binary is not found
        subprocess.CalledProcessError: If check=True and command fails

    Example:
        >>> import skillterm
        >>> result = skillterm.run("--version")
        >>> print(result.returncode)
        0
    """
    binary_path = get_binary_path()
    return subprocess.run(
        [str(binary_path)] + list(args),
        check=check,
    )


def main(args: Optional[List[str]] = None) -> NoReturn:
    """
    Entry point for the skillterm CLI.

    This function is called when running `skillterm` from the command line
    after pip installation.

    Args:
        args: Command line arguments. If None, uses sys.argv[1:]

    Returns:
        Never returns; exits with skillterm's exit code
    """
    if args is None:
        args = sys.argv[1:]

    try:
        binary_path = get_binary_path()
    except FileNotFoundError as e:
        print(str(e), file=sys.stderr)
        sys.exit(1)

    try:
        result = subprocess.run([str(binary_path)] + args)
        sys.exit(result.returncode)
    except KeyboardInterrupt:
        # Handle Ctrl+C gracefully
        sys.exit(130)
    except Exception as e:
        print(f"Failed to execute skillterm: {e}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
