import { useState } from "react";

import { loadTheme, saveTheme, type ThemeChoice } from "../../lib/theme";

const CHOICES: { value: ThemeChoice; label: string }[] = [
  { value: "system", label: "Same as system" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

/** Light or dark look. Applies at once to every CrossDesk window. */
export function AppearancePanel() {
  const [theme, setTheme] = useState<ThemeChoice>(loadTheme);

  const choose = (choice: ThemeChoice) => {
    setTheme(choice);
    saveTheme(choice);
  };

  return (
    <section className="panel" aria-labelledby="settings-appearance">
      <h2 id="settings-appearance" className="panel__title">
        Appearance
      </h2>
      <div className="segmented" role="radiogroup" aria-labelledby="settings-appearance">
        {CHOICES.map(({ value, label }) => (
          <label key={value}>
            <input
              type="radio"
              name="theme"
              value={value}
              checked={theme === value}
              onChange={() => choose(value)}
            />
            {label}
          </label>
        ))}
      </div>
    </section>
  );
}
