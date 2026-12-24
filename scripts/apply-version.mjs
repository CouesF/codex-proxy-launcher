#!/usr/bin/env node
import { readFileSync, writeFileSync } from 'node:fs'
import { resolve } from 'node:path'

const root = resolve(import.meta.dirname, '..')
const channel = process.argv[2] === 'release' ? 'release' : 'local'
const versions = JSON.parse(readFileSync(resolve(root, 'versions.json'), 'utf8'))
const version = versions[channel]
if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
  throw new Error(`versions.json 中的 ${channel} 版本无效：${version}`)
}

function updateFile(path, update) {
  const file = resolve(root, path)
  const current = readFileSync(file, 'utf8')
  const next = update(current)
  if (next !== current) writeFileSync(file, next)
}

function updateJson(path, update) {
  updateFile(path, (text) => {
    const data = JSON.parse(text)
    update(data)
    return `${JSON.stringify(data, null, 2)}\n`
  })
}

updateJson('package.json', (data) => {
  data.version = version
})
updateJson('package-lock.json', (data) => {
  data.version = version
  data.packages[''].version = version
})
updateJson('src-tauri/tauri.conf.json', (data) => {
  data.version = version
})
updateFile('src-tauri/Cargo.toml', (text) =>
  text.replace(/^version = "[^"]+"/m, `version = "${version}"`),
)
updateFile('src-tauri/Cargo.lock', (text) =>
  text.replace(
    /(^\[\[package\]\]\r?\nname = "agent-proxy-launcher"\r?\nversion = ")[^"]+"/m,
    (_, prefix) => `${prefix}${version}"`,
  ),
)
console.log(`已写入${channel === 'release' ? '发布' : '本地'}版本 ${version}`)
