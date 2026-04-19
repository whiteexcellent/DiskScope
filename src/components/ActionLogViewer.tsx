import { useMemo, useState } from 'react'
import type { ActionLogEntry } from '../types'
import { formatBytes, formatDate, formatDisplayPath } from '../utils/format'

interface ActionLogViewerProps {
  logs: ActionLogEntry[]
  onRefresh: () => void
  sessionStartedAt: string
}

type StatusFilter = 'all' | 'success' | 'blocked' | 'failed'
type SummaryScope = 'all' | 'session' | 'window'

function isTrashRelated(log: ActionLogEntry) {
  return log.actionType === 'trash' || log.actionType === 'delete'
}

export function ActionLogViewer({
  logs,
  onRefresh,
  sessionStartedAt,
}: ActionLogViewerProps) {
  const [search, setSearch] = useState('')
  const [statusFilter, setStatusFilter] = useState<StatusFilter>('all')
  const [summaryScope, setSummaryScope] = useState<SummaryScope>('all')

  const filteredLogs = useMemo(() => {
    let result = logs

    if (statusFilter !== 'all') {
      result = result.filter((log) => {
        if (statusFilter === 'failed') return log.status === 'error'
        return log.status === statusFilter
      })
    }

    if (search.trim()) {
      const query = search.toLowerCase()
      result = result.filter((log) => {
        const targetMatch = log.targetPath.toLowerCase().includes(query)
        const messageMatch = log.message?.toLowerCase().includes(query)
        const typeMatch = log.actionType.toLowerCase().includes(query)
        return targetMatch || messageMatch || typeMatch
      })
    }

    return result
  }, [logs, search, statusFilter])

  const summaryLogs = useMemo(() => {
    if (summaryScope === 'session') {
      const sessionStart = new Date(sessionStartedAt).getTime()
      return filteredLogs.filter((log) => {
        const executedAt = new Date(log.executedAt).getTime()
        return Number.isFinite(executedAt) && executedAt >= sessionStart
      })
    }

    if (summaryScope === 'window') {
      return filteredLogs.slice(0, 100)
    }

    return filteredLogs
  }, [filteredLogs, sessionStartedAt, summaryScope])

  const summary = useMemo(() => {
    const totalCleanedItems = summaryLogs.filter(
      (log) => isTrashRelated(log) && log.status === 'success',
    ).length
    const estimatedFreedBytes = summaryLogs.reduce((sum, log) => {
      if (!isTrashRelated(log) || log.status !== 'success') {
        return sum
      }
      return sum + (log.sizeBytes ?? 0)
    }, 0)
    const blockedAttempts = summaryLogs.filter((log) => log.status === 'blocked').length
    const failedAttempts = summaryLogs.filter((log) => log.status === 'error').length

    return {
      blockedAttempts,
      estimatedFreedBytes,
      failedAttempts,
      totalCleanedItems,
      totalRows: summaryLogs.length,
    }
  }, [summaryLogs])

  const copyToClipboard = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text)
    } catch {
      // noop
    }
  }

  return (
    <article className="panel action-log-panel">
      <div className="section-heading section-heading--tight">
        <div>
          <p className="eyebrow">İşlem geçmişi</p>
          <h2>Temizlik ve engel kayıtları</h2>
          <p className="muted-copy">
            Fiziksel dosya işlemleri, koruma blokları ve tahmini boşaltılan alan burada tutulur.
          </p>
        </div>
        <button className="ghost-button" onClick={onRefresh} type="button">
          Yenile
        </button>
      </div>

      <div className="summary-strip summary-strip--four">
        <article className="summary-card">
          <span className="meta-label">Temizlenen öğe</span>
          <strong>{summary.totalCleanedItems.toLocaleString('tr-TR')}</strong>
          <p>Başarılı çöp işlemleri</p>
        </article>
        <article className="summary-card">
          <span className="meta-label">Tahmini kazanım</span>
          <strong>{formatBytes(summary.estimatedFreedBytes)}</strong>
          <p>Boyutu bilinen başarılı kayıtlar</p>
        </article>
        <article className="summary-card">
          <span className="meta-label">Engellenen</span>
          <strong>{summary.blockedAttempts.toLocaleString('tr-TR')}</strong>
          <p>Koruma veya guard nedeniyle durduruldu</p>
        </article>
        <article className="summary-card">
          <span className="meta-label">Hata</span>
          <strong>{summary.failedAttempts.toLocaleString('tr-TR')}</strong>
          <p>{summary.totalRows.toLocaleString('tr-TR')} kayıt içinden</p>
        </article>
      </div>

      <div className="action-log-toolbar">
        <div className="action-log-filters">
          <input
            type="text"
            className="search-input"
            placeholder="Yol, mesaj veya işlem tipinde ara"
            value={search}
            onChange={(event) => setSearch(event.target.value)}
          />
          <select
            value={statusFilter}
            onChange={(event) => setStatusFilter(event.target.value as StatusFilter)}
            className="action-log-select"
          >
            <option value="all">Tümü</option>
            <option value="success">Sadece başarılı</option>
            <option value="blocked">Engellenen</option>
            <option value="failed">Hatalı</option>
          </select>
        </div>

        <div className="segmented" role="tablist" aria-label="Özet kapsamı">
          <button
            type="button"
            data-active={summaryScope === 'all'}
            onClick={() => setSummaryScope('all')}
          >
            Tüm zamanlar
          </button>
          <button
            type="button"
            data-active={summaryScope === 'session'}
            onClick={() => setSummaryScope('session')}
          >
            Bu oturum
          </button>
          <button
            type="button"
            data-active={summaryScope === 'window'}
            onClick={() => setSummaryScope('window')}
          >
            Yüklü pencere
          </button>
        </div>
      </div>

      {logs.length === 0 ? (
        <div className="empty-state">
          <p>Henüz işlem kaydı yok.</p>
          <span>Silme veya konum açma işlemleri burada listelenecek.</span>
        </div>
      ) : filteredLogs.length === 0 ? (
        <div className="empty-state">
          <p>Aramayla eşleşen kayıt bulunamadı.</p>
          <button
            className="ghost-button"
            onClick={() => {
              setSearch('')
              setStatusFilter('all')
              setSummaryScope('all')
            }}
            type="button"
          >
            Filtreleri temizle
          </button>
        </div>
      ) : (
        <div className="action-log-list">
          {filteredLogs.map((log) => (
            <div key={log.id} className="action-log-item">
              <div className="action-log-item__head">
                <div className="action-log-item__meta">
                  <span
                    className="badge"
                    data-tone={
                      log.status === 'success'
                        ? 'healthy'
                        : log.status === 'blocked'
                          ? 'warning'
                          : 'critical'
                    }
                  >
                    {log.status === 'success'
                      ? 'Başarılı'
                      : log.status === 'blocked'
                        ? 'Engellendi'
                        : 'Hata'}
                  </span>
                  <span className="action-log-item__type">{log.actionType}</span>
                  <span className="action-log-item__date">{formatDate(log.executedAt)}</span>
                  {isTrashRelated(log) && log.sizeBytes != null ? (
                    <span className="badge" data-tone="review">
                      {formatBytes(log.sizeBytes)}
                    </span>
                  ) : null}
                </div>

                <div className="action-log-item__actions">
                  <button
                    className="ghost-button ghost-button--small"
                    onClick={() => setSearch(log.targetPath)}
                    type="button"
                  >
                    Filtrele
                  </button>
                  <button
                    className="ghost-button ghost-button--small"
                    onClick={() => copyToClipboard(log.targetPath)}
                    type="button"
                  >
                    Kopyala
                  </button>
                </div>
              </div>

              <div className="action-log-item__path">{formatDisplayPath(log.targetPath)}</div>

              {log.message ? <div className="action-log-item__message">{log.message}</div> : null}
            </div>
          ))}
        </div>
      )}
    </article>
  )
}
