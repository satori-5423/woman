#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
tmp=$(mktemp)
trap 'rm -f "$tmp"' EXIT

find src -name '*.rs' -print0 | sort -z | xargs -0 xgettext \
    --language=Rust \
    --from-code=UTF-8 \
    --keyword=tr \
    --keyword=tr_args:1 \
    --add-comments=TRANSLATORS \
    --omit-header \
    --sort-by-file \
    -o "$tmp"

{
    cat <<HEADER
# Translation template for woman.
# Copyright (C) 2026 satori-5423
# This file is distributed under the same license as the woman package.
#
msgid ""
msgstr ""
"Project-Id-Version: woman $version\n"
"Report-Msgid-Bugs-To: develop@satori-5423.com\n"
"POT-Creation-Date: $(date -u '+%Y-%m-%d %H:%M+0000')\n"
"PO-Revision-Date: YEAR-MO-DA HO:MI+ZONE\n"
"Last-Translator: FULL NAME <EMAIL@ADDRESS>\n"
"Language-Team: LANGUAGE <LL@li.org>\n"
"Language: \n"
"MIME-Version: 1.0\n"
"Content-Type: text/plain; charset=UTF-8\n"
"Content-Transfer-Encoding: 8bit\n"

HEADER
    cat "$tmp"
} > po/woman.pot

if [ "${1:-}" = "--merge" ]; then
    for po in po/*.po; do
        [ -e "$po" ] || continue
        msgmerge --update --backup=none "$po" po/woman.pot
    done
fi
