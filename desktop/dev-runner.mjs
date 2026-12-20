import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdtempSync, rmdirSync, unlinkSync } from 'node:fs'
import { basename, dirname, join } from 'node:path'

// Windows locks running executables. Each cargo run uses a private copy
// beside the build output, leaving the original available for the next build.
const [binary, ...args] = process.argv.slice(2)
const directory = mkdtempSync(join(dirname(binary), 'axis-dev-'))
const executable = join(directory, basename(binary))
try {
  copyFileSync(binary, executable)
  const result = spawnSync(executable, args, { stdio: 'inherit' })
  if (result.error) throw result.error
  process.exitCode = result.status ?? 1
} finally {
  unlinkSync(executable)
  rmdirSync(directory)
}
