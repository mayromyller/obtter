// API local com respostas previsíveis para o app de exemplo. Uso: npm run server
import { createServer } from 'node:http'

const PNG = Buffer.from(
  'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
  'base64',
)

createServer((request, response) => {
  const url = new URL(request.url, 'http://localhost')
  const chunks = []
  request.on('data', (chunk) => chunks.push(chunk))
  request.on('end', () => {
    const body = Buffer.concat(chunks)
    const send = (status, type, content) => {
      response.writeHead(status, { 'content-type': type, 'x-exemplo': 'obtter' })
      response.end(content)
    }
    const json = (status, value) => send(status, 'application/json; charset=utf-8', JSON.stringify(value))
    console.log(request.method, url.pathname, body.length)

    if (url.pathname === '/json') return json(200, { ok: true, nome: 'Ávila 😀' })
    if (url.pathname === '/echo') return json(201, { recebido: body.toString().slice(0, 500), bytes: body.length })
    if (url.pathname.startsWith('/status/')) return json(Number(url.pathname.slice(8)), { erro: url.pathname })
    if (url.pathname === '/slow') return setTimeout(() => json(200, { lento: true }), 4000)
    if (url.pathname === '/image') return send(200, 'image/png', PNG)
    if (url.pathname === '/big') return send(200, 'text/plain', 'x'.repeat(3 * 1024 * 1024))
    json(404, { erro: 'não existe' })
  })
}).listen(3333, () => console.log('API de exemplo em http://localhost:3333'))
