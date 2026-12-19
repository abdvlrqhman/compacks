#!/usr/bin/env node
// npx compacks …: runs the native compacks binary, fetching it once from the GitHub release
// (no install scripts). Same lookup as the plugins: $COMPACKS_BIN, PATH, ~/.compacks/bin.
const { spawnSync, execFileSync } = require('node:child_process')
const { existsSync, mkdirSync } = require('node:fs')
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
  const url = `https://github.com/abdvlrqhman/compacks/releases/latest/download/compacks-${t}.${process.platform === 'win32' ? 'zip' : 'tar.gz'}`
  mkdirSync(dir, { recursive: true })
  process.stderr.write(`compacks: downloading ${t}…\n`)
  if (process.platform === 'win32') {
    execFileSync('powershell', ['-NoProfile', '-Command', `$z="$env:TEMP\\compacks.zip"; Invoke-WebRequest '${url}' -OutFile $z; Expand-Archive $z -DestinationPath '${dir}' -Force`], { stdio: 'inherit' })
  } else {
    execFileSync('sh', ['-c', `curl -fsSL '${url}' | tar -xz -C '${dir}'`], { stdio: 'inherit' })
  }
  bin = join(dir, exe)
}
const r = spawnSync(bin, process.argv.slice(2), { stdio: 'inherit' })
process.exit(r.status ?? 1)
