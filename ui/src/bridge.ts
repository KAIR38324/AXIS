import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

export type Args = Record<string, unknown>
export type Data = Record<string, unknown>
export type Change = { opId: string; revision: number; ids: string[]; target?: Data }
const navigation = new Set<(target: Data) => void>()

export function onNavigate(fn: (target: Data) => void): () => void {
  navigation.add(fn)
  void ensureListener()
  return () => { navigation.delete(fn) }
}

const subscribers = new Set<(event: Change) => void>()
let ready: Promise<unknown> | undefined
let session: Promise<string> | undefined

function openSession(): Promise<string> {
  return invoke<Data>('dispatch', { req: { op: 'status', args: {} } }).then(status => {
    if (typeof status.session !== 'string') throw new Error('无法读取工作区会话')
    return status.session
  }).catch(error => {
    session = undefined
    throw error
  })
}

export async function call(op: string, args: Args): Promise<Data> {
  // Bind the request before any async wait. Never replay a write after a restore.
  const current = session ??= openSession()
  const [id] = await Promise.all([current, subscribers.size ? ensureListener() : ready])
  const { key, revision, ...payload } = args
  const result = await invoke<Data>('dispatch', { req: { op, args: payload, key, revision, session: id } })
  if (((op === 'restore.confirm' || op === 'access.restore') && result.restored === true) || (op === 'storage.move' && result.moved === true)) {
    session = Promise.resolve(String(result.session))
    subscribers.forEach(fn => fn({ opId: op === 'storage.move' ? 'move' : 'restore', ids: [], revision: Number(result.revision) }))
  }
  return result
}

// One listener per webview. A failed attempt rejects waiting calls without replaying them.
function ensureListener() {
  if (!ready) {
    ready = listen<Change>('axis-change', ({ payload }) => {
      if (payload.opId === 'navigate' && payload.target) {
        const target = payload.target
        navigation.forEach(fn => fn(target))
        return
      }
      subscribers.forEach(subscriber => subscriber(payload))
    })
    void ready.catch(() => { ready = undefined })
  }
  return ready
}

export function subscribe(fn: (event: Change) => void): () => void {
  subscribers.add(fn)
  ensureListener()
  return () => { subscribers.delete(fn) }
}
