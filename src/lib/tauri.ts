import type { ActionResult, BatchActionResult, BootstrapPayload, ScanProgressPayload, ScanResult, ScanMode, ActionLogEntry } from '../types'

declare global {
  interface Window {
    __TAURI_INTERNALS__?: unknown
  }
}

export function isTauriEnvironment() {
  return typeof window !== 'undefined' && typeof window.__TAURI_INTERNALS__ !== 'undefined'
}

export async function bootstrapNative() {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<BootstrapPayload>('bootstrap')
}

export async function runNativeScan(path: string, scanMode: ScanMode) {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<ScanResult>('run_scan', { request: { path, scanMode } })
}

export async function pickNativeDirectory() {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<string | null>('pick_scan_directory')
}

export async function refreshNativeHistory() {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<BootstrapPayload['history']>('get_history')
}

export async function listenToScanProgress(
  callback: (payload: ScanProgressPayload) => void,
) {
  const { listen } = await import('@tauri-apps/api/event')
  return listen<ScanProgressPayload>('scan-progress', (event) => callback(event.payload))
}

export async function revealPath(path: string) {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<ActionResult>('reveal_path', { path })
}

export async function trashPath(path: string) {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<ActionResult>('trash_path', { path })
}

export async function checkPathGuard(path: string): Promise<ActionResult> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<ActionResult>('check_path_guard', { path })
}

export async function trashPaths(paths: string[]): Promise<BatchActionResult> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<BatchActionResult>('trash_paths', { paths })
}

export async function revealPaths(paths: string[]): Promise<BatchActionResult> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<BatchActionResult>('reveal_paths', { paths })
}

export async function checkPathGuards(paths: string[]): Promise<BatchActionResult> {
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<BatchActionResult>('check_paths_guard', { paths })
}

export async function fetchActionLogs(limit: number = 500): Promise<ActionLogEntry[]> {
  if (!isTauriEnvironment()) {
    return []
  }
  const { invoke } = await import('@tauri-apps/api/core')
  return invoke<ActionLogEntry[]>('get_action_logs', { limit })
}
