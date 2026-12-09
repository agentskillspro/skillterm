// Run with `npm test` (builds dist/ first). Uses only Node's built-in test runner.
"use strict";

const test = require("node:test");
const assert = require("node:assert");
const { spawnSync } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const shim = path.join(__dirname, "..", "dist", "index.js");
const { platformPackage, SUPPORTED } = require(shim);

function fakeBinary(body) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), "skillterm-shim-"));
  if (process.platform === "win32") {
    const file = path.join(dir, "fake.cmd");
    fs.writeFileSync(file, `@echo off\r\n${body.win}\r\n`);
    return file;
  }
  const file = path.join(dir, "fake.sh");
  fs.writeFileSync(file, `#!/bin/sh\n${body.sh}\n`, { mode: 0o755 });
  return file;
}

test("platform package names match the release matrix", () => {
  assert.strictEqual(platformPackage("linux", "x64"), "@agentskillspro/skillterm-linux-x64");
  assert.strictEqual(platformPackage("win32", "x64"), "@agentskillspro/skillterm-win32-x64");
  const pkg = JSON.parse(fs.readFileSync(path.join(__dirname, "..", "package.json"), "utf8"));
  const deps = Object.keys(pkg.optionalDependencies).sort();
  assert.deepStrictEqual(deps, SUPPORTED.map((k) => `@agentskillspro/skillterm-${k}`).sort());
  for (const v of Object.values(pkg.optionalDependencies)) {
    assert.strictEqual(v, pkg.version, "optionalDependencies must pin the package version");
  }
});

test("forwards arguments, stdout and exit code", { skip: process.platform === "win32" }, () => {
  const bin = fakeBinary({ sh: 'echo "args:$*"; exit 7' });
  const r = spawnSync(process.execPath, [shim, "generate", "jq"], {
    env: { ...process.env, SKILLTERM_BINARY: bin },
    encoding: "utf8",
  });
  assert.strictEqual(r.status, 7);
  assert.match(r.stdout, /args:generate jq/);
});

test("exits 1 with a hint when the binary is missing", () => {
  const r = spawnSync(process.execPath, [shim, "--version"], {
    env: { ...process.env, SKILLTERM_BINARY: path.join(os.tmpdir(), "does-not-exist-skillterm") },
    encoding: "utf8",
  });
  assert.strictEqual(r.status, 1);
  assert.match(r.stderr, /cargo install skillterm/);
});
