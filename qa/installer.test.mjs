import test from 'node:test'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'

const read = path => JSON.parse(readFileSync(new URL(path, import.meta.url), 'utf8'))
const app = read('../desktop/tauri.conf.json')
const windows = app.bundle.windows

test('Windows releases use the Chinese per-user EXE installer', () => {
  assert.deepEqual(app.bundle.targets, ['nsis'])
  assert.equal(windows.nsis.installMode, 'currentUser')
  assert.deepEqual(windows.nsis.languages, ['SimpChinese'])
  assert.equal(app.version, read('../package.json').version)
  assert.equal(app.identifier, 'local.axis.desktop')
})

test('install WebView2 when missing without shipping the full runtime', () => {
  assert.equal(windows.webviewInstallMode.type, 'embedBootstrapper')
  assert.equal(windows.webviewInstallMode.silent, true)
})
