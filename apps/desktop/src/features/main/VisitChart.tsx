import { useState } from "react";

import type { Activity, ActivityDay } from "../../api/types";

/** Minutes connected on each day. The table below holds the same facts. */
export function VisitChart({ activity }: { activity: Activity }) {
  const [pointed, setPointed] = useState<ActivityDay | null>(null);
  return (
    <div className="chart">
      <p className="hint">{pointed?.text ?? activity.caption}</p>
      <div className="chart__days" role="img" aria-label={activity.caption}>
        {activity.days.map((day) => (
          <div
            key={day.name}
            className={day.minutes > 0 ? "chart__day" : "chart__day chart__day--empty"}
            onMouseEnter={() => setPointed(day)}
            onMouseLeave={() => setPointed(null)}
          >
            <div className="chart__bar" style={{ height: `${day.percent}%` }} />
          </div>
        ))}
      </div>
      <div className="chart__ends hint">
        <span>{activity.days[0]?.name}</span>
        <span>{activity.days.at(-1)?.name}</span>
      </div>
    </div>
  );
}
