import type { FolderNode } from '../types'
import { formatBytes, formatDisplayPath, formatPercent } from '../utils/format'

interface FolderTreeProps {
  nodes: FolderNode[]
}

export function FolderTree({ nodes }: FolderTreeProps) {
  return (
    <section className="panel tree-panel">
      <div className="section-heading">
        <div>
          <p className="eyebrow">Klasör ağacı</p>
          <h2>Alanı hangi düğümler büyütüyor?</h2>
        </div>
        <p className="muted-copy">
          İlk bakışta en ağır klasörleri, alt seviye yoğunluklarıyla birlikte gösterecek şekilde
          düzenlendi.
        </p>
      </div>

      <div className="tree-list">
        {nodes.map((node) => (
          <article
            key={node.id}
            className="tree-row"
            style={{ paddingInlineStart: `${20 + node.depth * 18}px` }}
          >
            <div className="tree-main">
              <strong>{node.name}</strong>
              <code>{formatDisplayPath(node.path)}</code>
            </div>
            <div className="tree-stats">
              <span>{formatBytes(node.size)}</span>
              <span>{formatPercent(node.share)}</span>
              <span>{node.fileCount.toLocaleString('tr-TR')} dosya</span>
            </div>
          </article>
        ))}
      </div>
    </section>
  )
}
