#!/usr/bin/env node
// Launcher for the native skillterm binary.
//
// The binary ships in a per-platform package
// (@agentskillspro/skillterm-<platform>-<arch>, built by
// .github/workflows/release.yml from the release archives) that npm installs
// as an optionalDependency. This shim finds it and runs it with the same
// arguments, stdio and exit code.

import { spawnSync } from "child_process";
import { existsSync } from "fs";
import { dirname, join } from "path";

const SCOPE = "@agentskillspro";

/** Platforms with a prebuilt binary, as `${process.platform}-${process.arch}`. */
export const SUPPORTED = ["linux-x64", "linux-arm64", "darwin-x64", "darwin-arm64", "win32-x64"];

/** npm package that carries the binary for this platform. */
export function platformPackage(platform: string = process.platform, arch: string = process.arch): string {
  return `${SCOPE}/skillterm-${platform}-${arch}`;
}

function binaryName(platform: string = process.platform): string {
  return platform === "win32" ? "skillterm.exe" : "skillterm";
}

/** Locate the binary, or return null with nothing printed. */
export function findBinary(): string | null {
  // Escape hatch for development and for unusual layouts.
  const override = process.env.SKILLTERM_BINARY;
  if (override) {
    return existsSync(override) ? override : null;
  }

  const key = `${process.platform}-${process.arch}`;
  if (!SUPPORTED.includes(key)) {
    return null;
  }

  const pkg = platformPackage();
  const bin = binaryName();
  try {
    const pkgJson = require.resolve(`${pkg}/package.json`);
    const candidate = join(dirname(pkgJson), "bin", bin);
    if (existsSync(candidate)) {
      return candidate;
    }
  } catch {
    // Not resolvable from here; fall through to the manual search.
  }

  const candidates = [
    join(__dirname, "..", "node_modules", pkg, "bin", bin),
    join(__dirname, "..", "..", "..", pkg, "bin", bin),
  ];
  return candidates.find((p) => existsSync(p)) ?? null;
}

function fail(lines: string[]): never {
  for (const line of lines) {
    console.error(line);
  }
  process.exit(1);
}

export function main(argv: string[] = process.argv.slice(2)): void {
  const binary = findBinary();
  if (!binary) {
    const key = `${process.platform}-${process.arch}`;
    fail(
      SUPPORTED.includes(key) || process.env.SKILLTERM_BINARY
        ? [
            `skillterm: the binary for ${key} is missing (${process.env.SKILLTERM_BINARY ?? platformPackage()}).`,
            "npm may have skipped optional dependencies (--no-optional / --omit=optional). Reinstall with:",
            "  npm install -g @agentskillspro/skillterm",
            "Or install another way: cargo install skillterm",
          ]
        : [
            `skillterm: no prebuilt binary for ${key}. Supported: ${SUPPORTED.join(", ")}.`,
            "Install from source instead: cargo install skillterm",
          ],
    );
  }

  const result = spawnSync(binary, argv, { stdio: "inherit", shell: false, windowsHide: false });

  if (result.error) {
    const code = (result.error as NodeJS.ErrnoException).code;
    fail([`skillterm: failed to run ${binary}: ${code ?? ""} ${result.error.message}`.trim()]);
  }

  if (result.signal) {
    // Re-raise so the parent shell sees the same signal (e.g. Ctrl+C).
    process.kill(process.pid, result.signal);
    return;
  }
  process.exit(result.status ?? 1);
}

if (require.main === module) {
  main();
}
