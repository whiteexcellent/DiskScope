import { startTransition, useDeferredValue, useEffect, useEffectEvent, useState } from 'react'
import { ActionLogViewer } from './components/ActionLogViewer'
import { ConfirmDialog } from './components/ConfirmDialog'
import { FolderTree } from './components/FolderTree'
import { LargeFilesTable } from './components/LargeFilesTable'
import { Sidebar } from './components/Sidebar'
import { SuggestionCard } from './components/SuggestionCard'
import { Toast } from './components/Toast'
import { mockBootstrap, mockScanResult, quickActions } from './data/mock-data'
import {
  bootstrapNative,
  checkPathGuard,
  fetchActionLogs,
  isTauriEnvironment,
  listenToScanProgress,
  pickNativeDirectory,
  refreshNativeHistory,
  revealPath,
  revealPaths,
  runNativeScan,
  trashPath,
  trashPaths,
} from './lib/tauri'
import type {
  ActionGuardLevel,
  ActionLogEntry,
  ScanMode,
  ScanProgressPayload,
  ScanResult,
  ScanTarget,
  ToastMessage,
  View,
} from './types'
import { reconcileScanResult } from './utils/reconcile'
import { formatBytes, formatDate, formatDelta, formatDisplayPath, formatPercent } from './utils/format'

function createCustomTarget(path: string): ScanTarget {
  const displayPath = formatDisplayPath(path)
  const segments = displayPath.split(/[/\\]/).filter(Boolean)
  const tail = segments.at(-1)
  const isDrive = displayPath.length <= 3 && displayPath.includes(':')

  return {
    id: `custom-${path.toLocaleLowerCase('tr-TR')}`,
    label: isDrive ? `${displayPath.slice(0, 1)} sürücüsü` : tail || displayPath,
    path: displayPath,
    scope: isDrive ? 'Sürücü' : 'Klasör',
    quickEstimate: 'Hedefe göre değişir',
    deepEstimate: 'Hedefe göre değişir',
    summary: 'Kullanıcı tarafından seçilen özel tarama hedefi.',
    targetFiles: null,
    targetFolders: null,
    totalSize: null,
  }
}

function App() {
  const tauri = isTauriEnvironment()
  const [activeView, setActiveView] = useState<View>('home')
  const [scanMode, setScanMode] = useState<ScanMode>('quick')
  const [selectedTargetId, setSelectedTargetId] = useState(
    mockBootstrap.defaultTargets[0]?.id ?? '',
  )
  const [query, setQuery] = useState('')
  const [minimumSize, setMinimumSize] = useState(500 * 1024 ** 2)
  const [isScanning, setIsScanning] = useState(false)
  const [progressState, setProgressState] = useState<ScanProgressPayload | null>(null)
  const [drives, setDrives] = useState(mockBootstrap.drives)
  const [availableTargets, setAvailableTargets] = useState(mockBootstrap.defaultTargets)
  const [historyEntries, setHistoryEntries] = useState(mockBootstrap.history)
  const [currentScan, setCurrentScan] = useState<ScanResult | null>(
    tauri ? null : mockBootstrap.lastScan,
  )
  const [errorMessage, setErrorMessage] = useState<string | null>(null)
  const [toasts, setToasts] = useState<ToastMessage[]>([])
  const [dialogState, setDialogState] = useState<{
    isOpen: boolean
    title: string
    message: string
    guardLevel: ActionGuardLevel
    targetPath: string
  }>({
    isOpen: false,
    title: '',
    message: '',
    guardLevel: 'allowed',
    targetPath: '',
  })
  const [batchPathsBuffer, setBatchPathsBuffer] = useState<{
    paths: string[]
    clearSelection: () => void
  } | null>(null)
  const [isStale, setIsStale] = useState(false)
  const [actionLogs, setActionLogs] = useState<ActionLogEntry[]>([])
  const [sessionStartedAt] = useState(() => new Date().toISOString())

  const deferredQuery = useDeferredValue(query)
  const selectedTarget =
    availableTargets.find((target) => target.id === selectedTargetId) ??
    currentScan?.target ??
    mockBootstrap.defaultTargets[0]
  const displayResult = currentScan ?? (tauri ? null : mockScanResult)
  const homeMetrics =
    displayResult?.summaryMetrics ?? [
      {
        label: 'Taranan boyut',
        value: 0,
        note: 'İlk taramadan sonra gerçek ölçüm burada görünür.',
      },
      {
        label: 'Toplam dosya',
        value: 0,
        note: 'Henüz kayıtlı tarama yok.',
      },
      {
        label: 'Tahmini kazanım',
        value: 0,
        note: 'Öneriler ilk tarama sonrasında hesaplanır.',
      },
    ]

  const filteredFiles = (displayResult?.largeFiles ?? []).filter((file) => {
    if (file.size < minimumSize) {
      return false
    }

    const needle = deferredQuery.trim().toLocaleLowerCase('tr-TR')
    if (!needle) {
      return true
    }

    const haystack = `${file.name} ${file.path} ${file.category}`.toLocaleLowerCase('tr-TR')
    return haystack.includes(needle)
  })

  const applyBootstrap = useEffectEvent((payload: typeof mockBootstrap) => {
    setDrives(payload.drives)
    setAvailableTargets(payload.defaultTargets)
    setHistoryEntries(payload.history)
    setCurrentScan(payload.lastScan)

    if (payload.defaultTargets[0]) {
      setSelectedTargetId((current) =>
        payload.defaultTargets.some((target) => target.id === current)
          ? current
          : payload.defaultTargets[0].id,
      )
    }
  })

  useEffect(() => {
    if (!tauri) {
      return
    }

    let mounted = true

    void (async () => {
      try {
        const payload = await bootstrapNative()
        if (!mounted) {
          return
        }
        applyBootstrap(payload)
      } catch (error) {
        if (!mounted) {
          return
        }
        setErrorMessage(error instanceof Error ? error.message : String(error))
      }
    })()

    return () => {
      mounted = false
    }
  }, [tauri])

  useEffect(() => {
    if (tauri || !isScanning) {
      return
    }

    let progress = 4
    const intervalId = window.setInterval(() => {
      progress = Math.min(progress + (scanMode === 'quick' ? 13 : 8), 100)
      setProgressState({
        path: selectedTarget?.path ?? '',
        scanMode,
        scannedFiles: Math.round((selectedTarget?.targetFiles ?? 150000) * (progress / 100)),
        scannedFolders: Math.round((selectedTarget?.targetFolders ?? 18000) * (progress / 100)),
        bytesDiscovered: Math.round((displayResult?.totalSize ?? 300 * 1024 ** 3) * (progress / 100)),
        progress: progress / 100,
        currentPath: selectedTarget?.path ?? '',
        inaccessibleCount: displayResult?.inaccessibleCount ?? 0,
        elapsedMs: Math.round((progress / 100) * 62000),
      })

      if (progress >= 100) {
        window.clearInterval(intervalId)
        setCurrentScan(mockScanResult)
        setHistoryEntries(mockBootstrap.history)
        setIsScanning(false)
        startTransition(() => setActiveView('results'))
      }
    }, 360)

    return () => window.clearInterval(intervalId)
  }, [displayResult?.inaccessibleCount, displayResult?.totalSize, isScanning, scanMode, selectedTarget, tauri])

  const loadLogs = async () => {
    try {
      const logs = await fetchActionLogs(1000)
      setActionLogs(logs)
    } catch {
      // noop
    }
  }

  useEffect(() => {
    if (activeView !== 'history') {
      return
    }

    const timeoutId = window.setTimeout(() => {
      void loadLogs()
    }, 0)

    return () => window.clearTimeout(timeoutId)
  }, [activeView])

  const showToast = (toast: Omit<ToastMessage, 'id'>) => {
    const id = crypto.randomUUID()
    setToasts((current) => [...current, { ...toast, id }])
    setTimeout(() => {
      setToasts((current) => current.filter((item) => item.id !== id))
    }, 4000)
  }

  const handlePickFolder = async () => {
    if (!tauri) return

    setErrorMessage(null)

    try {
      const pickedPath = await pickNativeDirectory()
      if (!pickedPath) {
        return
      }

      const customTarget = createCustomTarget(pickedPath)
      setAvailableTargets((current) => {
        const exists = current.some((target) => target.path === customTarget.path)
        return exists ? current : [customTarget, ...current]
      })
      setSelectedTargetId(customTarget.id)
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error))
    }
  }

  const handleStartScan = async () => {
    if (isScanning) {
      setErrorMessage('Zaten devam eden bir tarama var. Mevcut tarama bitmeden yeniden başlatılamaz.')
      return
    }

    if (!selectedTarget?.path) {
      setErrorMessage('Geçerli bir tarama hedefi bulunamadı.')
      return
    }

    setErrorMessage(null)
    setProgressState({
      path: selectedTarget.path,
      scanMode,
      scannedFiles: 0,
      scannedFolders: 0,
      bytesDiscovered: 0,
      progress: 0.02,
      currentPath: selectedTarget.path,
      inaccessibleCount: 0,
      elapsedMs: 0,
    })
    setIsScanning(true)

    if (!tauri) {
      return
    }

    const unlisten = await listenToScanProgress((payload) => {
      setProgressState(payload)
    })

    try {
      const result = await runNativeScan(selectedTarget.path, scanMode)
      setCurrentScan(result)
      setIsStale(false)
      setHistoryEntries(await refreshNativeHistory())
      setAvailableTargets((current) =>
        current.map((target) =>
          target.path === result.target.path ? { ...target, ...result.target } : target,
        ),
      )
      startTransition(() => setActiveView('results'))
    } catch (error) {
      setErrorMessage(error instanceof Error ? error.message : String(error))
    } finally {
      unlisten()
      setIsScanning(false)
    }
  }

  const handleReveal = async (path: string) => {
    if (!tauri) {
      showToast({
        type: 'info',
        title: 'Web modu',
        detail: 'Yerel dosya işlemleri sadece masaüstü sürümünde çalışır.',
      })
      return
    }

    try {
      const result = await revealPath(path)
      void loadLogs()
      if (result.success) {
        showToast({ type: 'success', title: result.message })
      } else {
        showToast({ type: 'error', title: 'Açılamadı', detail: result.message })
      }
    } catch (error) {
      showToast({ type: 'error', title: 'Hata', detail: String(error) })
    }
  }

  const handleBatchReveal = async (paths: string[]) => {
    if (!tauri) {
      showToast({
        type: 'info',
        title: 'Web modu',
        detail: 'Toplu işlemler web modunda çalışmaz.',
      })
      return
    }

    if (paths.length > 5) {
      showToast({
        type: 'warning',
        title: 'Limit aşıldı',
        detail: 'Aynı anda en fazla 5 konum açılabilir.',
      })
      return
    }

    try {
      const result = await revealPaths(paths)
      void loadLogs()
      showToast({
        type: result.totalFailed > 0 ? 'warning' : 'success',
        title: 'Konumlar açıldı',
        detail: `${result.totalSucceeded} başarılı, ${result.totalFailed} başarısız.`,
      })
    } catch (error) {
      showToast({ type: 'error', title: 'Hata', detail: String(error) })
    }
  }

  const handleTrashRequest = async (path: string) => {
    if (!tauri) {
      showToast({
        type: 'info',
        title: 'Web modu',
        detail: 'Yerel silme işlemleri sadece masaüstü sürümünde çalışır.',
      })
      return
    }

    try {
      const result = await checkPathGuard(path)
      void loadLogs()
      if (result.guardLevel === 'blocked') {
        showToast({ type: 'error', title: 'İşlem engellendi', detail: result.message })
        return
      }

      setDialogState({
        isOpen: true,
        title: 'Öğeyi çöpe taşı?',
        message: result.message,
        guardLevel: result.guardLevel,
        targetPath: path,
      })
    } catch (error) {
      showToast({ type: 'error', title: 'Hata', detail: String(error) })
    }
  }

  const handleBatchTrashRequest = async (paths: string[], clearSelection: () => void) => {
    if (!tauri) {
      showToast({
        type: 'info',
        title: 'Web modu',
        detail: 'Toplu işlemler sadece masaüstü sürümünde çalışır.',
      })
      return
    }

    if (paths.length === 0) return

    setBatchPathsBuffer({ paths, clearSelection })
    setDialogState({
      isOpen: true,
      title: 'Seçili öğeler çöpe taşınsın mı?',
      message: `Seçili ${paths.length} öğe geri dönüşüm kutusuna taşınacak. Sistem tarafından korunan dosyalar otomatik olarak atlanır.`,
      guardLevel: 'warning',
      targetPath: 'batch',
    })
  }

  const performTrash = async () => {
    const isBatch = dialogState.targetPath === 'batch'
    const path = dialogState.targetPath
    const batchBuffer = batchPathsBuffer

    setDialogState((state) => ({ ...state, isOpen: false }))
    setBatchPathsBuffer(null)

    if (isBatch && batchBuffer) {
      try {
        const result = await trashPaths(batchBuffer.paths)
        void loadLogs()
        if (result.totalSucceeded > 0) {
          batchBuffer.clearSelection()

          const trashedPaths = new Set<string>()
          let freedBytes = 0
          for (const item of result.itemResults) {
            if (item.success) {
              trashedPaths.add(item.path)
              freedBytes += item.spaceFreedEstimate || 0
            }
          }

          setCurrentScan((previous) =>
            previous ? reconcileScanResult(previous, trashedPaths, freedBytes) : previous,
          )
          setIsStale(true)
        }

        showToast({
          type: result.totalFailed > 0 || result.totalBlocked > 0 ? 'warning' : 'success',
          title: 'Toplu işlem tamamlandı',
          detail: `${result.totalSucceeded} başarılı, ${result.totalBlocked} korunan, ${result.totalFailed} hatalı.`,
        })
      } catch (error) {
        showToast({ type: 'error', title: 'Hata', detail: String(error) })
      }
      return
    }

    if (!path) return

    try {
      const result = await trashPath(path)
      void loadLogs()
      if (result.success) {
        showToast({ type: 'success', title: result.message })
        setCurrentScan((previous) =>
          previous
            ? reconcileScanResult(previous, new Set([path]), result.spaceFreedEstimate || 0)
            : previous,
        )
        setIsStale(true)
      } else {
        showToast({ type: 'error', title: 'Silinemedi', detail: result.message })
      }
    } catch (error) {
      showToast({ type: 'error', title: 'Hata', detail: String(error) })
    }
  }

  const totalCleanable = displayResult?.totalCleanable ?? 0
  const pageTitle =
    activeView === 'home'
      ? 'Tarama başlat, alanı kimin doldurduğunu hemen gör'
      : activeView === 'results'
        ? 'Sonuçlar: klasörler, türler ve büyük dosyalar tek ekranda'
        : activeView === 'suggestions'
          ? 'Öneriler: güvenli temizlik adayları ve nedenleri'
        : activeView === 'history'
          ? 'Geçmiş: tarama büyümesi ve işlem kayıtları'
          : 'Ayarlar: ürün davranışı ve varsayılanlar'

  return (
    <div className="shell">
      <Sidebar
        activeView={activeView}
        drives={drives}
        isScanning={isScanning}
        onChange={(view) => startTransition(() => setActiveView(view))}
      />

      <main className={`workspace workspace--${activeView}`}>
        <header className="topbar panel">
          <div className="topbar-copy">
            <p className="eyebrow">DiskScope masaüstü arayüzü</p>
            <h2 className="page-title">{pageTitle}</h2>
            <p className="muted-copy wide">
              Siyah ve mavi palet, düşük görsel gürültü ve ekran bazlı yerleşim ile yeniden
              düzenlendi. Hedef, kullanıcıyı veri altında boğmadan doğru yere yönlendirmek.
            </p>
            {errorMessage ? <p className="error-banner">{errorMessage}</p> : null}
            {isStale && activeView !== 'home' ? (
              <div className="stale-banner">
                <div className="stale-banner__copy">
                  <span className="badge" data-tone="warning">
                    Yeniden tarama önerilir
                  </span>
                  <p>
                    Temizlik sonrası listeler güncellendi. Grafikler ve tür dağılımı için yeni
                    tarama en doğru sonucu verir.
                  </p>
                </div>
                <button
                  className="ghost-button"
                  disabled={isScanning}
                  onClick={handleStartScan}
                  type="button"
                >
                  Yeniden Tara
                </button>
              </div>
            ) : null}
          </div>

          <div className="topbar-meta">
            <div className="summary-card">
              <span className="meta-label">Seçili hedef</span>
              <strong>{selectedTarget?.label ?? 'Hedef yok'}</strong>
              <p>
                {selectedTarget?.path
                  ? formatDisplayPath(selectedTarget.path)
                  : 'Önce bir sürücü veya klasör seç.'}
              </p>
            </div>
            <div className="summary-card">
              <span className="meta-label">Tarama modu</span>
              <strong>{scanMode === 'quick' ? 'Hızlı tarama' : 'Tam tarama'}</strong>
              <p>
                {scanMode === 'quick'
                  ? 'İlk resmi birkaç saniyede üretir.'
                  : 'Daha derin ve daha yavaş analiz yapar.'}
              </p>
            </div>
            <div className="summary-card">
              <span className="meta-label">Tahmini kazanım</span>
              <strong>{formatBytes(totalCleanable)}</strong>
              <p>Öneri motorunun şu an görebildiği potansiyel alan.</p>
            </div>
          </div>
        </header>

        {isScanning && progressState ? (
          <section className="panel scan-panel">
            <div className="scan-row">
              <div>
                <p className="eyebrow">Tarama sürüyor</p>
                <h3>
                  {progressState.scanMode === 'quick' ? 'Hızlı tarama' : 'Tam tarama'}{' '}
                  {progressState.path}
                </h3>
              </div>
              <span className="badge" data-tone="review">
                {formatPercent(progressState.progress)}
              </span>
            </div>
            <div className="progress-track">
              <div
                className="progress-fill"
                style={{ width: `${progressState.progress * 100}%` }}
              />
            </div>
            <div className="scan-stats">
              <span>{progressState.scannedFiles.toLocaleString('tr-TR')} dosya tarandı</span>
              <span>{progressState.scannedFolders.toLocaleString('tr-TR')} klasör işlendi</span>
              <span>{Math.round(progressState.elapsedMs / 1000)} sn geçti</span>
              <span>{formatBytes(progressState.bytesDiscovered)} keşfedildi</span>
              <span>{progressState.inaccessibleCount.toLocaleString('tr-TR')} klasör atlandı</span>
            </div>
          </section>
        ) : null}

        {activeView === 'home' ? (
          <>
            <section className="panel hero-panel">
              <div className="hero-copy">
                <div>
                  <p className="eyebrow">Başlangıç akışı</p>
                  <h3>Önce hedefi seç, sonra en yoğun alanı tek bakışta gör</h3>
                </div>
                <p className="muted-copy">
                  Ana ekranı yönlendirme odaklı tuttum. Kullanıcı burada sadece tarama modunu
                  seçer, hedefi doğrular ve taramayı başlatır.
                </p>
                <div className="toggle-row">
                  <div className="toggle-group">
                    <span className="meta-label">Tarama modu</span>
                    <div className="segmented">
                      <button
                        type="button"
                        data-active={scanMode === 'quick'}
                        disabled={isScanning}
                        onClick={() => setScanMode('quick')}
                      >
                        Hızlı
                      </button>
                      <button
                        type="button"
                        data-active={scanMode === 'full'}
                        disabled={isScanning}
                        onClick={() => setScanMode('full')}
                      >
                        Tam
                      </button>
                    </div>
                  </div>

                  <div className="cta-row">
                    {tauri ? (
                      <button
                        className="ghost-button"
                        disabled={isScanning}
                        onClick={handlePickFolder}
                        type="button"
                      >
                        Klasör Seç
                      </button>
                    ) : null}
                    <button
                      className="primary-button"
                      disabled={isScanning}
                      onClick={() => void handleStartScan()}
                      type="button"
                    >
                      Diski Tara
                    </button>
                  </div>
                </div>
              </div>

              <div className="hero-side">
                <div className="summary-strip">
                  {homeMetrics.map((metric) => (
                    <article key={metric.label} className="summary-card">
                      <span className="meta-label">{metric.label}</span>
                      <strong>
                        {metric.label === 'Toplam dosya'
                          ? metric.value.toLocaleString('tr-TR')
                          : formatBytes(metric.value)}
                      </strong>
                      <p>{metric.note}</p>
                    </article>
                  ))}
                </div>
              </div>
            </section>

            <section className="grid-two">
              <article className="panel">
                <div className="section-heading">
                  <div>
                    <p className="eyebrow">Tarama hedefleri</p>
                    <h2>Öncelikli başlangıç konumları</h2>
                  </div>
                  <p className="muted-copy">
                    Yerel bootstrap ile sürücü kökleri ve sık kullanılan klasörler burada toplanır.
                  </p>
                </div>

                <div className="target-list">
                  {availableTargets.map((target) => (
                    <button
                      key={target.id}
                      className="target-card"
                      data-active={target.id === selectedTargetId}
                      onClick={() => setSelectedTargetId(target.id)}
                      type="button"
                    >
                      <div className="target-head">
                        <strong>{target.label}</strong>
                        <span>{target.scope}</span>
                      </div>
                      <code>{formatDisplayPath(target.path)}</code>
                      <p>{target.summary}</p>
                      <div className="target-meta">
                        <span>Hızlı: {target.quickEstimate}</span>
                        <span>Tam: {target.deepEstimate}</span>
                        <span>
                          {target.totalSize ? formatBytes(target.totalSize) : 'Henüz ölçülmedi'}
                        </span>
                      </div>
                    </button>
                  ))}
                </div>
              </article>

              <article className="panel">
                <div className="section-heading">
                  <div>
                    <p className="eyebrow">Hızlı yollar</p>
                    <h2>İlk alan kazanımı için kısa başlangıçlar</h2>
                  </div>
                  <p className="muted-copy">
                    Bu bölüm karar desteği için var; otomatik silme yerine yönlendirme sunar.
                  </p>
                </div>

                <div className="action-stack">
                  {quickActions.map((action) => (
                    <article key={action.id} className="action-card">
                      <div>
                        <strong>{action.label}</strong>
                        <p>{action.description}</p>
                      </div>
                      <span>{action.suggestion}</span>
                    </article>
                  ))}
                </div>
              </article>
            </section>
          </>
        ) : null}

        {activeView === 'results' ? (
          displayResult ? (
            <>
              <section className="results-intro">
                <article className="summary-card">
                  <span className="meta-label">Toplam boyut</span>
                  <strong>{formatBytes(displayResult.totalSize)}</strong>
                  <p>{displayResult.totalFiles.toLocaleString('tr-TR')} dosya tarandı.</p>
                </article>
                <article className="summary-card">
                  <span className="meta-label">Toplam klasör</span>
                  <strong>{displayResult.totalFolders.toLocaleString('tr-TR')}</strong>
                  <p>{displayResult.inaccessibleCount.toLocaleString('tr-TR')} konum atlandı.</p>
                </article>
                <article className="summary-card">
                  <span className="meta-label">Tahmini temizlenebilir</span>
                  <strong>{formatBytes(displayResult.totalCleanable)}</strong>
                  <p>Öneri motorunun şu an doğruladığı alan.</p>
                </article>
              </section>

              <section className="grid-two">
                <article className="panel treemap-panel">
                  <div className="section-heading">
                    <div>
                      <p className="eyebrow">Hotspot görünümü</p>
                      <h2>
                        En çok alan kaplayan klasörler
                        {isStale ? <span className="inline-note"> Veriler kısmen eski olabilir</span> : null}
                      </h2>
                    </div>
                    <p className="muted-copy">
                      Treemap alanı, en baskın klasörleri boyut etkisine göre sıralar.
                    </p>
                  </div>

                  <div className="treemap-grid">
                    {displayResult.hotspotFolders.map((folder) => (
                      <article
                        key={folder.id}
                        className="treemap-tile"
                        style={{ flex: `${Math.max(folder.share * 100, 12)} 1 0%` }}
                      >
                        <span className="meta-label">{formatPercent(folder.share)}</span>
                        <strong>{folder.name}</strong>
                        <span>{formatBytes(folder.size)}</span>
                        <small>{folder.note}</small>
                      </article>
                    ))}
                  </div>
                </article>

                <article className="panel">
                  <div className="section-heading">
                    <div>
                      <p className="eyebrow">Tür dağılımı</p>
                      <h2>Alan hangi içerik sınıfında birikiyor?</h2>
                    </div>
                    <p className="muted-copy">
                      Tüm kategori çizgileri aynı mavi sistem içinde, yoğunluk farkı ile gösterilir.
                    </p>
                  </div>

                  <div className="type-list">
                    {displayResult.fileTypeSlices.map((slice) => (
                      <article key={slice.label} className="type-row">
                        <div className="type-copy">
                          <strong>{slice.label}</strong>
                          <span>{formatBytes(slice.size)}</span>
                        </div>
                        <div className="type-bar">
                          <div
                            className="type-fill"
                            data-tone={slice.tone}
                            style={{ width: `${slice.share * 100}%` }}
                          />
                        </div>
                        <span className="type-share">{formatPercent(slice.share)}</span>
                      </article>
                    ))}
                  </div>
                </article>
              </section>

              <FolderTree nodes={displayResult.folderNodes} />

              <LargeFilesTable
                files={filteredFiles}
                minimumSize={minimumSize}
                onMinimumSizeChange={setMinimumSize}
                onQueryChange={setQuery}
                query={query}
                onReveal={handleReveal}
                onTrash={handleTrashRequest}
                onBatchReveal={handleBatchReveal}
                onBatchTrash={handleBatchTrashRequest}
              />
            </>
          ) : (
            <section className="panel empty-panel">
              <p className="eyebrow">Henüz sonuç yok</p>
              <h3>İlk taramadan sonra hotspotlar, tür dağılımı ve büyük dosyalar burada görünür.</h3>
            </section>
          )
        ) : null}

        {activeView === 'suggestions' ? (
          displayResult ? (
            <section className="grid-two suggestions-layout">
              <div className="suggestion-list">
                {displayResult.suggestions.map((item) => (
                  <SuggestionCard key={item.id} item={item} onReveal={handleReveal} />
                ))}
              </div>

              <aside className="panel guidance-panel">
                <p className="eyebrow">Öneri modeli</p>
                <h2>Neden açıklama odaklı ilerliyor?</h2>
                <ul className="guidance-list">
                  <li>Her öneri neden üretildiğini açıkça yazar.</li>
                  <li>Sistem klasörleri görünür kalır ama varsayılan aksiyon üretilmez.</li>
                  <li>Kullanıcı onayı olmadan temizlik işlemi başlatılmaz.</li>
                  <li>Yerel çalışma modeli, gizlilik ve güven için temel tercih olarak korunur.</li>
                </ul>
              </aside>
            </section>
          ) : null
        ) : null}

        {activeView === 'history' ? (
          <section className="grid-two grid-two--history">
            <article className="panel">
              <div className="section-heading">
                <div>
                  <p className="eyebrow">Tarama geçmişi</p>
                  <h2>Önceki taramalar</h2>
                </div>
                <p className="muted-copy">
                  Aynı hedefteki büyüme trendi, sorunun ne zaman başladığını hızlıca gösterir.
                </p>
              </div>

              <div className="history-list">
                {historyEntries.map((entry) => (
                  <article key={entry.id} className="history-row">
                    <div>
                      <strong>{formatDisplayPath(entry.target)}</strong>
                      <p>{entry.note}</p>
                    </div>
                    <div className="history-metrics">
                      <span>{formatDate(entry.scannedAt)}</span>
                      <span>{formatBytes(entry.totalSize)}</span>
                      <span>{formatBytes(entry.cleanableSize)} temizlenebilir</span>
                      <span
                        className="badge"
                        data-tone={entry.deltaFromPrevious > 0 ? 'warning' : 'healthy'}
                      >
                        {formatDelta(entry.deltaFromPrevious)}
                      </span>
                    </div>
                  </article>
                ))}
              </div>
            </article>

            <article className="panel">
              <p className="eyebrow">Trend özeti</p>
              <h2>Bu hafta alan neden arttı?</h2>
              <div className="summary-strip summary-strip--stacked">
                {historyEntries.slice(0, 3).map((entry) => (
                  <article key={entry.id} className="summary-card">
                    <span className="meta-label">{formatDisplayPath(entry.target)}</span>
                    <strong>{formatDelta(entry.deltaFromPrevious)}</strong>
                    <p>{entry.note}</p>
                  </article>
                ))}
              </div>
            </article>

            <div className="history-full">
              <ActionLogViewer
                logs={actionLogs}
                onRefresh={loadLogs}
                sessionStartedAt={sessionStartedAt}
              />
            </div>
          </section>
        ) : null}

        {activeView === 'settings' ? (
          <section className="grid-two settings-layout">
            <article className="panel">
              <div className="section-heading">
                <div>
                  <p className="eyebrow">Ürün tercihleri</p>
                  <h2>Mevcut MVP ayar yüzeyi</h2>
                </div>
                <p className="muted-copy">
                  Ayarlar bilinçli olarak dar tutuldu. Öncelik, hızlı tarama ve güvenli karar akışı.
                </p>
              </div>

              <div className="settings-list">
                <div className="setting-row">
                  <div>
                    <strong>Varsayılan tarama modu</strong>
                    <p>İlk açılışta hızlı tarama önerilir.</p>
                  </div>
                  <span className="badge" data-tone="healthy">
                    Hızlı
                  </span>
                </div>
                <div className="setting-row">
                  <div>
                    <strong>Minimum büyük dosya eşiği</strong>
                    <p>Varsayılan filtre gereksiz gürültüyü azaltır.</p>
                  </div>
                  <span className="badge" data-tone="review">
                    500 MB
                  </span>
                </div>
                <div className="setting-row">
                  <div>
                    <strong>Sistem klasörlerini dahil et</strong>
                    <p>Görünür kalır ama otomatik öneri üretilmez.</p>
                  </div>
                  <span className="badge" data-tone="system">
                    Koruma açık
                  </span>
                </div>
                <div className="setting-row">
                  <div>
                    <strong>Geçmiş saklama süresi</strong>
                    <p>SQLite içinde son 90 günlük snapshot tutulur.</p>
                  </div>
                  <span className="badge" data-tone="healthy">
                    90 gün
                  </span>
                </div>
              </div>
            </article>

            <article className="panel">
              <p className="eyebrow">Çalışma modu</p>
              <h2>{tauri ? 'Native desktop etkin' : 'Web prototip modu'}</h2>
              <div className="guidance-cards">
                <div className="summary-card">
                  <span className="meta-label">Frontend</span>
                  <strong>React arayüzü hazır</strong>
                  <p>Sonuç ekranları, filtreler ve işlem akışları aynı tasarım sistemiyle çalışıyor.</p>
                </div>
                <div className="summary-card">
                  <span className="meta-label">Backend</span>
                  <strong>Rust + SQLite</strong>
                  <p>Tarama motoru, history ve action log katmanı Tauri üzerinden bağlanıyor.</p>
                </div>
                <div className="summary-card">
                  <span className="meta-label">Build hedefi</span>
                  <strong>Windows masaüstü</strong>
                  <p><code>npm run tauri:build</code> ile paket üretimi yapılır.</p>
                </div>
              </div>
            </article>
          </section>
        ) : null}
      </main>

      <Toast toasts={toasts} />
      <ConfirmDialog
        isOpen={dialogState.isOpen}
        title={dialogState.title}
        message={dialogState.message}
        guardLevel={dialogState.guardLevel}
        onConfirm={performTrash}
        onCancel={() => setDialogState((state) => ({ ...state, isOpen: false }))}
        confirmLabel="Çöpe Taşı"
      />
    </div>
  )
}

export default App
