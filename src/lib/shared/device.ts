import type { Device } from './types'

// O SDK envia o nível da API no Android (`Platform.Version`), não a versão que o usuário conhece.
const ANDROID: Record<number, string> = {
  21: '5.0', 22: '5.1', 23: '6.0', 24: '7.0', 25: '7.1', 26: '8.0', 27: '8.1', 28: '9',
  29: '10', 30: '11', 31: '12', 32: '12L', 33: '13', 34: '14', 35: '15', 36: '16',
}

export function deviceName(device: Device): string {
  return device.name ?? device.id
}

/** "Android 14", "iOS 18". */
export function osLabel(device: Device): string | null {
  const { platform, osVersion } = device
  if (!platform) return null
  if (platform === 'android') {
    const version = ANDROID[Number(osVersion)]
    if (version) return `Android ${version}`
    return osVersion ? `Android (API ${osVersion})` : 'Android'
  }
  if (platform === 'ios') return osVersion ? `iOS ${osVersion}` : 'iOS'
  return [platform, osVersion].filter(Boolean).join(' ')
}

/** "Pixel 7 (Android 14)". */
export function deviceLabel(device: Device): string {
  const os = osLabel(device)
  return os ? `${deviceName(device)} (${os})` : deviceName(device)
}

/** "Pixel 7, Android 14". */
export function deviceFull(device: Device): string {
  const os = osLabel(device)
  return os ? `${deviceName(device)}, ${os}` : deviceName(device)
}
