// Imita o SDK enviando métricas. Uso: pnpm simulate:performance [segundos]
// Padrão: 60 s. Com 0, continua até Ctrl+C.
//
// Pixel (60 Hz): queda de FPS aos 10 s, CPU acima de 100, valores inválidos,
//   thread JS travada por 5 s aos 25 s e memória crescendo.
// Galaxy (120 Hz): FPS perto de 120.
// iPhone: só JS FPS, como o SDK no iOS.
// Sem métricas: conecta e não envia nada.
const PORT = Number(process.env.OBTTER_PORT ?? 8552)
const seconds = Number(process.argv[2] ?? 60)
const MB = 1024 * 1024
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms))
const noise = (amount) => (Math.random() - 0.5) * 2 * amount

function connect(id, name, platform) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(`ws://localhost:${PORT}`)
    ws.onerror = () => reject(new Error(`Sem servidor em localhost:${PORT}. O obtter está aberto?`))
    ws.onopen = () => {
      const send = (message) => ws.send(JSON.stringify(message))
      send({
        type: 'hello', protocol: 1, sdk: { name: 'simulador', version: '0.2.0' },
        device: { id, name, platform, osVersion: '1' }, app: { name: 'App Simulado' },
      })
      resolve({ ws, send })
    }
  })
}

const sample = (fields) => ({ type: 'performance.sample', time: Date.now(), interval: 1000, ...fields })

const pixel = await connect('sim-perf-pixel', 'Pixel Simulado', 'android')
const galaxy = await connect('sim-perf-galaxy', 'Galaxy 120 Hz', 'android')
const iphone = await connect('sim-perf-iphone', 'iPhone Simulado', 'ios')
const silent = await connect('sim-perf-silent', 'Sem métricas', 'android')

let tick = 0
let frozenUntil = 0
const timer = setInterval(() => {
  tick++
  const now = Date.now()

  if (tick === 25) frozenUntil = now + 5000
  if (now < frozenUntil) {
    // Thread JS travada: o Pixel não envia nada.
  } else if (frozenUntil) {
    // A primeira amostra depois do travamento cobre a janela inteira.
    pixel.send(sample({ interval: 5200, jsFps: 0.4, uiFps: 59, refreshRate: 60, memory: (190 + tick) * MB, cpu: 98 }))
    frozenUntil = 0
  } else {
    const janky = tick >= 10 && tick < 16
    pixel.send(sample({
      uiFps: janky ? 22 + noise(6) : 59.5 + noise(0.5),
      jsFps: janky ? 41 + noise(8) : 59 + noise(1),
      refreshRate: 60,
      memory: (190 + tick + noise(2)) * MB,
      cpu: janky ? 140 + noise(20) : 18 + noise(8),
    }))
  }
  // Valores inválidos: o desktop descarta o campo e aproveita o resto.
  if (tick === 5) pixel.send(sample({ uiFps: -1, jsFps: 60, memory: -5, cpu: 12 }))

  galaxy.send(sample({ uiFps: 118 + noise(2), jsFps: 117 + noise(3), refreshRate: 120, memory: (320 + noise(3)) * MB, cpu: 25 + noise(5) }))
  iphone.send(sample({ jsFps: 59.5 + noise(0.5) }))

  if (seconds && tick >= seconds) finish()
}, 1000)

function finish() {
  clearInterval(timer)
  for (const device of [pixel, galaxy, iphone, silent]) device.ws.close()
  console.log('Fim da simulação')
  sleep(200).then(() => process.exit(0))
}

process.on('SIGINT', finish)
console.log(seconds ? `Enviando por ${seconds} s` : 'Enviando até Ctrl+C')
