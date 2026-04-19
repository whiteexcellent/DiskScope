import type { SuggestionEntry } from '../types'
import { formatBytes, formatDisplayPath } from '../utils/format'

interface SuggestionCardProps {
  item: SuggestionEntry
  onReveal: (path: string) => void
}

export function SuggestionCard({ item, onReveal }: SuggestionCardProps) {
  return (
    <article className="suggestion-card">
      <div className="suggestion-head">
        <div>
          <p className="eyebrow">{item.category}</p>
          <h3>{item.title}</h3>
        </div>
        <span className="badge" data-tone={item.riskLevel}>
          {item.riskLevel === 'safe'
            ? 'Güvenli silinebilir'
            : item.riskLevel === 'review'
              ? 'Kontrol ederek sil'
              : 'Dokunma önerilmez'}
        </span>
      </div>

      <p>{item.description}</p>

      <div className="suggestion-meta">
        <div>
          <span className="meta-label">Neden çıktı?</span>
          <strong>{item.reason}</strong>
        </div>
        <div>
          <span className="meta-label">Tahmini kazanım</span>
          <strong>{item.estimatedSize > 0 ? formatBytes(item.estimatedSize) : 'Bilgilendirme'}</strong>
        </div>
      </div>

      <div className="suggestion-footer">
        <code>{formatDisplayPath(item.targetPath)}</code>
        <button type="button" onClick={() => onReveal(item.targetPath)}>
          {item.actionLabel}
        </button>
      </div>
    </article>
  )
}
