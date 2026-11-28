import { writeText } from '@tauri-apps/plugin-clipboard-manager'

export async function copyText(text: string): Promise<boolean> {
  try {
    await writeText(text)
    return true
  } catch (error) {
    console.error('Falha ao copiar', error)
    return false
  }
}
