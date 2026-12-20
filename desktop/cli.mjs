import { execFileSync, spawnSync } from 'node:child_process'
import { createRequire } from 'node:module'

const cli = createRequire(import.meta.url).resolve('@tauri-apps/cli/tauri.js')
const args = process.argv.slice(2)
// Serve the same embedded assets in both modes. No static HTTP server or port.
if (args[0] === 'dev') {
  args.splice(1, 0, '--no-dev-server', '--no-watch')
  if (process.platform === 'win32') {
    // Let Cargo rebuild even while the first dev session is still running.
    const host = execFileSync('rustc', ['-vV'], { encoding: 'utf8' }).match(/^host: (\S+)/m)[1]
    const target = host.toUpperCase().replaceAll('-', '_')
    process.env[`CARGO_TARGET_${target}_RUNNER`] ??= 'node dev-runner.mjs'
  }
}
const result = spawnSync(process.execPath, [cli, ...args], {
  cwd: new URL('.', import.meta.url), stdio: 'inherit',
})
if (result.error) throw result.error
process.exitCode = result.status ?? 1
