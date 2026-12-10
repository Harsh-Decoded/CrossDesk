import { useCallback, useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { NearbyDevice, SavedHost } from "../../api/types";

/** Devices found on the network and devices connected to before, kept up to date. */
export function useDeviceLists() {
  const backend = useBackend();
  const [nearby, setNearby] = useState<NearbyDevice[]>([]);
  const [saved, setSaved] = useState<SavedHost[]>([]);

  useEffect(() => {
    void backend.listNearby().then(setNearby);
    void backend.listSavedHosts().then(setSaved);
    const subscription = backend.onNearbyChanged(setNearby);
    return () => void subscription.then((unsubscribe) => unsubscribe());
  }, [backend]);

  const forget = useCallback(
    async (fingerprint: string) => {
      await backend.forgetSavedHost(fingerprint);
      setSaved(await backend.listSavedHosts());
    },
    [backend],
  );

  const recent = [...saved].sort((a, b) => b.lastConnectedUnix - a.lastConnectedUnix);
  return { nearby, saved: recent, forget };
}
