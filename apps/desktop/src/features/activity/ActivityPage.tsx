import { useEffect, useState } from "react";

import { useBackend } from "../../api";
import type { AuditRecord } from "../../api/types";
import { describeAuditKind } from "../../lib/labels";

const LIMIT = 200;

const dateFormat = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

export function ActivityPage() {
  const backend = useBackend();
  const [records, setRecords] = useState<AuditRecord[] | null>(null);

  useEffect(() => {
    void backend.auditLog(LIMIT).then(setRecords);
  }, [backend]);

  return (
    <div className="page">
      <h1 className="page-title">Activity</h1>
      <p className="page-intro">
        Every connection to this computer and every security change is recorded here. Clipboard
        contents, file contents and passwords are never logged.
      </p>
      {records === null ? null : records.length === 0 ? (
        <p className="empty">Nothing has happened yet.</p>
      ) : (
        <table className="table">
          <thead>
            <tr>
              <th scope="col">When</th>
              <th scope="col">What</th>
              <th scope="col">Device</th>
              <th scope="col">Details</th>
            </tr>
          </thead>
          <tbody>
            {records.map((record, index) => (
              <tr key={`${record.unixTime}-${index}`}>
                <td className="numeric">{dateFormat.format(new Date(record.unixTime * 1000))}</td>
                <td>{describeAuditKind(record.kind)}</td>
                <td className="numeric">{record.device ?? ""}</td>
                <td>{record.detail}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
