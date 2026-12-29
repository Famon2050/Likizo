/** Shrinks a chosen picture so it stays small inside the database. */
export function shrinkImage(file: File, max: number, type: "image/jpeg" | "image/png"): Promise<string> {
  return new Promise((resolve, reject) => {
    const fail = () => reject("That file could not be read as an image.");
    const reader = new FileReader();
    reader.onerror = fail;
    reader.onload = () => {
      const img = new Image();
      img.onerror = fail;
      img.onload = () => {
        const scale = Math.min(1, max / Math.max(img.width, img.height));
        const canvas = document.createElement("canvas");
        canvas.width = Math.max(1, Math.round(img.width * scale));
        canvas.height = Math.max(1, Math.round(img.height * scale));
        canvas.getContext("2d")?.drawImage(img, 0, 0, canvas.width, canvas.height);
        resolve(canvas.toDataURL(type, 0.8));
      };
      img.src = reader.result as string;
    };
    reader.readAsDataURL(file);
  });
}

/** A company logo small enough for the database, however detailed the file is. */
export async function shrinkLogo(file: File): Promise<string> {
  for (const max of [320, 240, 160]) {
    const data = await shrinkImage(file, max, "image/png");
    if (data.length <= 390_000) return data;
  }
  return shrinkImage(file, 120, "image/png");
}
