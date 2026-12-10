#!/bin/sh
# remove: deletes the codec the package downloaded; your settings stay for a reinstall.
# purge (apt purge cross-desk): also deletes everything CrossDesk saved, for every user:
# settings, device key, trusted devices, activity log and the autostart entry.
# Received files in Downloads/CrossDesk are kept.
case "$1" in
  remove)
    rm -rf /var/lib/crossdesk/codecs
    ;;
  purge)
    rm -rf /var/lib/crossdesk
    for home in /root /home/*; do
      [ -d "$home" ] || continue
      rm -rf "$home/.local/share/crossdesk" "$home/.config/crossdesk" "$home/.cache/crossdesk" \
        "$home/.local/share/com.crossdesk.desktop" "$home/.config/com.crossdesk.desktop" \
        "$home/.cache/com.crossdesk.desktop" "$home/.config/autostart/CrossDesk.desktop"
    done
    ;;
esac
exit 0
