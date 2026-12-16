// Imita o SDK enviando logs nativos. Uso: pnpm simulate:logs [segundos]
// Padrão: 60 s. Com 0, continua até Ctrl+C.
//
// Pixel: todos os níveis e tags (inclui ReactNativeJS, o console.log), pilha agrupada, ANSI,
//   emoji e texto não latino, mensagem de 100 KB, nível inválido, hora inválida, crash da
//   execução anterior logo no início, 37 linhas descartadas uma vez e rajada de
//   500 linhas/s dos 10 aos 20 s.
// iPhone: informa que não captura (iOS).
// SDK antigo: conecta e não informa nada, como um SDK anterior à 0.3.0.
const PORT = Number(process.env.OBTTER_PORT ?? 8552)
const seconds = Number(process.argv[2] ?? 60)
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const pick = (items) => items[Math.floor(Math.random() * items.length)]

function connect(id, name, platform, osVersion, version = '0.3.0') {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`ws://localhost:${PORT}`)
    ws.onerror = () => reject(new Error(`Sem servidor em localhost:${PORT}. O obtter está aberto?`))
    ws.onopen = () => {
      const send = (message) => ws.send(JSON.stringify(message))
      send({
        type: 'hello', protocol: 1, sdk: { name: 'simulador', version },
        device: { id, name, platform, osVersion }, app: { name: 'App Simulado' },
      })
      resolve({ ws, send })
    }
  })
}

const PID = 4242
const JS_THREAD = 4290
const entry = (level, tag, message, extra = {}) => ({
  time: Date.now() + Math.random(), level, tag, pid: PID, tid: PID, message, ...extra,
})

const STACK = [
  'Failed to load image prd_103@2x.webp',
  'java.io.IOException: HTTP 404',
  '\tat com.minhaloja.images.ImageLoader.fetch(ImageLoader.java:112)',
  '\tat com.minhaloja.images.ImageLoader.load(ImageLoader.java:78)',
  '\tat java.util.concurrent.ThreadPoolExecutor.runWorker(ThreadPoolExecutor.java:1145)',
  '\tat java.lang.Thread.run(Thread.java:1012)',
].join('\n')

// Linhas comuns de um app React Native em desenvolvimento.
const POOL = [
  () => entry('info', 'ReactNativeJS', 'Running "MinhaLoja" with {"rootTag":11,"initialProps":{}}', { tid: JS_THREAD }),
  () => entry('debug', 'ReactNativeJS', `carrinho atualizado: ${Math.ceil(Math.random() * 9)} itens`, { tid: JS_THREAD }),
  () => entry('info', 'ReactNative', 'ReactInstanceManager.attachRootViewToInstance()'),
  () => entry('debug', 'OkHttp', `--> GET https://api.minhaloja.dev/v1/produtos?page=${Math.ceil(Math.random() * 5)}`, { tid: 4301 }),
  () => entry('debug', 'OkHttp', '<-- 200 OK https://api.minhaloja.dev/v1/me (182ms)', { tid: 4301 }),
  () => entry('warn', 'Choreographer', `Skipped ${20 + Math.floor(Math.random() * 40)} frames!  The application may be doing too much work on its main thread.`),
  () => entry('verbose', 'SoLoader', 'libhermes.so loaded from /data/app/com.minhaloja/lib/arm64'),
  () => entry('debug', 'EGL_emulation', 'app_time_stats: avg=16.67ms min=15.21ms max=18.93ms count=60', { tid: 4310 }),
  () => entry('error', 'ReactNative', STACK, { tid: 4302 }),
  () => entry('warn', 'Glide', 'Load failed for https://cdn.minhaloja.dev/p/103.webp with size [240x240]', { tid: 4303 }),
  () => entry('info', 'Pagamento', 'Pedido #128 confirmado ✅ · 東京 · مرحبا · Привет'),
  () => entry('warn', 'ExpoModulesCore', '\x1b[33mAviso:\x1b[0m módulo carregado sem configuração'),
  () => entry('trace', 'Analytics', 'nível desconhecido: o desktop mostra como info'),
]

// No Android o SDK envia o nível da API (34 = Android 14).
const pixel = await connect('sim-logs-pixel', 'Pixel Simulado', 'android', '34')
const iphone = await connect('sim-logs-iphone', 'iPhone Simulado', 'ios', '18')
const old = await connect('sim-logs-old', 'SDK antigo', 'android', '33', '0.2.0')

pixel.send({ type: 'native.logs.status', capturing: true })
iphone.send({ type: 'native.logs.status', capturing: false, reason: 'Logs nativos ainda não são capturados no iOS.' })

// O app caiu na execução anterior; o SDK recupera a pilha no launch seguinte.
pixel.send({
  type: 'native.logs', dropped: 0,
  entries: [entry('fatal', 'AndroidRuntime', [
    'FATAL EXCEPTION: main',
    'Process: com.minhaloja, PID: 4100',
    'java.lang.IllegalStateException: carrinho sem loja selecionada',
    '\tat com.minhaloja.cart.CartModule.checkout(CartModule.kt:57)',
    '\tat java.lang.reflect.Method.invoke(Native Method)',
  ].join('\n'), { time: Date.now() - 3 * 60_000, pid: 4100, tid: 4100, previousRun: true })],
})

let tick = 0
const TICK_MS = 500
const timer = setInterval(() => {
  tick++
  const second = (tick * TICK_MS) / 1000
  const burst = second > 10 && second <= 20
  const count = burst ? 250 : Math.floor(Math.random() * 6)
  const entries = Array.from({ length: count }, () => pick(POOL)())
  if (tick === 12) entries.push(entry('debug', 'BigPayload', `resposta: ${'x'.repeat(100 * 1024)}`))
  if (tick === 16) entries.push(entry('info', 'Relogio', 'hora inválida: o desktop usa a de chegada', { time: NaN }))
  const dropped = tick === 24 ? 37 : 0
  if (entries.length || dropped) pixel.send({ type: 'native.logs', dropped, entries })

  if (seconds && second >= seconds) finish()
}, TICK_MS)

function finish() {
  clearInterval(timer)
  for (const device of [pixel, iphone, old]) device.ws.close()
  console.log('Fim da simulação')
  sleep(200).then(() => process.exit(0))
}

process.on('SIGINT', finish)
console.log(seconds ? `Enviando por ${seconds} s` : 'Enviando até Ctrl+C')
