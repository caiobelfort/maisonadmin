// Esta edição atende apenas no próprio computador, sem login ou TLS.
process.env.HOST = '127.0.0.1';
process.env.PORT ??= '3000';
process.env.ORIGIN = `http://127.0.0.1:${process.env.PORT}`;
process.env.BODY_SIZE_LIMIT = String(6 * 1024 * 1024);
await import('./build/index.js');
