// What the phone attaches, as Fleet takes it: each picked or pasted file's bytes in base64. A picture's `image/*` type
// reaches the Job as a picture; anything else as a file it reads.

import type { SessionUpload } from "./wire";

/** A file's bytes as base64, without the `data:` prefix a reader puts before them. */
const base64Of = (file: Blob): Promise<string> =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => {
      const url = String(reader.result);
      resolve(url.slice(url.indexOf(",") + 1));
    };
    reader.onerror = () => reject(reader.error ?? new Error("The file could not be read."));
    reader.readAsDataURL(file);
  });

/** Every file that still holds its bytes; one kept only as a name, since a reload, has none and is left out. */
export async function uploadsOf(
  files: readonly {
    name: string;
    file?: File;
  }[],
): Promise<SessionUpload[]> {
  const held = files.flatMap((one) =>
    one.file === undefined
      ? []
      : [
          {
            name: one.name,
            file: one.file,
          },
        ],
  );
  return Promise.all(
    held.map(async ({ name, file }) => ({
      name,
      media_type: file.type === "" ? "application/octet-stream" : file.type,
      data: await base64Of(file),
    })),
  );
}
