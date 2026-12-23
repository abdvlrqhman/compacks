#!/usr/bin/env node
// npx compacks …: runs the native compacks binary, fetching it once from the GitHub release
// (no install scripts). Same lookup as the plugins: $COMPACKS_BIN, PATH, ~/.compacks/bin.
const { spawnSync, execFileSync } = require('node:child_process')
const { createHash } = require('node:crypto')
const { existsSync, mkdirSync, mkdtempSync, renameSync, rmSync, writeFileSync } = require('node:fs')
const { join, delimiter } = require('node:path')
const os = require('node:os')

const exe = process.platform === 'win32' ? 'compacks.exe' : 'compacks'
const dir = join(os.homedir(), '.compacks', 'bin')
const onPath = (process.env.PATH || '').split(delimiter).map((d) => join(d, exe)).find((p) => existsSync(p) && !p.includes('node_modules'))
let bin = [process.env.COMPACKS_BIN, onPath, join(dir, exe)].find((p) => p && existsSync(p))

if (!bin) {
  const targets = { 'linux-x64': 'x86_64-unknown-linux-musl', 'linux-arm64': 'aarch64-unknown-linux-musl', 'darwin-x64': 'x86_64-apple-darwin', 'darwin-arm64': 'aarch64-apple-darwin', 'win32-x64': 'x86_64-pc-windows-msvc', 'win32-arm64': 'aarch64-pc-windows-msvc' }
  const t = targets[`${process.platform}-${process.arch}`]
  if (!t) { console.error(`compacks: no prebuilt binary for ${process.platform}-${process.arch}; cargo install --git https://github.com/abdvlrqhman/compacks`); process.exit(1) }
  const win = process.platform === 'win32'
  const url = `https://github.com/abdvlrqhman/compacks/releases/latest/download/compacks-${t}`
  mkdirSync(dir, { recursive: true })
  const tmp = mkdtempSync(join(dir, '.get-'))
  try {
    process.stderr.write(`compacks: downloading ${t}…\n`)
    const get = (u) => execFileSync('curl', ['-fsSL', u], { maxBuffer: 1 << 28 })
    const data = get(`${url}.${win ? 'zip' : 'tar.gz'}`)
    const want = get(`${url}.sha256`).toString().trim().split(/\s+/)[0].toLowerCase()
    if (createHash('sha256').update(data).digest('hex') !== want) { console.error('compacks: checksum mismatch, nothing installed'); process.exit(1) }
    writeFileSync(join(tmp, 'c'), data)
    execFileSync('tar', ['-xf', join(tmp, 'c'), '-C', tmp]) // Windows 10+ ships a tar that reads zip
    renameSync(join(tmp, exe), join(dir, exe))
  } finally {
    rmSync(tmp, { recursive: true, force: true })
  }
  bin = join(dir, exe)
}
const r = spawnSync(bin, process.argv.slice(2), { stdio: 'inherit' })
process.exit(r.status ?? 1)
