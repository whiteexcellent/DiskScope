# DiskScope

DiskScope, kullanıcıya bilgisayarda neyin yer kapladığını hızlı anlatan ve güvenli temizlik önerileri üreten hafif bir masaüstü ürününün başlangıç deposudur.

## Bu repoda şu anda ne var?

- Ürün planından türetilmiş teknik PRD: [PRD.md](./PRD.md)
- Mimari notlar: [docs/architecture.md](./docs/architecture.md)
- SQLite şema taslağı: [docs/database-schema.sql](./docs/database-schema.sql)
- MVP görev kırılımı: [docs/mvp-task-breakdown.md](./docs/mvp-task-breakdown.md)
- Çalışan React arayüzü
- Tauri masaüstü kabuğu
- Rust tabanlı gerçek disk tarama ve öneri motoru
- SQLite history persistence
- Üretilmiş Windows kurulum paketleri

## Durum

Bu repo artık sadece plan veya prototip değil. Tauri + Rust + SQLite hattı bağlandı, frontend native komutlarla konuşuyor ve Windows için release paketleri üretilebiliyor.

## Geliştirme

```bash
npm install
npm run dev
```

Prod build:

```bash
npm run build
```

Desktop dev:

```bash
npm run tauri:dev
```

Desktop release bundle:

```bash
npm run tauri:build
```

Lint:

```bash
npm run lint
```

Üretilen Windows paketleri:

- `src-tauri/target/release/bundle/msi/DiskScope_0.1.0_x64_en-US.msi`
- `src-tauri/target/release/bundle/nsis/DiskScope_0.1.0_x64-setup.exe`

## Operasyon notu

- SQLite şema kurulumu idempotent çalışır; mevcut `diskscope.db` ile tekrar açılışta çökmez.
- Native startup bir hata verirse detaylar `%LOCALAPPDATA%\\com.diskscope.desktop\\startup-error.log` içine yazılır.
- Renderer tarafında beklenmeyen hata olursa beyaz ekran yerine hata kartı gösterilir.
