# Architecture Notes

## Overview

DiskScope is structured as a desktop shell around a local scan pipeline. The React client owns interaction, presentation, and local state. The Rust layer owns filesystem traversal, categorization, and persisted scan snapshots.

## Planned layers

### 1. Desktop shell

- Tauri windowing, commands, dialogs
- Native file and directory picking
- OS-specific integrations for Recycle Bin and shell open actions

### 2. Scan core

- Recursive traversal
- Junction and symlink protection
- Batch aggregation
- Extension-to-category mapping
- Suggestion heuristics

### 3. Persistence

- SQLite tables for scans, folder aggregates, large files, suggestions, and history comparisons
- Optional JSON export for reports

### 4. React application

- Workspace layout
- Scan state and optimistic progress
- Result views
- Filters and sorting
- History browsing

## Frontend module split

- `src/App.tsx`: top-level layout and view orchestration
- `src/data/mock-data.ts`: temporary product-shaped seed data for the prototype
- `src/components/Sidebar.tsx`: navigation and drive health
- `src/components/FolderTree.tsx`: hierarchical folder table
- `src/components/LargeFilesTable.tsx`: searchable file workspace
- `src/components/SuggestionCard.tsx`: cleanup recommendation block
- `src/utils/format.ts`: byte and date formatting helpers

## Scan pipeline shape

1. Receive selected path and scan mode.
2. Initialize a `ScanSession`.
3. Traverse paths in batches.
4. Aggregate file sizes into folder buckets.
5. Emit progress events every batch.
6. Finalize file type totals and suggestion rules.
7. Persist summary and detail rows.
8. Publish the completed session to the UI.

## Safety model

- `safe`: content is commonly disposable and non-system
- `review`: likely removable, but user context matters
- `system`: avoid destructive action; inspect only

## Windows-specific heuristics for later implementation

- `Downloads`
- `%TEMP%`
- browser cache locations
- Recycle Bin size query
- installer extensions: `.exe`, `.msi`, `.zip`, `.rar`, `.7z`
- developer hotspots: `node_modules`, build output, package caches

## Current repository state

This repository now includes the full desktop application path:

- Tauri shell under `src-tauri`
- Rust scan engine with progress events
- SQLite-backed scan history
- React frontend consuming native commands and events
- Release bundle output for Windows installers
