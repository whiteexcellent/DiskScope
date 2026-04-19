export type View = 'home' | 'results' | 'suggestions' | 'history' | 'settings'

export type ScanMode = 'quick' | 'full'

export type RiskLevel = 'safe' | 'review' | 'system'

export type HealthLevel = 'healthy' | 'warning' | 'critical'

export interface DriveStatus {
  id: string
  label: string
  mount: string
  used: number
  total: number
  primaryHotspot: string
  lastScan: string
  health: HealthLevel
}

export interface ScanTarget {
  id: string
  label: string
  path: string
  scope: 'Sürücü' | 'Klasör'
  quickEstimate: string
  deepEstimate: string
  summary: string
  targetFiles?: number | null
  targetFolders?: number | null
  totalSize?: number | null
}

export interface SummaryMetric {
  label: string
  value: number
  note: string
}

export interface FileTypeSlice {
  label: string
  size: number
  share: number
  tone: 'cyan' | 'amber' | 'violet' | 'green' | 'rose'
}

export interface HotspotFolder {
  id: string
  name: string
  path: string
  size: number
  share: number
  note: string
}

export interface FolderNode {
  id: string
  name: string
  path: string
  size: number
  share: number
  fileCount: number
  depth: number
}

export interface LargeFileEntry {
  id: string
  name: string
  path: string
  size: number
  category: string
  modifiedAt: string
  riskLevel: RiskLevel
}

export interface SuggestionEntry {
  id: string
  title: string
  description: string
  reason: string
  category: string
  estimatedSize: number
  riskLevel: RiskLevel
  actionLabel: string
  targetPath: string
}

export interface HistoryEntry {
  id: string
  scannedAt: string
  target: string
  totalSize: number
  cleanableSize: number
  deltaFromPrevious: number
  note: string
}

export interface QuickAction {
  id: string
  label: string
  description: string
  suggestion: string
}

export interface ScanProgressPayload {
  path: string
  scanMode: ScanMode
  scannedFiles: number
  scannedFolders: number
  bytesDiscovered: number
  progress: number
  currentPath: string
  inaccessibleCount: number
  elapsedMs: number
}

export interface ScanResult {
  sessionId: string
  target: ScanTarget
  startedAt: string
  finishedAt: string
  durationMs: number
  totalSize: number
  totalFiles: number
  totalFolders: number
  inaccessibleCount: number
  totalCleanable: number
  summaryMetrics: SummaryMetric[]
  fileTypeSlices: FileTypeSlice[]
  hotspotFolders: HotspotFolder[]
  folderNodes: FolderNode[]
  largeFiles: LargeFileEntry[]
  suggestions: SuggestionEntry[]
  historyEntry: HistoryEntry
}

export interface BootstrapPayload {
  drives: DriveStatus[]
  defaultTargets: ScanTarget[]
  history: HistoryEntry[]
  lastScan: ScanResult | null
}

export type ActionGuardLevel = 'allowed' | 'warning' | 'blocked'

export interface ActionResult {
  success: boolean
  action: string
  path: string
  message: string
  guardLevel: ActionGuardLevel
  blockedReason: string | null
  spaceFreedEstimate: number | null
}

export interface BatchActionResult {
  totalRequested: number
  totalSucceeded: number
  totalFailed: number
  totalBlocked: number
  totalSpaceFreed: number
  itemResults: ActionResult[]
}

export interface ActionLogEntry {
  id: string
  actionType: string
  targetPath: string
  status: string
  guardLevel: ActionGuardLevel
  message?: string
  sizeBytes?: number | null
  executedAt: string
}

export interface ToastMessage {
  id: string
  type: 'success' | 'error' | 'warning' | 'info'
  title: string
  detail?: string
}
