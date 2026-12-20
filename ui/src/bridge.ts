import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Args = Record<string, unknown>
export type Data = Record<string, unknown>
export type Change = { opId: string; revision: number; ids: string[] }

const subscribers = new Set<(event: Change) => void>()
let ready: Promise<unknown> | undefined

export async function call(op: string, args: Args): Promise<Data> {
  await ready
  const { key, revision, ...payload } = args
  return invoke<Data>('dispatch', { req: { op, args: payload, key, revision } })
}

export function subscribe(fn: (event: Change) => void): () => void {
  subscribers.add(fn)
  // One listener for the lifetime of this webview. Install before the first snapshot.
  ready ??= listen<Change>('axis-change', ({ payload }) => {
    subscribers.forEach(subscriber => subscriber(payload))
  })
  return () => { subscribers.delete(fn) }
}
