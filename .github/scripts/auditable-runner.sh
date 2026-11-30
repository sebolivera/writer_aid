#!/bin/sh
# Passed to `cargo tauri build --runner` so the binary embeds its dependency list.
exec cargo auditable "$@"
