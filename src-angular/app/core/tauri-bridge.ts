import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'

import type {
	ContextBridgeApi,
	IpcFromMainEmitHandlers,
	IpcInvokeHandlers,
	IpcToMainEmitHandlers,
} from '../../../src-shared/interfaces/ipc.interface'

/**
 * `window.electron` for the Tauri build: the same `ContextBridgeApi` the Electron preload exposed, so services and
 * components keep calling `window.electron.invoke.x(input)`. Every call maps to the Rust command `snake_case(x)`
 * with its argument passed as `input`; `on.x` listens to the backend event `x`.
 */

/** `catalogGetChartsCount` -> `catalog_get_charts_count`. */
export function commandName(key: string) {
	return key.replace(/[A-Z]/g, c => `_${c.toLowerCase()}`)
}

/** Rust errors arrive as plain strings; rethrow them as `Error`s like Electron's ipcRenderer did. */
function toError(err: unknown) {
	if (err instanceof Error) return err
	return new Error(typeof err === 'string' ? err : JSON.stringify(err))
}

function call(key: string, input: unknown) {
	const args = input === undefined ? {} : { input }
	return invoke(commandName(key), args).catch(err => {
		throw toError(err)
	})
}

const invokeHandlers = new Proxy({} as IpcInvokeHandlers, {
	get: (_target, key) => (input: unknown) => call(String(key), input),
})

const emitHandlers = new Proxy({} as IpcToMainEmitHandlers, {
	get: (_target, key) => (input: unknown) => {
		call(String(key), input).catch(err => console.error(`[bridge] ${String(key)} failed:`, err))
	},
})

const listenerAdders = new Proxy({} as IpcFromMainEmitHandlers, {
	get: (_target, key) => (listener: (data: unknown) => void) => {
		listen(String(key), event => listener(event.payload)).catch(err => console.error(`[bridge] listen ${String(key)} failed:`, err))
	},
})

export function installTauriBridge() {
	const api: ContextBridgeApi = { invoke: invokeHandlers, emit: emitHandlers, on: listenerAdders }
	Object.defineProperty(window, 'electron', { value: api, configurable: false, writable: false })
}
