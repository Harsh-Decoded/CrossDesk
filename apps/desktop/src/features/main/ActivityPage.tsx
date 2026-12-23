import { useState } from "react";

import type { ActivityRow, LogFilter } from "../../api/types";
import { Group } from "../../components/Rows";
import { useStart } from "../../look";
import type { PageProps } from "./MainWindow";
import { BackButton, PageHeading } from "./PageHeading";

const NEVER_KEPT = "Passwords, clipboard and file contents are never kept.";

export function ActivityPage({ overview, onOpen }: PageProps) {
  const { words } = useStart();
  const [filter, setFilter] = useState<LogFilter>("all");
  const rows = overview.activity.rows.filter((row) => filter === "all" || row.filter === filter);
  return (
    <>
      <PageHeading
        title="Activity"
        about={`${overview.activity.total} ${NEVER_KEPT}`}
        picture={<BackButton onClick={() => onOpen({ page: "self" })} />}
      />
      <div role="group" aria-label="Show" className="filters">
        {words.logFilters.map(({ id, label }) => (
          <button
            key={id}
            type="button"
            className="filter"
            aria-pressed={filter === id}
            onClick={() => setFilter(id)}
          >
            {label}
          </button>
        ))}
      </div>
      {rows.length > 0 ? (
        <Group>
          <ActivityTable rows={rows} />
        </Group>
      ) : (
        <p className="muted">Nothing of this kind yet.</p>
      )}
    </>
  );
}

const COLUMNS = [
  { title: "When", width: "17%" },
  { title: "What", width: "17%" },
  { title: "Who", width: "19%" },
  { title: "Details", width: "33%" },
  { title: "How long", width: "14%" },
];

function ActivityTable({ rows }: { rows: ActivityRow[] }) {
  return (
    <div className="table">
      <table aria-label="Activity">
        <thead>
          <tr>
            {COLUMNS.map(({ title, width }) => (
              <th key={title} scope="col" style={{ width }}>
                {title}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <tr key={`${row.at} ${row.what} ${index}`}>
              <td className="muted">{row.at}</td>
              <td className={row.kind === "failed" ? "danger" : undefined}>{row.what}</td>
              <td className="table__who">{row.who}</td>
              <td className="muted">{row.note}</td>
              <td>{row.long}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
