import type { ScanResult, LargeFileEntry, SuggestionEntry } from '../types'

/**
 * Pure function to reconcile a ScanResult by removing trashed paths
 * and decrementing top-level aggregations safely.
 */
export function reconcileScanResult(
  current: ScanResult,
  trashedPathsSet: Set<string>,
  freedSpace: number
): ScanResult {
  // If nothing was trashed, return identical reference
  if (trashedPathsSet.size === 0) {
    return current
  }

  // Safely filter out large files
  const nextLargeFiles: LargeFileEntry[] = current.largeFiles.filter(
    (file) => !trashedPathsSet.has(file.path)
  )

  // Safely filter or adjust suggestions based on path references
  // Assuming suggestion `targetPath` exists to match against, or filtering
  // if suggestion implicitly involves the exact deleted paths.
  // Actually, diskscope maps suggestion.id to path for simpler recommendations,
  // or suggestion actions might pass the targeted directory.
  // We'll filter out any suggestions that match exactly the deleted paths.
  const nextSuggestions: SuggestionEntry[] = current.suggestions.filter(
    (s) => !trashedPathsSet.has(s.id) && !trashedPathsSet.has(s.targetPath)
  )

  // Calculate items removed counts
  const filesRemoved = current.largeFiles.length - nextLargeFiles.length

  // Update derivable totals safely
  const nextTotalSize = Math.max(0, current.totalSize - freedSpace)
  const nextTotalFiles = Math.max(0, current.totalFiles - filesRemoved)
  // totalCleanable represents what is left that can be freed
  const nextTotalCleanable = Math.max(0, current.totalCleanable - freedSpace)

  // Re-map top level metrics if they map directly.
  // Currently the mock data has three basic metrics:
  // "Taranan boyut", "Toplam dosya", "Tahmini boşaltılabilir alan"
  const nextSummaryMetrics = current.summaryMetrics.map((sm) => {
    if (sm.label === 'Taranan boyut') {
      return { ...sm, value: nextTotalSize }
    }
    if (sm.label === 'Toplam dosya') {
      return { ...sm, value: nextTotalFiles }
    }
    if (sm.label === 'Tahmini boşaltılabilir alan') {
      return { ...sm, value: nextTotalCleanable }
    }
    return sm
  })

  // Assemble the reconciled result.
  // Treemaps and complex graphs remain intact because they are too expensive to walk.
  return {
    ...current,
    totalSize: nextTotalSize,
    totalFiles: nextTotalFiles,
    totalCleanable: nextTotalCleanable,
    largeFiles: nextLargeFiles,
    suggestions: nextSuggestions,
    summaryMetrics: nextSummaryMetrics,
  }
}
