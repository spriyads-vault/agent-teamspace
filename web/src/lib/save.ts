/** Saves something from the page as a file on this computer. */
import { api, ApiError } from './client';

export function saveFile(name: string, file: Blob) {
  const link = document.createElement('a');
  link.href = URL.createObjectURL(file);
  link.download = name;
  link.click();
  URL.revokeObjectURL(link.href);
}

/** For files that the server makes. `api` is for answers in JSON. */
export async function download(path: string, name: string) {
  const r = await fetch(`/api${path}`, { headers: { 'x-teamspace': '1' } }).catch(() => null);
  if (r?.ok) return saveFile(name, await r.blob());
  // Asking again through `api` would count twice, so the reason is read here.
  const problem = (await r?.json().catch(() => null)) as { message?: string } | null;
  if (r?.status === 401) await api('GET', '/me');
  throw new ApiError(r?.status ?? 0, problem?.message ?? 'The file could not be made. Please try again.');
}
