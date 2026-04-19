import { Component, type ErrorInfo, type ReactNode } from 'react'

interface ErrorBoundaryProps {
  children: ReactNode
}

interface ErrorBoundaryState {
  detail: string | null
  error: Error | null
}

export class ErrorBoundary extends Component<
  ErrorBoundaryProps,
  ErrorBoundaryState
> {
  state: ErrorBoundaryState = {
    detail: null,
    error: null,
  }

  private handleWindowError = (event: ErrorEvent) => {
    const detail =
      event.error instanceof Error
        ? event.error.stack ?? event.error.message
        : event.message

    this.setState({
      detail,
      error:
        event.error instanceof Error
          ? event.error
          : new Error(event.message || 'Bilinmeyen renderer hatasi'),
    })
  }

  private handleRejection = (event: PromiseRejectionEvent) => {
    const reason =
      event.reason instanceof Error
        ? event.reason
        : new Error(String(event.reason ?? 'Bilinmeyen async hata'))

    this.setState({
      detail: reason.stack ?? reason.message,
      error: reason,
    })
  }

  static getDerivedStateFromError(error: Error): Partial<ErrorBoundaryState> {
    return {
      detail: error.stack ?? error.message,
      error,
    }
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    this.setState({
      detail: [error.stack ?? error.message, info.componentStack]
        .filter(Boolean)
        .join('\n\n'),
      error,
    })
  }

  componentDidMount() {
    window.addEventListener('error', this.handleWindowError)
    window.addEventListener('unhandledrejection', this.handleRejection)
  }

  componentWillUnmount() {
    window.removeEventListener('error', this.handleWindowError)
    window.removeEventListener('unhandledrejection', this.handleRejection)
  }

  render() {
    const { detail, error } = this.state

    if (!error) {
      return this.props.children
    }

    return (
      <main className="crash-shell">
        <section className="crash-card">
          <p className="eyebrow">Renderer fault</p>
          <h1>Arayuz beklenmeyen bir hataya girdi.</h1>
          <p className="muted-copy wide">
            Uygulama kapaniyorsa bu ekran gorunmeden once native taraf hata vermis
            olabilir. Tekrar denemek icin sayfayi yenileyebilir veya log dosyasini
            kontrol edebilirsin.
          </p>

          <div className="crash-actions">
            <button
              className="primary-button"
              onClick={() => window.location.reload()}
              type="button"
            >
              Yeniden yukle
            </button>
          </div>

          <div className="crash-detail">
            <strong>{error.message}</strong>
            {detail ? <pre>{detail}</pre> : null}
          </div>
        </section>
      </main>
    )
  }
}
