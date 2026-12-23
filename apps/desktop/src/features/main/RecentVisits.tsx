import type { ActivityRow } from "../../api/types";

export function RecentVisits({ rows }: { rows: ActivityRow[] }) {
  return (
    <div className="table">
      <table aria-label="Last visits">
        <thead>
          <tr>
            <th scope="col" style={{ width: "36%" }}>
              Who
            </th>
            <th scope="col" style={{ width: "34%" }}>
              When
            </th>
            <th scope="col" style={{ width: "30%" }}>
              How long
            </th>
          </tr>
        </thead>
        <tbody>
          {rows.map((row, index) => (
            <tr key={`${row.at} ${row.who} ${index}`}>
              <td className="table__who">{row.who}</td>
              <td className="muted">{row.at}</td>
              <td className={row.kind === "failed" ? "danger" : undefined}>{row.outcome}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
