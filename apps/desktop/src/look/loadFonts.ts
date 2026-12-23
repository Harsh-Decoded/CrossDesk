import type { Backend } from "../api/backend";
import type { Start } from "../api/types";

/** Loads the fonts of the brand. Without them the page uses the font of the system. */
export async function loadFonts(backend: Backend, fonts: Start["fonts"]): Promise<void> {
  const load = async ({ family, weight }: Start["fonts"][number], index: number) => {
    // 0 is a font with every weight.
    const weights = weight === 0 ? "100 900" : String(weight);
    const font = new FontFace(family, await backend.getFont(index), { weight: weights });
    document.fonts.add(await font.load());
  };
  await Promise.allSettled(fonts.map(load));
}
