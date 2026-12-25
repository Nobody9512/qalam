#!/bin/sh
# Sintaksis grammatikalarini yuklab, kompilyatsiya qiladi. Bir marta ishga tushiriladi.
# Kerak: git, C kompilyatori. Versiyalar nvim/queries bilan mos bo'lishi shart.
set -eu

OUT="${XDG_DATA_HOME:-$HOME/.local/share}/qalam/site/parser"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$OUT"

# til  papka  repo  versiya
LIST="
python - tree-sitter/tree-sitter-python v0.25.0
php php tree-sitter/tree-sitter-php 58d5643086ae60e93a3746cca648363ee97c8761
php_only php_only tree-sitter/tree-sitter-php 58d5643086ae60e93a3746cca648363ee97c8761
typescript typescript tree-sitter/tree-sitter-typescript 75b3874edb2dc714fb1fd77a32013d0f8699989f
tsx tsx tree-sitter/tree-sitter-typescript 75b3874edb2dc714fb1fd77a32013d0f8699989f
javascript - tree-sitter/tree-sitter-javascript 58404d8cf191d69f2674a8fd507bd5776f46cb11
json - tree-sitter/tree-sitter-json 254c42a6476413b776221e03982ac8ae159eeb72
go - tree-sitter/tree-sitter-go 2346a3ab1bb3857b48b29d779a1ef9799a248cd7
html - tree-sitter/tree-sitter-html 73a3947324f6efddf9e17c0ea58d454843590cc0
css - tree-sitter/tree-sitter-css dda5cfc5722c429eaba1c910ca32c2c0c5bb1a3f
yaml - tree-sitter-grammars/tree-sitter-yaml a1c4812a73ec5e089de8e441fdea3a921e8d5079
toml - tree-sitter-grammars/tree-sitter-toml 64b56832c2cffe41758f28e05c756a3a98d16f41
bash - tree-sitter/tree-sitter-bash a06c2e4415e9bc0346c6b86d401879ffb44058f7
rust - tree-sitter/tree-sitter-rust 77a3747266f4d621d0757825e6b11edcbf991ca5
"

build() {
    lang=$1 sub=$2 repo=$3 rev=$4
    dir="$WORK/$lang"
    git init -q "$dir"
    git -C "$dir" fetch -q --depth 1 "https://github.com/$repo" "$rev"
    git -C "$dir" checkout -q FETCH_HEAD
    src="$dir/src"
    [ "$sub" = - ] || src="$dir/$sub/src"
    scanner=
    [ ! -f "$src/scanner.c" ] || scanner="$src/scanner.c"
    # shellcheck disable=SC2086
    "${CC:-cc}" -O2 -fPIC -shared -I "$src" "$src/parser.c" $scanner -o "$WORK/$lang.so"
    # Ishlab turgan nvim eski faylni ochiq ushlab turgan bo'lishi mumkin: almashtiriladi.
    mv "$WORK/$lang.so" "$OUT/$lang.so"
    echo "$lang"
}

pids=
while read -r lang sub repo rev; do
    [ -n "$lang" ] || continue
    build "$lang" "$sub" "$repo" "$rev" &
    pids="$pids $!"
done <<LISTEND
$LIST
LISTEND

failed=0
for pid in $pids; do wait "$pid" || failed=1; done
[ "$failed" = 0 ] || { echo "ba'zi grammatikalar yig'ilmadi" >&2; exit 1; }
