/** Every request to the server goes through here. */
import type { Problem } from '../api/Problem';

export class ApiError extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message);
  }
}

const listeners = new Set<() => void>();
/** Runs when the server says this browser is signed out. */
export const onSignedOut = (f: () => void) => {
  listeners.add(f);
  return () => listeners.delete(f);
};

const written = new Set<() => void>();
/** Runs after every request that changed something. */
export const onWritten = (f: () => void) => {
  written.add(f);
  return () => written.delete(f);
};

/**
 * Calls the server. The caller names the type it expects; those types are
 * generated from the server's own code, so both sides change together.
 */
 
export async function api<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: unknown): Promise<T> {
  let r: Response;
  try {
    r = await fetch(`/api${path}`, {
      method,
      headers: { 'x-teamspace': '1', ...(body === undefined ? {} : { 'content-type': 'application/json' }) },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    });
  } catch {
    throw new ApiError(0, 'You are offline, or Teamspace cannot be reached.');
  }
  if (r.ok) {
    if (method !== 'GET') written.forEach((f) => f());
    return (await r.json()) as T;
  }
  const problem = (await r.json().catch(() => null)) as Problem | null;
  if (r.status === 401 && path !== '/login') listeners.forEach((f) => f());
  throw new ApiError(r.status, problem?.message ?? 'Something went wrong. Please try again.');
}

export const messageOf = (e: unknown) => (e instanceof Error ? e.message : 'Something went wrong. Please try again.');
