import assert from 'node:assert/strict'
import test from 'node:test'
import { call, subscribe } from '../src/bridge.ts'

test('a failed listener can retry before the next snapshot', async t => {
  let attempts = 0
  let deliver
  const snapshots = []
  globalThis.window = { __TAURI_INTERNALS__: {
    transformCallback(fn) { deliver = fn; return 1 },
    async invoke(cmd, args) {
      if (cmd === 'plugin:event|listen') {
        if (++attempts === 1) throw new Error('listener unavailable')
        return 42
      }
      assert.equal(cmd, 'dispatch')
      if (args.req.op === 'status') return { session: 'test' }
      snapshots.push(args.req.op)
      return {}
    }
  } }
  t.after(() => { delete globalThis.window })
  const changes = []
  const unsubscribe = subscribe(event => changes.push(event))
  await assert.rejects(call('view.read', {}), /listener unavailable/)
  assert.deepEqual(snapshots, [])
  await Promise.all([call('view.read', {}), call('view.read', {})])
  assert.equal(attempts, 2)
  assert.deepEqual(snapshots, ['view.read', 'view.read'])
  deliver({ payload: { revision: 1 } })
  unsubscribe()
  deliver({ payload: { revision: 2 } })
  assert.deepEqual(changes, [{ revision: 1 }])
})
