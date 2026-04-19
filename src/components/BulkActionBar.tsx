import { formatBytes } from '../utils/format'

interface BulkActionBarProps {
  selectedCount: number
  totalSize: number
  onTrash: () => void
  onReveal: () => void
  disabled?: boolean
  containsBlockedOnly?: boolean
}

export function BulkActionBar({
  selectedCount,
  totalSize,
  onTrash,
  onReveal,
  disabled = false,
  containsBlockedOnly = false,
}: BulkActionBarProps) {
  if (selectedCount === 0) return null

  const isRevealDisabled = disabled || selectedCount > 5
  const isTrashDisabled = disabled || containsBlockedOnly

  return (
    <div className="bulk-action-bar">
      <div className="bulk-summary">
        <span className="badge" data-tone="review">
          {selectedCount} öğe seçildi
        </span>
        <span className="meta-label">
          Tahmini kazanım: <strong>{formatBytes(totalSize)}</strong>
        </span>
      </div>

      <div className="bulk-actions">
        <button
          className="ghost-button"
          onClick={onReveal}
          disabled={isRevealDisabled}
          title={
            selectedCount > 5
              ? 'Aynı anda en fazla 5 konum açılabilir.'
              : 'Seçilen dosyaların bulunduğu klasörleri aç'
          }
          type="button"
        >
          Konumları Aç
        </button>
        <button
          className="primary-button danger"
          onClick={onTrash}
          disabled={isTrashDisabled}
          title={
            containsBlockedOnly
              ? 'Seçim sadece sistem korumalı dosyalar içeriyor.'
              : 'Seçilen dosyaları geri dönüşüm kutusuna taşı'
          }
          type="button"
        >
          Toplu Çöpe Taşı
        </button>
      </div>
    </div>
  )
}
