#!/usr/bin/env bash
# Gera site/og.png (1200x630) a partir de scripts/og/og.html com o Chrome ou o Edge em modo headless.
# Uso: bash scripts/og/render.sh   (na raiz do repositório)
set -euo pipefail
cd "$(dirname "$0")/../.."

browser="${CHROME:-}"
if [ -z "$browser" ]; then
  for c in google-chrome chromium chromium-browser \
           "/c/Program Files/Google/Chrome/Application/chrome.exe" \
           "/c/Program Files (x86)/Microsoft/Edge/Application/msedge.exe" \
           "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"; do
    if command -v "$c" >/dev/null 2>&1 || [ -x "$c" ]; then browser="$c"; break; fi
  done
fi
[ -n "$browser" ] || { echo "Chrome/Edge não encontrado; defina CHROME=/caminho/do/navegador" >&2; exit 1; }

src="$(pwd)/scripts/og/og.html"
out="$(pwd)/site/og.png"
if command -v cygpath >/dev/null 2>&1; then src="$(cygpath -m "$src")"; out="$(cygpath -w "$out")"; fi

"$browser" --headless=new --disable-gpu --hide-scrollbars --force-device-scale-factor=1 \
  --window-size=1200,630 --virtual-time-budget=5000 \
  --screenshot="$out" "file:///$src"
echo "gerado: site/og.png"
