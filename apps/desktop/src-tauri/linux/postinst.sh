#!/bin/sh
# Fetches Cisco's OpenH264 codec from Cisco. Cisco's licence forbids shipping it in the package.
# Failure is fine: the app fetches it itself the first time it is needed.
/usr/bin/crossdesk-desktop --fetch-codec /var/lib/crossdesk/codecs >/dev/null 2>&1 || true
exit 0
