import { useMemo, useState } from 'react'
import type { LargeFileEntry } from '../types'
import { formatBytes, formatDate, formatDisplayPath } from '../utils/format'
import { BulkActionBar } from './BulkActionBar'
import { FileActions } from './FileActions'

interface LargeFilesTableProps {
  files: LargeFileEntry[]
  minimumSize: number
  onMinimumSizeChange: (value: number) => void
  onQueryChange: (value: string) => void
  query: string
  onReveal: (path: string) => void
  onTrash: (path: string) => void
  onBatchTrash: (paths: string[], clearSelection: () => void) => void
  onBatchReveal: (paths: string[]) => void
}

const SIZE_FILTERS = [
  { label: '500 MB+', value: 500 * 1024 ** 2 },
  { label: '1 GB+', value: 1024 ** 3 },
  { label: '5 GB+', value: 5 * 1024 ** 3 },
]

export function LargeFilesTable({
  files,
  minimumSize,
  onMinimumSizeChange,
  onQueryChange,
  query,
  onReveal,
  onTrash,
  onBatchTrash,
  onBatchReveal,
}: LargeFilesTableProps) {
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set())

  const selectedVisibleFiles = useMemo(
    () => files.filter((file) => selectedPaths.has(file.path)),
    [files, selectedPaths],
  )

  const totalSelectedSize = selectedVisibleFiles.reduce((sum, file) => sum + file.size, 0)
  const containsBlockedOnly =
    selectedVisibleFiles.length > 0 &&
    selectedVisibleFiles.every((file) => file.riskLevel === 'system')
  const isAllSelected = files.length > 0 && files.every((file) => selectedPaths.has(file.path))

  const handleSelectAll = (checked: boolean) => {
    if (checked) {
      const next = new Set(selectedPaths)
      files.forEach((file) => next.add(file.path))
      setSelectedPaths(next)
      return
    }

    const next = new Set(selectedPaths)
    files.forEach((file) => next.delete(file.path))
    setSelectedPaths(next)
  }

  const handleToggleFile = (path: string) => {
    const next = new Set(selectedPaths)
    if (next.has(path)) {
      next.delete(path)
    } else {
      next.add(path)
    }
    setSelectedPaths(next)
  }

  const clearSelection = () => setSelectedPaths(new Set())

  return (
    <section className="panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Büyük dosya masası</p>
          <h2>Tek tek dosyaya inen net çalışma alanı</h2>
        </div>
        <p className="muted-copy">
          Dosya adı, yol, son değişim ve risk aynı satırda kalır. Karar vermek için sekme
          değiştirmek gerekmez.
        </p>
      </div>

      <div className="table-toolbar">
        <label className="search-field">
          <span>Ara</span>
          <input
            type="search"
            value={query}
            onChange={(event) => onQueryChange(event.target.value)}
            placeholder="Dosya adı, yol veya kategori"
          />
        </label>

        <div className="filter-group" role="tablist" aria-label="Boyut filtresi">
          {SIZE_FILTERS.map((filter) => (
            <button
              key={filter.label}
              className="pill-button"
              data-active={filter.value === minimumSize}
              onClick={() => onMinimumSizeChange(filter.value)}
              type="button"
            >
              {filter.label}
            </button>
          ))}
        </div>
      </div>

      <div className="table-shell">
        <table>
          <thead>
            <tr>
              <th className="checkbox-cell">
                <input
                  type="checkbox"
                  checked={isAllSelected}
                  onChange={(event) => handleSelectAll(event.target.checked)}
                  title="Listelenen tüm dosyaları seç"
                />
              </th>
              <th>Dosya</th>
              <th>Tür</th>
              <th>Boyut</th>
              <th>Son değişim</th>
              <th>Risk</th>
              <th>Eylem</th>
            </tr>
          </thead>
          <tbody>
            {files.map((file) => {
              const isSelected = selectedPaths.has(file.path)

              return (
                <tr key={file.id} data-selected={isSelected}>
                  <td className="checkbox-cell">
                    <input
                      type="checkbox"
                      checked={isSelected}
                      onChange={() => handleToggleFile(file.path)}
                    />
                  </td>
                  <td>
                    <div className="file-cell">
                      <strong>{file.name}</strong>
                      <code>{formatDisplayPath(file.path)}</code>
                    </div>
                  </td>
                  <td>{file.category}</td>
                  <td>{formatBytes(file.size)}</td>
                  <td>{formatDate(file.modifiedAt)}</td>
                  <td>
                    <span className="badge" data-tone={file.riskLevel}>
                      {file.riskLevel === 'safe'
                        ? 'Güvenli'
                        : file.riskLevel === 'review'
                          ? 'Kontrol et'
                          : 'Sistem'}
                    </span>
                  </td>
                  <td>
                    <FileActions path={file.path} onReveal={onReveal} onTrash={onTrash} />
                  </td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </div>

      <BulkActionBar
        selectedCount={selectedVisibleFiles.length}
        totalSize={totalSelectedSize}
        containsBlockedOnly={containsBlockedOnly}
        onReveal={() => onBatchReveal(selectedVisibleFiles.map((file) => file.path))}
        onTrash={() => onBatchTrash(selectedVisibleFiles.map((file) => file.path), clearSelection)}
      />
    </section>
  )
}
