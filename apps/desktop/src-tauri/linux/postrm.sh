#!/bin/sh
# remove: deletes the codec the package downloaded; your settings stay for a reinstall.
# purge (apt purge cross-desk): also deletes everything CrossDesk saved, for every user:
# settings, device key, trusted devices, activity log and the autostart entry.
# Received files in Downloads/CrossDesk are kept.

# Copied files of other devices show up in folders of their own while CrossDesk runs. If it was
# killed, the folders are still there: /run/user/<user>/crossdesk/<folder>. Users can put anything
# into these places, also links to /home or /proc. So this works, and even looks into them, only
# with the rights of that user and never with those of root.
#
# For a shell of that user. "$1" is the folder "crossdesk".
RELEASE_FOLDERS='
  for folder in "$1"/*; do
    fusermount3 -u -z -q -- "$folder"
    rmdir -- "$folder"
  done
  rmdir -- "$1"
'

release_copied_files() {
  for runtime_dir in /run/user/*; do
    user=${runtime_dir##*/}
    case "$user" in
      *[!0-9]*) continue ;;
    esac
    group=$(stat -c %g "$runtime_dir") || continue
    # Nobody waits for it: a user could make that last forever.
    setsid setpriv --reuid "$user" --regid "$group" --clear-groups \
      sh -c "$RELEASE_FOLDERS" sh "$runtime_dir/crossdesk" </dev/null >/dev/null 2>&1 &
  done
}

case "$1" in
  remove)
    release_copied_files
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
