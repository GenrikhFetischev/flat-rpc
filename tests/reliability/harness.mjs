import { writeFileSync } from "node:fs";

export async function check(dir, name, values, property) {
  try {
    await property(values);
  } catch (original) {
    const save = () => writeFileSync(dir + "/failure.json", JSON.stringify({ name, values }));
    save();
    // Try deleting large chunks first. Keep only the same observable failure.
    for (let size = Math.floor(values.length / 2) || 1; size; size >>= 1) {
      for (let i = 0; i + size <= values.length;) {
        const candidate = values.toSpliced(i, size);
        try {
          await property(candidate);
        } catch (error) {
          if (error.name === original.name && error.message === original.message) {
            values = candidate;
            save();
            continue;
          }
        }
        i += size;
      }
    }
    throw original;
  }
}
