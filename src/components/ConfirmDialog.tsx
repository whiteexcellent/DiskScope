import type { ActionGuardLevel } from '../types'

interface ConfirmDialogProps {
  isOpen: boolean
  title: string
  message: string
  guardLevel: ActionGuardLevel
  onConfirm: () => void
  onCancel: () => void
  confirmLabel?: string
}

export function ConfirmDialog({
  isOpen,
  title,
  message,
  guardLevel,
  onConfirm,
  onCancel,
  confirmLabel = 'Onayla',
}: ConfirmDialogProps) {
  if (!isOpen) return null

  const isWarning = guardLevel === 'warning'

  return (
    <div className="dialog-backdrop">
      <div className="dialog-box">
        <h2>{title}</h2>
        <p>{message}</p>

        {isWarning ? (
          <div className="notice-banner">
            Dikkat: Bu işlem hassas bir öğeyi etkileyebilir. Onaylamadan önce yolu kontrol et.
          </div>
        ) : null}

        <div className="dialog-actions">
          <button className="ghost-button" onClick={onCancel} type="button">
            İptal
          </button>
          <button
            className={guardLevel === 'allowed' ? 'primary-button' : 'danger-button'}
            onClick={onConfirm}
            type="button"
          >
            {confirmLabel}
          </button>
        </div>
      </div>
    </div>
  )
}
