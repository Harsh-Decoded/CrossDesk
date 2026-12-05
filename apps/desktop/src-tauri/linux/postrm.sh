#!/bin/sh
if [ "$1" = "purge" ] || [ "$1" = "remove" ]; then
  rm -rf /var/lib/crossdesk/codecs
fi
exit 0
