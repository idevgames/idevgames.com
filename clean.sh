#!/bin/bash

# this script cleans up the local project folder to free it of the
# quite large amount of stuff that lives in target and the browser cache.
# use this when you're done working for a while and want to kind of store
# the project without deleting your local repo

du -chs target
cargo clean
du -chs e2e/target 2>/dev/null || true
