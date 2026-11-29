import { env } from 'node:process';
import type { RequestHandler } from './$types';

const maxRequest = 6 * 1024 * 1024;
const loopback = new Set(['localhost', '127.0.0.1', '[::1]']);

const proxy: RequestHandler = async ({ request, url }) => {
  // Node's configured ORIGIN can override the URL, but not the actual Host header.
  if (!loopback.has(url.hostname) || request.headers.get('host') !== url.host) {
    return new Response(null, { status: 403 });
  }
  const read = request.method === 'GET' || request.method === 'HEAD';
  if (!read && (request.headers.get('origin') !== url.origin ||
      request.headers.get('x-maison-request') !== '1')) {
    return Response.json({ detail: 'Use a interface local da Maison.' }, { status: 403 });
  }
  const headers = new Headers();
  const type = request.headers.get('content-type');
  if (type) headers.set('content-type', type);
  let body: ArrayBuffer | undefined;
  if (!read && request.body) {
    const reader = request.body.getReader();
    const chunks: Uint8Array[] = [];
    let size = 0;
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      size += value.length;
      if (size > maxRequest) {
        await reader.cancel();
        return Response.json({ detail: 'O comprovante deve ter até 5 MiB.' }, { status: 413 });
      }
      chunks.push(value);
    }
    const bytes = new Uint8Array(size);
    let offset = 0;
    for (const chunk of chunks) {
      bytes.set(chunk, offset);
      offset += chunk.length;
    }
    body = bytes.buffer;
  }
  try {
    // Keep the destination fixed; a URL from the browser must never choose the API host.
    const target = new URL(env.MAISON_API_URL ?? 'http://127.0.0.1:8000');
    target.pathname = url.pathname;
    target.search = url.search;
    const result = await fetch(target, { method: request.method, headers, body, redirect: 'manual' });
    return new Response(result.body, { status: result.status, headers: result.headers });
  } catch {
    return Response.json({ detail: 'A API da Maison está indisponível.' }, { status: 502 });
  }
};

export const GET = proxy;
export const POST = proxy;
export const PUT = proxy;
export const DELETE = proxy;
