import type { FileRow } from "../api/types";

/** The list with this file in its new state. Every line keeps its place, or goes away. */
export function withFile(files: FileRow[], file: FileRow): FileRow[] {
  if (file.over) return files.filter((known) => known.id !== file.id);
  return files.some((known) => known.id === file.id)
    ? files.map((known) => (known.id === file.id ? file : known))
    : [...files, file];
}
