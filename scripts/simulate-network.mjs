// Imita o SDK no app. Uso: pnpm simulate:network [burst] [keep]
// `burst` envia 1000 requisições; `keep` mantém as conexões abertas até Ctrl+C.
const PORT = Number(process.env.OBTTER_PORT ?? 8552)
const args = process.argv.slice(2)
const BURST = args.includes('burst')
const KEEP = args.includes('keep')
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

const text = (value) => ({ kind: 'text', text: value, size: Buffer.byteLength(value), truncated: false })
const json = [['content-type', 'application/json']]

function connect(deviceId, deviceName, platform) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`ws://localhost:${PORT}`)
    ws.onerror = () => reject(new Error(`Sem servidor em localhost:${PORT}. O obtter está aberto?`))
    ws.onopen = () => {
      const send = (message) => ws.send(JSON.stringify(message))
      send({
        type: 'hello', protocol: 1, sdk: { name: 'simulador', version: '0.1.0' },
        device: { id: deviceId, name: deviceName, platform, osVersion: '1' },
        app: { name: 'App Simulado' },
      })

      let sequence = 0
      const request = (method, url, { headers = [['accept', 'application/json']], body } = {}) => {
        const ref = { id: `${deviceId}-${Date.now()}-${++sequence}`, method, url }
        const time = Date.now()
        send({ type: 'network.request', ...ref, time, headers, body })
        return { ...ref, started: time }
      }
      const finish = ({ started, ...ref }) => ({ ...ref, time: Date.now(), duration: Date.now() - started })
      const respond = (req, status, body, headers = json) =>
        send({ type: 'network.response', ...finish(req), status, headers, body: typeof body === 'string' ? text(body) : body })
      const fail = (req, reason) => send({ type: 'network.error', ...finish(req), reason })
      resolve({ ws, send, request, respond, fail })
    }
  })
}

const a = await connect('sim-android', 'Pixel Simulado', 'android')
const api = 'https://api.example.com/v1'

if (BURST) {
  for (let i = 0; i < 1000; i++) {
    const req = a.request(['GET', 'POST', 'PUT', 'DELETE'][i % 4], `${api}/items/${i}?pagina=${i % 10}`)
    a.respond(req, [200, 201, 404, 500][i % 4], JSON.stringify({ index: i }))
  }
  console.log('1000 requisições enviadas')
} else {
  const b = await connect('sim-ios', 'iPhone Simulado', 'ios')

  const get = a.request('GET', `${api}/users?limit=2`)
  const post = a.request('POST', `${api}/users`, {
    headers: [['content-type', 'application/json'], ['authorization', 'Bearer token-de-teste']],
    body: text(JSON.stringify({ name: "D'Ávila", nota: 'linha 1\nlinha 2', html: '<img src=x onerror=alert(1)>' })),
  })
  await sleep(1500)
  a.respond(get, 200, '{"users":[{"id":12345678901234567890,"name":"Ana"},{"id":2,"name":"Bia"}]}')
  a.respond(post, 201, '{"ok":true}')

  a.respond(a.request('GET', `${api}/nao-existe`), 404, '{"erro":"não encontrado"}')
  a.respond(a.request('PUT', `${api}/quebra`), 500, '<html><body>Erro interno</body></html>', [['content-type', 'text/html']])
  a.fail(a.request('GET', 'https://sem-rede.example.com/'), 'network')
  a.fail(a.request('GET', `${api}/demorado`), 'timeout')
  a.fail(a.request('GET', `${api}/cancelado`), 'abort')
  a.request('GET', `${api}/nunca-responde`)

  // Resposta sem a requisição correspondente, como quando a fila do SDK a descartou.
  a.respond({ id: 'orfa', method: 'DELETE', url: `${api}/users/9`, started: Date.now() - 80 }, 204, undefined, [])
  const big = 'x'.repeat(3 * 1024 * 1024)
  a.respond(a.request('GET', `${api}/grande`), 200, big, [['content-type', 'text/plain']])
  a.respond(a.request('GET', `${api}/imagem.png`), 200, { kind: 'binary', contentType: 'image/png', size: 5120 }, [['content-type', 'image/png']])
  const form = a.request('POST', `${api}/foto`, {
    headers: [['content-type', 'multipart/form-data']],
    body: { kind: 'form', truncated: false, fields: [{ name: 'legenda', value: 'perfil' }, { name: 'foto', fileName: 'eu.png', contentType: 'image/png' }] },
  })
  a.respond(form, 200, '{"ok":true}')
  a.send({ type: 'dropped', count: 12 })

  b.respond(b.request('PATCH', `${api}/outro-aparelho`), 200, '{"de":"ios"}')
  console.log('Cenários enviados por dois dispositivos')
  if (!KEEP) b.ws.close()
}

if (KEEP) console.log('Conexões abertas; Ctrl+C para sair')
else {
  await sleep(500)
  process.exit(0)
}
