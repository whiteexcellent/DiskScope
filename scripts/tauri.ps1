param(
  [Parameter(ValueFromRemainingArguments = $true)]
  [string[]] $TauriArgs
)

$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

& npx tauri @TauriArgs
exit $LASTEXITCODE
