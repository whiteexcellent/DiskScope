import type { DriveStatus, View } from '../types'
import { formatBytes, formatPercent } from '../utils/format'

interface SidebarProps {
  activeView: View
  drives: DriveStatus[]
  isScanning: boolean
  onChange: (view: View) => void
}

const NAV_ITEMS: Array<{ id: View; label: string; hint: string }> = [
  { id: 'home', label: 'Kontrol Merkezi', hint: 'Tarama hedefi ve genel durum' },
  { id: 'results', label: 'Tarama Sonuçları', hint: 'Hotspot klasörler ve büyük dosyalar' },
  { id: 'suggestions', label: 'Öneriler', hint: 'Güvenli temizlik adımları' },
  { id: 'history', label: 'Geçmiş', hint: 'Taramalar ve işlem kayıtları' },
  { id: 'settings', label: 'Ayarlar', hint: 'Tarama davranışı ve tercihleri' },
]

export function Sidebar({
  activeView,
  drives,
  isScanning,
  onChange,
}: SidebarProps) {
  return (
    <aside className="sidebar">
      <div className="brand-block">
        <div className="brand-mark">DS</div>
        <div>
          <p className="eyebrow">Yerel çalışan disk analizi</p>
          <h1>DiskScope</h1>
        </div>
      </div>

      <section className="sidebar-panel sidebar-status">
        <div className="panel-label-row">
          <span className="panel-label">Çalışma durumu</span>
          <span className="badge" data-tone={isScanning ? 'warning' : 'healthy'}>
            {isScanning ? 'Tarama aktif' : 'Hazır'}
          </span>
        </div>
        <p className="muted-copy">
          Tüm ekranlar aynı siyah ve mavi sistem içinde çalışır. Odak, hız ve netlik.
        </p>
      </section>

      <nav className="nav-list" aria-label="Ana menü">
        {NAV_ITEMS.map((item) => (
          <button
            key={item.id}
            className="nav-button"
            data-active={item.id === activeView}
            onClick={() => onChange(item.id)}
            type="button"
          >
            <span>{item.label}</span>
            <small>{item.hint}</small>
          </button>
        ))}
      </nav>

      <section className="sidebar-panel">
        <div className="panel-label-row">
          <span className="panel-label">Sürücü görünümü</span>
          <span className="muted-copy">Canlı özet</span>
        </div>

        <div className="drive-stack">
          {drives.map((drive) => {
            const share = drive.used / drive.total

            return (
              <article key={drive.id} className="drive-card">
                <div className="drive-heading">
                  <div>
                    <strong>
                      {drive.label} <span className="drive-mount">{drive.mount}</span>
                    </strong>
                    <p className="muted-copy">Son tarama: {drive.lastScan}</p>
                  </div>
                  <span className="badge" data-tone={drive.health}>
                    {formatPercent(share)}
                  </span>
                </div>

                <div className="progress-track compact">
                  <div className="progress-fill" style={{ width: `${share * 100}%` }} />
                </div>

                <div className="drive-meta">
                  <span>{formatBytes(drive.used)} kullanılıyor</span>
                  <span>Hotspot: {drive.primaryHotspot}</span>
                </div>
              </article>
            )
          })}
        </div>
      </section>
    </aside>
  )
}
