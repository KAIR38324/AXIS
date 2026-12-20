import { defineConfig } from '@playwright/test'
import { join } from 'node:path'

const output = process.env.AXIS_TEST_OUTPUT
if (!output) throw new Error('Set AXIS_TEST_OUTPUT to an isolated test directory')

export default defineConfig({
  testDir: 'e2e',
  workers: 1,
  outputDir: join(output, 'playwright'),
  reporter: 'list',
  use: {
    channel: 'chrome', baseURL: 'http://127.0.0.1:15267',
    launchOptions: {
      args: ['--disable-background-networking', '--disable-sync', '--no-first-run'],
      env: { ...process.env, TEMP: output, TMP: output, TMPDIR: output },
    },
  },
  webServer: {
    command: 'pnpm dev --port 15267 --strictPort',
    port: 15267,
    stdout: 'ignore',
  },
})
