const BYTE_UNITS = ['B', 'KB', 'MB', 'GB', 'TB']

export function formatBytes(value: number, fractionDigits = 1) {
  if (value <= 0) {
    return '0 B'
  }

  const exponent = Math.min(
    Math.floor(Math.log(value) / Math.log(1024)),
    BYTE_UNITS.length - 1,
  )
  const scaled = value / 1024 ** exponent

  return `${scaled.toFixed(exponent === 0 ? 0 : fractionDigits)} ${BYTE_UNITS[exponent]}`
}

export function formatPercent(share: number) {
  return `${Math.round(share * 100)}%`
}

export function formatDelta(value: number) {
  const sign = value > 0 ? '+' : ''
  return `${sign}${formatBytes(Math.abs(value))}`
}

export function formatDate(date: string) {
  return new Intl.DateTimeFormat('tr-TR', {
    day: '2-digit',
    month: 'short',
    year: 'numeric',
  }).format(new Date(date))
}

export function formatDisplayPath(path: string) {
  if (!path) {
    return path
  }

  if (path.startsWith('\\\\?\\UNC\\')) {
    return `\\\\${path.slice('\\\\?\\UNC\\'.length)}`
  }

  if (path.startsWith('\\\\?\\')) {
    return path.slice('\\\\?\\'.length)
  }

  return path
}
