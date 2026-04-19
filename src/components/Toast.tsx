import type { ToastMessage } from '../types'

interface ToastProps {
  toasts: ToastMessage[]
}

export function Toast({ toasts }: ToastProps) {
  if (toasts.length === 0) return null

  return (
    <div className="toast-container">
      {toasts.map((toast) => (
        <div key={toast.id} className="toast" data-tone={toast.type}>
          <strong>{toast.title}</strong>
          {toast.detail && <p>{toast.detail}</p>}
        </div>
      ))}
    </div>
  )
}
