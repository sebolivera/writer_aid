#!/usr/bin/env bash
# Rebuilds the bundled fonts and icon sprite from pinned upstream sources.
# Needs curl, python3 with fonttools and brotli. Usage: design/assets.sh [fonts|icons]
set -euo pipefail

FONTS_REV=5026800714d07231937d92eb4cceabf06e05d74e  # github.com/google/fonts
ICONS_REV=10ecc14790612ca8fd164e3f4ffe9c16fc50d5b7  # github.com/google/material-design-icons
# Basic Latin, Latin-1, Latin Extended-A, General Punctuation (curly quotes, dashes,
# narrow no-break space), euro, trade mark, minus, replacement character.
UNICODES="U+0020-007E,U+00A0-017F,U+2000-206F,U+20AC,U+2122,U+2212,U+FFFD"
FEATURES="onum,lnum,pnum,tnum,case,frac,sups,ordn"
ICONS=(
  menu_book bookmark article segment person location_on auto_stories sticky_note_2 inbox
  dashboard_customize search add edit delete restore_from_trash history sync sync_problem
  cloud_done cloud_off lock lock_open settings more_vert arrow_back close check chevron_right
  expand_more format_italic format_bold format_quote horizontal_rule undo redo link title
  visibility visibility_off dark_mode light_mode text_fields edit_note ios_share folder
  add_link account_tree calendar_view_week keyboard_hide format_list_bulleted
)

root="$(cd "$(dirname "$0")/.." && pwd)"
assets="$root/crates/ui/assets"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

fetch() { curl -sSfL -o "$2" "$1"; }
py() { python3 -P -E -m "$@"; }

# The sources lack U+202F (narrow no-break space, French typography): reuse the thin space.
alias_nnbsp() {
  python3 -P -E -c 'import sys
from fontTools.ttLib import TTFont
for path in sys.argv[1:]:
    font = TTFont(path)
    for table in font["cmap"].tables:
        if table.isUnicode() and 0x2009 in table.cmap:
            table.cmap[0x202F] = table.cmap[0x2009]
    font.save(path)' "$@"
}

fonts() {
  local ofl="https://raw.githubusercontent.com/google/fonts/$FONTS_REV/ofl"
  fetch "$ofl/literata/Literata%5Bopsz%2Cwght%5D.ttf" "$work/literata-roman.full.ttf"
  fetch "$ofl/literata/Literata-Italic%5Bopsz%2Cwght%5D.ttf" "$work/literata-italic.full.ttf"
  fetch "$ofl/atkinsonhyperlegiblenext/AtkinsonHyperlegibleNext%5Bwght%5D.ttf" \
    "$work/atkinson-hyperlegible-next.ttf"
  fetch "$ofl/atkinsonhyperlegiblemono/AtkinsonHyperlegibleMono%5Bwght%5D.ttf" \
    "$work/atkinson-hyperlegible-mono.ttf"
  mkdir -p "$assets/fonts"
  fetch "$ofl/literata/OFL.txt" "$assets/fonts/OFL-Literata.txt"
  fetch "$ofl/atkinsonhyperlegiblenext/OFL.txt" "$assets/fonts/OFL-AtkinsonHyperlegibleNext.txt"
  fetch "$ofl/atkinsonhyperlegiblemono/OFL.txt" "$assets/fonts/OFL-AtkinsonHyperlegibleMono.txt"
  # Literata keeps its optical-size axis; weights narrow to 300-700.
  for style in roman italic; do
    py fontTools.varLib.instancer -q "$work/literata-$style.full.ttf" wght=300:700 \
      -o "$work/literata-$style.ttf"
  done
  for name in literata-roman literata-italic atkinson-hyperlegible-next atkinson-hyperlegible-mono; do
    py fontTools.subset "$work/$name.ttf" --unicodes="$UNICODES" \
      --layout-features+="$FEATURES" --flavor=woff2 --no-hinting --desubroutinize \
      --name-IDs='*' --drop-tables+=STAT --output-file="$assets/fonts/$name.woff2"
  done
  alias_nnbsp "$assets"/fonts/*.woff2
  du -ch "$assets"/fonts/*.woff2 | tail -n 1
}

icons() {
  local base="https://raw.githubusercontent.com/google/material-design-icons/$ICONS_REV/symbols/web"
  local sprite="$work/icons.svg" name path
  {
    echo '<svg xmlns="http://www.w3.org/2000/svg">'
    echo '<!-- Material Symbols Rounded, weight 400, fill 0. Apache-2.0. See design/README.md. -->'
    for name in "${ICONS[@]}"; do
      fetch "$base/$name/materialsymbolsrounded/${name}_24px.svg" "$work/$name.svg"
      path="$(sed -n 's/.*<path d="\([^"]*\)".*/\1/p' "$work/$name.svg")"
      if [[ ! "$path" =~ ^[MmLlHhVvCcSsQqTtAaZz0-9.,\ -]+$ ]]; then
        echo "unexpected path data in $name" >&2
        exit 1
      fi
      echo "<symbol id=\"i-$name\" viewBox=\"0 -960 960 960\"><path d=\"$path\"/></symbol>"
    done
    echo '</svg>'
  } > "$sprite"
  mkdir -p "$assets"
  mv "$sprite" "$assets/icons.svg"
  echo "${#ICONS[@]} icons"
}

case "${1:-all}" in
  fonts) fonts ;;
  icons) icons ;;
  all) fonts && icons ;;
  *) echo "usage: design/assets.sh [fonts|icons]" >&2; exit 2 ;;
esac
