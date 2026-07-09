#!/usr/bin/env node

import { spawnSync } from "child_process";
import { existsSync } from "fs";
import { join, dirname } from "path";

// Platform mapping from Node.js to package naming
const PLATFORMS: Record<string, string> = {
  darwin: "darwin",
  linux: "linux",
  win32: "win32",
};

const ARCHS: Record<string, string> = {
  x64: "x64",
  arm64: "arm64",
};

/**
 * Resolve the path to a package's package.json
 */
function resolvePackage(packageName: string): string | null {
  try {
    return require.resolve(`${packageName}/package.json`);
  } catch {
    return null;
  }
}

/**
 * Get the path to the skillterm binary for the current platform
 */
function getBinaryPath(): string {
  const platform = PLATFORMS[process.platform];
  const arch = ARCHS[process.arch];

  if (!platform || !arch) {
    console.error(`Unsupported platform: ${process.platform}-${process.arch}`);
    console.error("Supported platforms: linux-x64, linux-arm64, darwin-x64, darwin-arm64, win32-x64");
    process.exit(1);
  }

  const packageName = `@claudeskillspro/skillterm-${platform}-${arch}`;
  const binaryName = process.platform === "win32" ? "skillterm.exe" : "skillterm";

  // Try to find the platform-specific package
  const packagePath = resolvePackage(packageName);

  if (packagePath) {
    const binPath = join(dirname(packagePath), "bin", binaryName);
    if (existsSync(binPath)) {
      return binPath;
    }
  }

  // Try alternative locations
  const alternativePaths = [
    // In node_modules relative to this package
    join(__dirname, "..", "node_modules", packageName, "bin", binaryName),
    // Global node_modules
    join(__dirname, "..", "..", "..", packageName, "bin", binaryName),
  ];

  for (const altPath of alternativePaths) {
    if (existsSync(altPath)) {
      return altPath;
    }
  }

  // Provide helpful error message
  console.error(`Binary not found for ${platform}-${arch}`);
  console.error("");
  console.error("The platform-specific package may not have been installed correctly.");
  console.error("Try reinstalling:");
  console.error("  npm uninstall @claudeskillspro/skillterm && npm install @claudeskillspro/skillterm");
  console.error("");
  console.error("Or install skillterm directly via cargo:");
  console.error("  cargo install skillterm");
  process.exit(1);
}

/**
 * Main entry point - execute the skillterm binary with passed arguments
 */
function main(): void {
  const binaryPath = getBinaryPath();
  const args = process.argv.slice(2);

  const result = spawnSync(binaryPath, args, {
    stdio: "inherit",
    shell: false,
  });

  if (result.error) {
    // Handle specific error types
    if ((result.error as NodeJS.ErrnoException).code === "ENOENT") {
      console.error(`Failed to execute skillterm: binary not found at ${binaryPath}`);
    } else if ((result.error as NodeJS.ErrnoException).code === "EACCES") {
      console.error(`Failed to execute skillterm: permission denied for ${binaryPath}`);
    } else {
      console.error(`Failed to execute skillterm: ${result.error.message}`);
    }
    process.exit(1);
  }

  // Exit with the same code as the child process
  process.exit(result.status ?? 1);
}

main();
