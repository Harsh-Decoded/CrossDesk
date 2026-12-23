/** How far a file is. The words beside it say the same. */
export function FileProgress({ percent, name }: { percent: number; name: string }) {
  return <progress className="progress" aria-label={name} value={percent} max={100} />;
}
