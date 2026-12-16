// O que dizer quando a lista está vazia e o estado da captura no cabeçalho.
import type { IconName } from '../shared/Icon.svelte'
import { deviceLabel, deviceName } from '../shared/device'
import type { Device } from '../shared/types'
import type { LogView } from './filters'

export interface Notice {
  icon: IconName
  title: string
  text: string
  action?: 'console' | 'filters'
}

/** O dispositivo escolhido, ou todos. */
export function scopeDevices(devices: Device[], selectedId: string | null): Device[] {
  if (!selectedId) return devices
  return devices.filter((d) => d.id === selectedId)
}

export function emptyNotice(scope: Device[], view: LogView): Notice | null {
  if (!view.all.length) {
    const connected = scope.filter((d) => d.connected)
    if (!connected.length) {
      return { icon: 'plug', title: 'Nenhum dispositivo conectado', text: 'No app, chame Obtter.connect() no início do arquivo de entrada.' }
    }
    const capturing = connected.find((d) => d.nativeLogs?.capturing)
    if (capturing) {
      return {
        icon: 'clock',
        title: 'Aguardando logs',
        text: `A captura está ligada no ${deviceName(capturing)}. Os logs nativos do app aparecem aqui assim que forem escritos.`,
      }
    }
    const unavailable = connected.find((d) => d.nativeLogs && !d.nativeLogs.capturing)
    if (unavailable) {
      return { icon: 'alert', title: `Logs nativos indisponíveis no ${deviceName(unavailable)}`, text: unavailable.nativeLogs?.reason ?? '' }
    }
    return {
      icon: 'box',
      title: 'Este app não envia logs nativos',
      text: 'O SDK do app é anterior à 0.3.0. Atualize o obtter-react-native e recompile o app.',
    }
  }
  if (!view.visible) {
    return {
      icon: 'terminal',
      title: 'Só há linhas de console.log',
      text: 'São o console.log do JS repetido no logcat (tag ReactNativeJS) e ficam ocultas por padrão.',
      action: 'console',
    }
  }
  if (!view.shown.length) {
    return {
      icon: 'search',
      title: 'Nenhum log corresponde aos filtros',
      text: 'A busca procura na tag e na mensagem, sem diferenciar maiúsculas.',
      action: 'filters',
    }
  }
  return null
}

export interface LiveStatus {
  tone: 'ok' | 'warn' | 'muted'
  label: string
  title: string
}

export function liveStatus(scope: Device[]): LiveStatus {
  if (!scope.length) return { tone: 'muted', label: 'Nenhum dispositivo', title: '' }
  const connected = scope.filter((d) => d.connected)
  const capturing = connected.filter((d) => d.nativeLogs?.capturing)
  if (capturing.length > 1) return { tone: 'ok', label: `Ao vivo, ${capturing.length} dispositivos`, title: '' }
  if (capturing.length === 1) return { tone: 'ok', label: `Ao vivo, ${deviceLabel(capturing[0]!)}`, title: '' }
  const unavailable = connected.find((d) => d.nativeLogs && !d.nativeLogs.capturing)
  if (unavailable) {
    return { tone: 'warn', label: `Sem captura, ${deviceLabel(unavailable)}`, title: unavailable.nativeLogs?.reason ?? '' }
  }
  const old = connected.find((d) => !d.nativeLogs)
  if (old) return { tone: 'muted', label: `Sem logs nativos, ${deviceLabel(old)}`, title: 'SDK anterior à 0.3.0' }
  return {
    tone: 'muted',
    label: `Desconectado, ${scope.length === 1 ? deviceName(scope[0]!) : `${scope.length} dispositivos`}`,
    title: 'Os logs recebidos ficam aqui até você limpar.',
  }
}
