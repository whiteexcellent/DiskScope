interface FileActionsProps {
  path: string
  onReveal: (path: string) => void
  onTrash: (path: string) => void
}

export function FileActions({ path, onReveal, onTrash }: FileActionsProps) {
  return (
    <div className="file-actions-row">
      <button
        className="action-icon-btn"
        onClick={() => onReveal(path)}
        title="Dosya Gezgini içinde aç"
        type="button"
      >
        Konumu Aç
      </button>
      <button
        className="action-icon-btn danger"
        onClick={() => onTrash(path)}
        title="Geri dönüşüm kutusuna taşı"
        type="button"
      >
        Çöpe Taşı
      </button>
    </div>
  )
}
