// Animation tools: serves renderer/, saves renderer/clips.js for the Frame Lab and native/assets/clips.bin for export.html.
// Usage: npm run lab  (then open a printed URL)
const http = require('http');
const fs = require('fs');
const path = require('path');

const ROOT = path.join(__dirname, '..', 'renderer');
const FRAMES = path.join(__dirname, '..', 'native', 'assets', 'clips.bin');
const PORT = Number(process.env.PORT) || 3111;
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.png': 'image/png', '.json': 'application/json', '.svg': 'image/svg+xml' };

http.createServer((req, res) => {
  const url = new URL(req.url, 'http://x');
  if (req.method === 'PUT' && url.pathname === '/clips') {
    let body = '';
    req.on('data', (c) => { body += c; if (body.length > 20e6) req.destroy(); });
    req.on('end', () => {
      try {
        const clips = JSON.parse(body);
        fs.writeFileSync(path.join(ROOT, 'clips.js'), `// Hand-drawn frames, written by the Frame Lab (npm run lab). See pixel.js activeClip() for the format.\nwindow.PET_CLIPS = ${JSON.stringify(clips, null, 1)};\n`);
        res.writeHead(204).end();
      } catch (e) { res.writeHead(400).end(String(e.message)); }
    });
    return;
  }
  if (req.method === 'PUT' && url.pathname === '/frames') {
    const parts = [];
    let size = 0;
    req.on('data', (c) => { parts.push(c); size += c.length; if (size > 20e6) req.destroy(); });
    req.on('end', () => {
      try {
        fs.writeFileSync(FRAMES, Buffer.concat(parts));
        res.writeHead(204).end();
      } catch (e) { res.writeHead(500).end(String(e.message)); }
    });
    return;
  }
  if (url.pathname === '/') return res.writeHead(302, { Location: '/index.html?lab=1' }).end();
  const file = path.join(ROOT, path.normalize(url.pathname));
  if (!file.startsWith(ROOT)) return res.writeHead(403).end();
  fs.readFile(file, (err, data) => {
    if (err) return res.writeHead(404).end('not found');
    res.writeHead(200, { 'Content-Type': TYPES[path.extname(file)] || 'application/octet-stream', 'Cache-Control': 'no-store' }).end(data);
  });
}).listen(PORT, '127.0.0.1', () => console.log(`Frame Lab: http://localhost:${PORT}/\nExport for the app: http://localhost:${PORT}/export.html`));
